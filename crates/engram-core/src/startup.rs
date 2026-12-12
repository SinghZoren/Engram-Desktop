use anyhow::{Context, Result, ensure};
use auto_launch::{AutoLaunchBuilder, MacOSLaunchMode, WindowsEnableMode};

pub fn configure(enabled: Option<bool>) -> Result<bool> {
    ensure!(
        std::env::var_os("ENGRAM_HOME").is_none(),
        "Login launch is available only for the default data directory."
    );
    let path = std::env::current_exe()?;
    ensure!(
        path.file_stem().is_some_and(|s| s == "engram-daemon"),
        "Configure login from a running ENGRAM daemon."
    );
    let mut builder = AutoLaunchBuilder::new();
    builder
        .set_app_name("EngramCore")
        .set_app_path(path.to_str().context("Installation path must use UTF-8")?)
        .set_windows_enable_mode(WindowsEnableMode::CurrentUser)
        .set_macos_launch_mode(MacOSLaunchMode::LaunchAgent);
    #[cfg(windows)]
    builder.set_args(&["--login"]);
    #[cfg(target_os = "linux")]
    if std::path::Path::new("/run/systemd/system").exists() {
        builder.set_linux_launch_mode(auto_launch::LinuxLaunchMode::Systemd);
    }
    let launch = builder.build()?;
    match enabled {
        Some(true) => launch.enable()?,
        Some(false) => launch.disable()?,
        None => {}
    }
    Ok(launch.is_enabled()?)
}
