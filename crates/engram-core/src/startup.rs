use anyhow::{Context, Result, ensure};
use auto_launch::{AutoLaunchBuilder, MacOSLaunchMode, WindowsEnableMode};

pub fn configure(enabled: Option<bool>) -> Result<Option<bool>> {
    // A launcher registered by a test profile would start the regular profile
    // at the next OS sign-in. A relocated vault does not change the profile.
    configure_profile(enabled, std::env::var_os("ENGRAM_HOME").is_some())
}

fn configure_profile(enabled: Option<bool>, isolated: bool) -> Result<Option<bool>> {
    if isolated {
        ensure!(
            enabled.is_none(),
            "An isolated profile cannot change system startup settings."
        );
        return Ok(None);
    }
    let path = std::env::current_exe()?;
    ensure!(
        path.file_stem().is_some_and(|s| s == "engram-daemon"),
        "Configure automatic startup from a running Engram Core process."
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
    Ok(Some(launch.is_enabled()?))
}

#[cfg(test)]
mod tests {
    use super::configure_profile;

    #[test]
    fn isolated_profiles_can_open_settings_without_changing_system_startup() {
        assert_eq!(configure_profile(None, true).unwrap(), None);
        for enabled in [true, false] {
            assert!(configure_profile(Some(enabled), true).is_err());
        }
    }
}
