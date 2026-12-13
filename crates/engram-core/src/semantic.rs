//! On-demand ranking for an explicitly configured local Ollama embedding model.
use super::*;
type Ranking = Vec<(String, i64, f64)>;

fn cosine(a: &[f64], b: &[f64]) -> Result<f64> {
    ensure!(
        !a.is_empty() && a.len() == b.len(),
        "Embedding dimensions do not match"
    );
    let mut dot = 0.;
    let mut aa = 0.;
    let mut bb = 0.;
    for (x, y) in a.iter().zip(b) {
        dot += x * y;
        aa += x * x;
        bb += y * y;
    }
    let score = dot / (aa * bb).sqrt();
    ensure!(score.is_finite(), "Invalid embedding");
    Ok(score)
}
impl Core {
    pub(super) async fn rank_memory(&self, proof: &str, a: &Value) -> Result<Ranking> {
        let mut db = self.pool.acquire().await?;
        let (agent, scopes) = inbox::authenticated(&mut db, proof).await?;
        ensure!(
            collaboration::has(&scopes, "search"),
            "Search permission required"
        );
        let model=std::env::var("ENGRAM_LOCAL_EMBEDDING_MODEL").context("Semantic search is off. Use prefix search or configure a local Ollama embedding model.")?;
        ensure!(
            !model.is_empty() && !model.to_lowercase().contains("cloud"),
            "Select a local embedding model"
        );
        let query = inbox::field(a, "query", 512)?;
        let entries = memory::search(
            &mut db,
            "local",
            &agent,
            "",
            a["source"].as_str().unwrap_or(""),
        )
        .await?;
        drop(db);
        if entries.is_empty() {
            return Ok(Vec::new());
        }
        let mut input = vec![query];
        input.extend(entries.iter().map(|m| m["content"].as_str().unwrap()));
        let mut response = reqwest::Client::builder()
            .timeout(Duration::from_secs(8))
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .build()?
            .post("http://127.0.0.1:11434/api/embed")
            .json(&json!({"model":model,"input":input}))
            .send()
            .await?
            .error_for_status()?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(
                bytes.len() + chunk.len() <= 16 * 1024 * 1024,
                "Local embedding response too large"
            );
            bytes.extend_from_slice(&chunk);
        }
        #[derive(serde::Deserialize)]
        struct Embeddings {
            embeddings: Vec<Vec<f64>>,
        }
        let vectors = serde_json::from_slice::<Embeddings>(&bytes)?.embeddings;
        ensure!(vectors.len() == input.len(), "Missing embeddings");
        let mut ranked = Vec::new();
        for (m, vec) in entries.iter().zip(&vectors[1..]) {
            ranked.push((
                m["id"].as_str().unwrap().to_owned(),
                m["updated"].as_i64().unwrap(),
                cosine(&vectors[0], vec)?,
            ));
        }
        ranked.sort_by(|a, b| b.2.total_cmp(&a.2));
        Ok(ranked)
    }
}
pub async fn results(db: &mut Db, agent: &str, ranking: Ranking) -> Result<Value> {
    let mut found = Vec::new();
    for (id, revision, score) in ranking.into_iter().take(10) {
        if let Some(mut m) = memory::readable(db, agent, &id).await?
            && m["updated"] == revision
        {
            m["similarity"] = json!(score);
            found.push(m);
        }
    }
    Ok(json!(found))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn similarity_handles_normalization_and_invalid_vectors() {
        let a = &[2., 0.];
        assert_eq!(cosine(a, &[4., 0.]).unwrap(), 1.);
        assert_eq!(cosine(a, &[0., -2.]).unwrap(), 0.);
        assert!(cosine(a, &[0., 0.]).is_err());
        assert!(cosine(a, &[0.]).is_err());
    }
}
