//! The desktop chooses the parent. Only the daemon touches the database.
use super::*;
use engram_protocol as ipc;
use std::{path::Path, process::Command as Process};

pub fn location() -> String {
    ipc::data_dir()
        .and_then(|p| ipc::vault_dir(&p))
        .map(|p| p.display().to_string())
        .unwrap_or_else(|err| err.to_string())
}

async fn relocate(parent: String) -> anyhow::Result<()> {
    let destination = Path::new(&parent).join("Engram Vault");
    anyhow::ensure!(
        !destination.try_exists()?,
        "Choose another folder. Engram Vault already exists there."
    );
    let mut process = Process::new(ipc::daemon_path()?);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        process.creation_flags(0x08000000);
    }
    client::call("local", Command::Shutdown).await?;
    let output =
        tokio::task::spawn_blocking(move || process.arg("--move-vault").arg(parent).output())
            .await??;
    anyhow::ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(())
}

impl Ui {
    pub(super) fn choose_vault(&mut self, cx: &mut Context<Self>) {
        let request = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Choose vault location".into()),
        });
        let epoch = self.epoch;
        cx.spawn(async move |this, cx| {
            let result = request.await;
            let _ = this.update(cx, |ui, cx| {
                if ui.epoch != epoch || ui.busy {
                    return;
                }
                match result {
                    Ok(Ok(Some(paths))) => {
                        if let Some(path) = paths.first() {
                            if let Some(parent) = path.to_str() {
                                ui.dismiss();
                                ui.sheet = Some(Sheet::MoveVault);
                                ui.form.id = parent.to_owned();
                            } else {
                                ui.error = "Choose a folder with a UTF-8 path.".into();
                            }
                        }
                    }
                    Ok(Ok(None)) => (),
                    _ => ui.error = "Could not open the system folder picker.".into(),
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn move_vault(&mut self, cx: &mut Context<Self>) {
        if self.workspace != "local" || self.sheet != Some(Sheet::MoveVault) {
            return;
        }
        if list(&self.data, "tasks")
            .iter()
            .any(|t| t["status"] == "running")
        {
            self.error = "Wait for running work to finish before moving the vault.".into();
            return;
        }
        self.busy = true;
        self.epoch += 1;
        if let Some(watcher) = self.watcher.take() {
            watcher.abort();
        }
        let job = self.runtime.spawn(relocate(self.form.id.clone()));
        cx.spawn(async move |this, cx| {
            let result = job.await.map_err(anyhow::Error::from).and_then(|v| v);
            let _ = this.update(cx, |ui, cx| {
                ui.busy = false;
                ui.dismiss();
                ui.connect("local", cx);
                ui.page = Page::Settings;
                match result {
                    Ok(()) => ui.toast("Vault moved and verified", cx),
                    Err(e) => ui.error = format!("Vault unchanged. {e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn confirm_vault(&self, cx: &Context<Self>) -> Div {
        let k = self.ink;
        let next = Path::new(&self.form.id).join("Engram Vault");
        col().gap(px(18.))
            .child(strong("Current folder",k.muted,14.))
            .child(label(self.vault.clone(),k.text,15.))
            .child(strong("New folder",k.accent,14.))
            .child(label(next.display().to_string(),k.text,16.))
            .child(label("Use a private folder on a local drive. Core will restart and verify the copy before switching. Both workspaces move together. The original stays as an offline backup.",k.soft,15.))
            .child(label("Keep the drive connected while using Engram. Restart any managed gateway after the move.",k.soft,15.))
            .when(!self.busy,|d|d.child(row().justify_end().gap(px(10.)).child(self.btn("Cancel",Msg::Close,false,cx)).child(self.btn("Move vault",Msg::MoveVault,true,cx))))
    }
}
