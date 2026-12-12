use engram_protocol::{self as ipc, Command, Role};
use rmcp::{
    ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::CallToolResult,
    schemars, tool, tool_handler, tool_router,
};
use serde_json::json;
#[derive(Clone)]
struct Bridge {
    tool_router: ToolRouter<Self>,
}
#[tool_handler(router=self.tool_router)]
impl ServerHandler for Bridge {}
macro_rules! params{
 ($name:ident{$($field:ident:$ty:ty),*})=>{
 #[derive(serde::Deserialize,schemars::JsonSchema)]
 #[serde(deny_unknown_fields)]
 struct $name{$($field:$ty),*}
 }
}
params!(Create{title:String,agent:String,description:Option<String>,key:Option<String>});
params!(Id { id: String });
params!(Find{query:String,source:Option<String>});
params!(Note { content: String });
params!(Post{to:String,task:Option<String>,content:String});
async fn request(command: Command) -> CallToolResult {
    let result = async { ipc::call(&ipc::data_dir()?, Role::Bridge, "local", command).await }.await;
    match result {
        Ok(value) => CallToolResult::structured(json!({"data":value})),
        Err(e) => CallToolResult::structured_error(json!({"error":e.to_string()})),
    }
}
#[tool_router]
impl Bridge {
    #[tool(
        name = "agents.list",
        description = "List local worker profiles and capabilities."
    )]
    async fn agents(&self) -> CallToolResult {
        request(Command::Agents).await
    }
    #[tool(
        name = "tasks.list",
        description = "List tasks created by this MCP identity."
    )]
    async fn tasks(&self) -> CallToolResult {
        request(Command::Tasks).await
    }
    #[tool(
        name = "tasks.get",
        description = "Read one MCP task and its events by ID."
    )]
    async fn get(&self, Parameters(p): Parameters<Id>) -> CallToolResult {
        request(Command::Get { id: p.id }).await
    }
    #[tool(
        name = "tasks.update",
        description = "Cancel an unfinished MCP task by ID. Cancellation is the only supported update."
    )]
    async fn cancel(&self, Parameters(p): Parameters<Id>) -> CallToolResult {
        request(Command::Cancel { id: p.id }).await
    }
    #[tool(
        name = "tasks.create",
        description = "Propose a task for an agent ID. Requires owner approval. Supply a stable key for retries."
    )]
    async fn create(&self, Parameters(p): Parameters<Create>) -> CallToolResult {
        request(Command::Create {
            title: p.title,
            description: p.description.unwrap_or_default(),
            agent: p.agent,
            priority: 2,
            after: None,
            then: None,
            approval: true,
            key: p.key.unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
        })
        .await
    }
    #[tool(
        name = "memory.search",
        description = "Search shared, approved memory by prefix and optional exact source."
    )]
    async fn search(&self, Parameters(p): Parameters<Find>) -> CallToolResult {
        request(Command::Search {
            query: p.query,
            source: p.source.unwrap_or_default(),
        })
        .await
    }
    #[tool(
        name = "memory.propose",
        description = "Propose a shared observation for owner review."
    )]
    async fn propose(&self, Parameters(p): Parameters<Note>) -> CallToolResult {
        request(Command::Remember {
            content: p.content,
            kind: "observation".into(),
            private: false,
            propose: true,
        })
        .await
    }
    #[tool(
        name = "messages.post",
        description = "Leave an internal note for an agent ID. Does not invoke the agent."
    )]
    async fn post(&self, Parameters(p): Parameters<Post>) -> CallToolResult {
        request(Command::Post {
            to: p.to,
            task: p.task,
            content: p.content,
        })
        .await
    }
    #[tool(
        name = "workspace.get_context",
        description = "Read the scope of this connection."
    )]
    async fn context(&self) -> CallToolResult {
        request(Command::Context).await
    }
}
#[tokio::main(flavor = "current_thread")]
async fn main() -> anyhow::Result<()> {
    ipc::call(&ipc::data_dir()?, Role::Bridge, "local", Command::Context).await?;
    let server = Bridge {
        tool_router: Bridge::tool_router(),
    }
    .serve(rmcp::transport::stdio())
    .await?;
    server.waiting().await?;
    Ok(())
}
