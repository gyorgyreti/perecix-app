//! The parts only a computer has: the tray icon, starting with the system, notifications.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_notification::NotificationExt;

use crate::Hub;

const TRAY: &str = "main";
pub const HIDDEN: &str = "--hidden";

pub fn autostart() -> tauri::plugin::TauriPlugin<Wry> {
    let b = tauri_plugin_autostart::Builder::new().app_name("Perecix").arg(HIDDEN);
    #[cfg(target_os = "macos")]
    let b = b.macos_launcher(tauri_plugin_autostart::MacosLauncher::LaunchAgent);
    b.build()
}

fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let hu = app.state::<Hub>().settings.lock().unwrap().hungarian;
    let t = |h: &'static str, e: &'static str| if hu { h } else { e };
    let open = MenuItem::with_id(app, "open", t("Perecix megnyitása", "Open Perecix"), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", t("Kilépés", "Quit"), true, None::<&str>)?;
    Menu::with_items(app, &[&open, &quit])
}

pub fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let mut b = TrayIconBuilder::with_id(TRAY).tooltip("Perecix").menu(&menu(app)?).show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        b = b.icon(icon.clone());
    }
    b.on_menu_event(|app, e| match e.id().as_ref() {
        "open" => show(app),
        "quit" => app.exit(0),
        _ => {}
    })
    .on_tray_icon_event(|tray, e| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
            show(tray.app_handle());
        }
    })
    .build(app)?;
    refresh(app);
    Ok(())
}

/// The tray and the autostart follow the settings.
pub fn refresh(app: &AppHandle) {
    let watch = app.state::<Hub>().watching();
    if let Some(tray) = app.tray_by_id(TRAY) {
        let _ = tray.set_visible(watch);
        if let Ok(m) = menu(app) {
            let _ = tray.set_menu(Some(m));
        }
    }
    let auto = app.autolaunch();
    if auto.is_enabled().unwrap_or(false) != watch {
        let _ = if watch { auto.enable() } else { auto.disable() };
    }
}

pub fn show(app: &AppHandle) {
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        // macOS does not always let a program come forward (e.g. while a password is being typed in another one):
        // the window should be on top even then.
        #[cfg(target_os = "macos")]
        {
            let w2 = w.clone();
            let _ = w.run_on_main_thread(move || {
                if let Ok(p) = w2.ns_window() {
                    let _: () = unsafe { objc2::msg_send![p as *mut objc2::runtime::AnyObject, orderFrontRegardless] };
                }
            });
        }
    }
}

pub fn hide(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    #[cfg(target_os = "macos")]
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Accessory);
}

pub fn notify(app: &AppHandle, names: &[String]) {
    let hu = app.state::<Hub>().settings.lock().unwrap().hungarian;
    let title = if hu { "Frissítés érkezett" } else { "Update available" };
    let _ = app.notification().builder().title(title).body(names.join(", ")).show();
}
