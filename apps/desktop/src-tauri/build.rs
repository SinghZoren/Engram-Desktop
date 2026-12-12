fn main() {
    let manifest = tauri_build::AppManifest::new().commands(&["rpc", "start_core"]);
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(manifest))
        .expect("Tauri assets and ACL");
}
