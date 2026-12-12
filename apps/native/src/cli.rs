//! Install the already bundled CLI for this user. No network or elevation.
use anyhow::{Context, Result, ensure};
use std::{
    env,
    path::{Path, PathBuf},
};

pub struct Status {
    pub ready: bool,
    pub description: String,
}

pub fn check() -> Result<Status> {
    let cli = bundled()?;
    let ready = platform::installed(&cli)?;
    Ok(Status {
        ready,
        description: if ready {
            "Open a new terminal and run engram status.".into()
        } else {
            platform::description(&cli)?
        },
    })
}

fn bundled() -> Result<PathBuf> {
    let cli = env::current_exe()?.with_file_name(format!("engram{}", env::consts::EXE_SUFFIX));
    ensure!(
        cli.is_file(),
        "Extract all five executables into one folder before installing the CLI."
    );
    Ok(cli)
}

pub fn install() -> Result<Status> {
    let cli = bundled()?;
    if !platform::installed(&cli)? {
        platform::add(&cli)?;
    }
    check()
}

#[cfg(any(windows, test))]
fn append_path(current: &str, dir: &str) -> Result<String> {
    ensure!(
        !dir.is_empty() && !dir.contains([';', '%', '\r', '\n', '\0', '"']),
        "Move the app to a folder without PATH separators or environment variables."
    );
    let normalized = |entry: &str| {
        entry
            .trim()
            .trim_matches('"')
            .trim_end_matches('\\')
            .to_lowercase()
    };
    if current.split(';').any(|p| normalized(p) == normalized(dir)) {
        return Ok(current.to_owned());
    }
    let separator = if current.is_empty() || current.ends_with(';') {
        ""
    } else {
        ";"
    };
    let result = format!("{current}{separator}{dir}");
    ensure!(
        result.encode_utf16().count() < 32767,
        "Your PATH is too long. No changes made."
    );
    Ok(result)
}

#[cfg(windows)]
mod platform {
    use super::*;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        HWND_BROADCAST, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_SETTINGCHANGE,
    };
    use winreg::{
        RegKey,
        enums::*,
        types::{FromRegValue, ToRegValue},
    };

    fn directory(cli: &Path) -> Result<&str> {
        cli.parent()
            .and_then(Path::to_str)
            .context("Invalid install directory")
    }
    fn user_path(key: &RegKey) -> Result<(String, RegType)> {
        let value = match key.get_raw_value("Path") {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok((String::new(), REG_EXPAND_SZ));
            }
            v => v?,
        };
        ensure!(
            matches!(value.vtype, REG_SZ | REG_EXPAND_SZ),
            "Unsupported PATH type. No changes made."
        );
        let text = String::from_reg_value(&value)?;
        ensure!(
            !text.contains(['\0', '\u{fffd}']),
            "Invalid user PATH. No changes made."
        );
        Ok((text, value.vtype))
    }
    pub fn installed(cli: &Path) -> Result<bool> {
        let key = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Environment")?;
        let (path, _) = user_path(&key)?;
        Ok(append_path(&path, directory(cli)?)? == path)
    }
    pub fn description(cli: &Path) -> Result<String> {
        Ok(format!(
            "Add {} to your user PATH. Keep this folder in place and use it only for Engram.",
            directory(cli)?
        ))
    }
    pub fn add(cli: &Path) -> Result<()> {
        let key = RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey_with_flags("Environment", KEY_QUERY_VALUE | KEY_SET_VALUE)?;
        let (original, kind) = user_path(&key)?;
        let updated = append_path(&original, directory(cli)?)?;
        if updated == original {
            return Ok(());
        }
        let mut raw = updated.to_reg_value();
        raw.vtype = kind;
        ensure!(
            user_path(&key)?.0 == original,
            "Your PATH changed. Try again."
        );
        key.set_raw_value("Path", &raw)?;
        // SAFETY: the static UTF-16 string outlives the synchronous broadcast.
        // No return pointer is requested. The registry write already succeeded.
        unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                0,
                windows_sys::w!("Environment") as isize,
                SMTO_ABORTIFHUNG,
                500,
                std::ptr::null_mut(),
            );
        }
        Ok(())
    }
}

#[cfg(unix)]
mod platform {
    use super::*;
    use std::{fs, io::Write, os::unix::fs::symlink};
    fn bin() -> Result<PathBuf> {
        Ok(env::home_dir()
            .context("No home folder")?
            .join(".local/bin"))
    }
    fn profile() -> Result<Option<(PathBuf, &'static str)>> {
        let home = env::home_dir().context("No home folder")?;
        if env::var_os("PATH")
            .is_some_and(|p| env::split_paths(&p).any(|dir| dir == home.join(".local/bin")))
        {
            return Ok(None);
        }
        let shell = env::var_os("SHELL").map(PathBuf::from);
        let name = shell
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str());
        let export = "\n# Engram CLI\nexport PATH=\"$PATH:$HOME/.local/bin\"\n";
        let (file, body) = match name {
            Some("fish") => (
                ".config/fish/conf.d/engram.fish",
                "\n# Engram CLI\nfish_add_path --append $HOME/.local/bin\n",
            ),
            Some("zsh") => (".zshrc", export),
            Some("bash") if cfg!(target_os = "macos") => (".bash_profile", export),
            Some("bash") => (".bashrc", export),
            Some("sh" | "dash") => (".profile", export),
            _ => anyhow::bail!("Add ~/.local/bin to your shell PATH, then reopen Engram."),
        };
        let path = home.join(file);
        match fs::read_to_string(&path) {
            Ok(s) if s.contains(body) => return Ok(None),
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
        Ok(Some((path, body)))
    }
    pub fn installed(cli: &Path) -> Result<bool> {
        let link = bin()?.join("engram");
        if !link.try_exists()? {
            return Ok(false);
        }
        ensure!(
            link.canonicalize()? == cli.canonicalize()?,
            "Another engram command exists in ~/.local/bin. Move it first."
        );
        Ok(profile()?.is_none())
    }
    pub fn description(_: &Path) -> Result<String> {
        let extra = profile()?
            .map(|(file, _)| format!(" Add ~/.local/bin to PATH in {}.", file.display()))
            .unwrap_or_default();
        Ok(format!(
            "Link the bundled command to ~/.local/bin/engram.{extra} Keep the app folder in place."
        ))
    }
    pub fn add(cli: &Path) -> Result<()> {
        let dir = bin()?;
        let change = profile()?;
        fs::create_dir_all(&dir)?;
        let link = dir.join("engram");
        if link.try_exists()? {
            ensure!(
                link.canonicalize()? == cli.canonicalize()?,
                "A different CLI already exists."
            )
        } else {
            symlink(cli, link).context("Could not link CLI. Check ~/.local/bin/engram.")?;
        }
        if let Some((path, body)) = change {
            fs::create_dir_all(path.parent().unwrap())?;
            fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)?
                .write_all(body.as_bytes())?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::append_path;
    #[test]
    fn preserves_expansions_and_avoids_duplicate_entries() {
        let current = r"%USERPROFILE%\bin;C:\Program Files\Engram\";
        assert_eq!(
            append_path(current, r"c:\program files\engram").unwrap(),
            current
        );
        assert_eq!(
            append_path(r"%APPDATA%\bin;", r"D:\Apps").unwrap(),
            r"%APPDATA%\bin;D:\Apps"
        );
        assert_eq!(append_path("", r"D:\Apps").unwrap(), r"D:\Apps");
    }
    #[test]
    fn rejects_ambiguous_directories() {
        for s in ["", "a;b", "%TEMP%", "x\ny"] {
            assert!(append_path("", s).is_err())
        }
    }
}
