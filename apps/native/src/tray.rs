//! The icon belongs to GPUI's event loop. No window, snapshots or animation
//! timers are needed while Core and the gateway work in the background.
use super::*;
use anyhow::Result;
use async_channel::Sender;
use std::{fs, path::Path};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Open,
    Connections,
    Settings,
    Quit,
}

const CLOSE: &str = "desktop-exit-on-close";
const RESTORE: &str = "desktop-login-gateway";

pub struct Resident {
    icon: TrayIcon,
    pub keep: bool,
    pub restore: bool,
}
impl Resident {
    pub fn gateway_ready(&self) {
        let _ = self.icon.set_tooltip(Some("Engram"));
    }
}
impl Global for Resident {}

fn build(tx: Sender<Action>, dir: &Path) -> Result<Resident> {
    let mark = image::load_from_memory_with_format(
        include_bytes!("../icons/icon.ico"),
        image::ImageFormat::Ico,
    )?
    .resize_exact(32, 32, image::imageops::FilterType::Lanczos3)
    .into_rgba8();
    let icon = Icon::from_rgba(mark.into_raw(), 32, 32)?;
    let menu = Menu::new();
    let open = MenuItem::with_id("open", "Open Engram", true, None);
    let connections = MenuItem::with_id("connections", "Connections", true, None);
    let settings = MenuItem::with_id("settings", "Settings", true, None);
    let quit = MenuItem::with_id("quit", "Quit Engram and stop Core", true, None);
    menu.append_items(&[
        &open,
        &connections,
        &settings,
        &PredefinedMenuItem::separator(),
        &quit,
    ])?;
    let icon = TrayIconBuilder::new()
        .with_id("engram")
        .with_tooltip("Engram")
        .with_icon(icon)
        .with_icon_as_template(true)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(cfg!(target_os = "macos"))
        .build()?;
    let send = tx.clone();
    MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
        let action = match event.id.0.as_str() {
            "open" => Action::Open,
            "connections" => Action::Connections,
            "settings" => Action::Settings,
            "quit" => Action::Quit,
            _ => return,
        };
        let _ = send.try_send(action);
    }));
    TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
        if !cfg!(target_os = "macos")
            && matches!(
                event,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            )
        {
            let _ = tx.try_send(Action::Open);
        }
    }));
    Ok(Resident {
        icon,
        keep: !dir.join(CLOSE).exists(),
        restore: dir.join(RESTORE).is_file(),
    })
}

fn preference(path: &Path, enabled: bool) -> Result<()> {
    if enabled {
        fs::File::create_new(path)?;
    } else {
        fs::remove_file(path)?;
    }
    Ok(())
}

pub fn toggle(restore: bool, cx: &mut App) -> Result<()> {
    let dir = engram_protocol::data_dir()?;
    let state = cx.global_mut::<Resident>();
    if restore {
        anyhow::ensure!(
            state.restore || dir.join("gateway-settings.json").is_file(),
            "Open More → Connections and save the gateway settings first."
        );
        preference(&dir.join(RESTORE), !state.restore)?;
        state.restore = !state.restore;
    } else {
        preference(&dir.join(CLOSE), state.keep)?;
        state.keep = !state.keep;
    }
    Ok(())
}

async fn login(dir: std::path::PathBuf, restore: bool) -> Result<()> {
    engram_protocol::ensure_core(&dir).await?;
    if restore {
        client::call(
            "local",
            Command::BridgeConfig {
                action: "resume".into(),
                port: 42731,
                public_url: String::new(),
            },
        )
        .await?;
    }
    Ok(())
}

fn testing() -> bool {
    cfg!(feature = "visual-tests") && std::env::args_os().any(|s| s == "--tray-test")
}

fn window(runtime: Handle, cx: &mut App) -> Task<Result<WindowHandle<Ui>>> {
    let bounds = Bounds::centered(None, size(px(1290.), px(836.)), cx);
    cx.open_window(
        WindowOptions {
            show: !testing(),
            focus: !testing(),
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(820.), px(580.))),
            titlebar: Some(TitlebarOptions {
                title: Some("Engram".into()),
                ..Default::default()
            }),
            ..Default::default()
        },
        move |window, cx| {
            if !testing() {
                cx.activate(true);
            }
            cx.new(|cx| Ui::new(runtime, window, cx))
        },
    )
}

pub fn run(runtime: Handle) {
    let background = std::env::args_os().any(|a| a == "--background");
    let dir = engram_protocol::data_dir().expect("Engram profile");
    if testing() {
        assert!(
            background
                && std::env::var_os("ENGRAM_HOME").is_some()
                && dir
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("engram-tray-")
        );
    }
    let (tx, rx) = async_channel::bounded(16);
    let primary = match instance::primary(&dir, background, tx.clone(), &runtime) {
        Ok(false) => return,
        Ok(true) => true,
        Err(err) => {
            eprintln!("Cannot register the Engram tray for this profile: {err}");
            false
        }
    };
    let app = gpui_platform::application().with_quit_mode(QuitMode::Explicit);
    let reopen = tx.clone();
    app.on_reopen(move |_| {
        let _ = reopen.try_send(Action::Open);
    });
    app.run(move |cx| {
        input::bind(cx);
        if primary && !std::env::args_os().any(|arg| arg == "--exit-on-close") {
            match build(tx.clone(), &dir) {
                Ok(resident) => cx.set_global(resident),
                Err(err) => eprintln!("Desktop tray unavailable: {err}"),
            }
        }
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                if cx.try_global::<Resident>().is_some_and(|s| s.keep) {
                    cx.set_activation_policy(ActivationPolicy::Accessory);
                } else {
                    cx.quit();
                }
            }
        })
        .detach();
        if background {
            cx.set_activation_policy(ActivationPolicy::Accessory);
        } else {
            let _ = tx.try_send(Action::Open);
        }
        cx.spawn(async move |cx| {
            if background {
                let restore = dir.join(RESTORE).is_file();
                let result = runtime.spawn(login(dir, restore)).await;
                let ready = cx.update(|cx| {
                    let Some(state) = cx.try_global::<Resident>() else {
                        cx.quit();
                        return false;
                    };
                    if !matches!(result, Ok(Ok(()))) {
                        let _ = state.icon.set_tooltip(Some("Engram · Check Connections"));
                    }
                    true
                });
                if !ready {
                    return;
                }
            }
            #[cfg(feature = "visual-tests")]
            if testing() {
                cx.update(|cx| crate::visual::test_tray(tx, cx));
            }
            while let Ok(action) = rx.recv().await {
                if action == Action::Quit {
                    // An explicit Quit also stops the managed gateway. Closing a
                    // window never follows this path.
                    let _ = runtime
                        .spawn(client::call("local", Command::Shutdown))
                        .await;
                    cx.update(|cx| cx.quit());
                    return;
                }
                let pending = cx.update(|cx| {
                    cx.set_activation_policy(ActivationPolicy::Regular);
                    if !testing() {
                        cx.activate(true);
                    }
                    if let Some(handle) = cx.windows().iter().find_map(|w| w.downcast::<Ui>()) {
                        Task::ready(Ok(handle))
                    } else {
                        window(runtime.clone(), cx)
                    }
                });
                // Serialize opens so a double click cannot create two windows.
                let handle = match pending.await {
                    Ok(handle) => handle,
                    Err(error) => {
                        eprintln!("Engram could not open a window: {error:#}");
                        #[cfg(target_os = "macos")]
                        {
                            // A Finder launch has no visible stderr. Keep the
                            // error out of the AppleScript source.
                            let _ = std::process::Command::new("/usr/bin/osascript")
                                .args(["-e", "on run argv", "-e",
                                    r#"display alert "Engram couldn't open a window" message (item 1 of argv) as critical"#,
                                    "-e", "end run", "--"])
                                .arg(format!("{error:#}"))
                                .spawn();
                        }
                        cx.update(|cx| {
                            if !cx.has_global::<Resident>() {
                                cx.quit();
                            }
                        });
                        continue;
                    }
                };
                let _ = handle.update(cx, |ui, w, cx| {
                    if !testing() {
                        w.activate_window();
                    }
                    if ui.busy || ui.sheet.is_some() {
                        return;
                    }
                    if action != Action::Open {
                        ui.guide.pause();
                    }
                    match action {
                        Action::Settings => ui.go(Page::Settings, cx),
                        Action::Connections => ui.go(Page::Gateway, cx),
                        _ => {}
                    }
                    cx.notify();
                });
            }
        })
        .detach();
    });
}
