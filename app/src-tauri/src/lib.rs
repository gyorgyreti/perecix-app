//! The Perecix app: the window over `hub-core`.

#[cfg(desktop)]
mod desktop;
mod settings;

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, RwLock};
use std::time::Duration;

use hub_core::{Catalog, Error, Kind, Reason, Release};
use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_opener::OpenerExt;

use settings::Settings;

const OS: &str = std::env::consts::OS;
const ARCH: &str = std::env::consts::ARCH;
const CHECK_EVERY: Duration = Duration::from_secs(6 * 3600);

pub struct Hub {
    catalog: RwLock<Catalog>,
    /// The newest signed list, kept for the next start.
    list: PathBuf,
    http: reqwest::Client,
    /// The newest releases, as last seen.
    latest: Mutex<HashMap<String, Result<Release, Error>>>,
    pub settings: Mutex<Settings>,
    file: PathBuf,
    /// One install or removal at a time.
    busy: AtomicBool,
}

impl Hub {
    pub fn watching(&self) -> bool {
        self.settings.lock().unwrap().watch == Some(true)
    }

    fn app(&self, id: &str) -> Result<hub_core::App, Error> {
        self.catalog.read().unwrap().get(id).cloned().ok_or(Error::Unavailable)
    }

    fn apps(&self) -> Vec<hub_core::App> {
        self.catalog.read().unwrap().apps.clone()
    }

    fn release(&self, id: &str) -> Option<Result<Release, Error>> {
        self.latest.lock().unwrap().get(id).cloned()
    }
}

struct Busy<'a>(&'a AtomicBool);

impl<'a> Busy<'a> {
    fn take(flag: &'a AtomicBool) -> Result<Self, Error> {
        if flag.swap(true, Ordering::SeqCst) { Err(Error::Busy) } else { Ok(Self(flag)) }
    }
}

impl Drop for Busy<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

#[derive(Serialize)]
struct View {
    id: String,
    kind: Kind,
    about: BTreeMap<String, String>,
    targets: Vec<String>,
    logo: Option<serde_json::Value>,
    unavailable: Option<Reason>,
    installed: Option<String>,
    latest: Option<String>,
    update: bool,
    error: Option<Error>,
}

async fn blocking<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> Result<T, Error> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|_| Error::Install)
}

async fn views(app: &AppHandle) -> Result<Vec<View>, Error> {
    let app = app.clone();
    blocking(move || {
        let hub = app.state::<Hub>();
        let view = |a: &hub_core::App| {
            let installed = hub_core::installed(a).map(|i| i.version);
            let (latest, error) = match hub.release(&a.id) {
                Some(Ok(r)) => (Some(r.version), None),
                Some(Err(e)) => (None, Some(e)),
                None => (None, None),
            };
            let update = matches!((&latest, &installed), (Some(l), Some(i)) if hub_core::newer(l, i));
            let (about, targets, logo) = (a.about.clone(), a.targets.clone(), a.logo.clone());
            View { id: a.id.clone(), kind: a.kind, about, targets, logo, unavailable: a.unavailable(OS, ARCH), installed, latest, update, error }
        };
        hub.apps().iter().map(view).collect()
    })
    .await
}

/// The list of the apps, as kept from an earlier start if that is the newer one.
fn known(list: &Path) -> Catalog {
    let built_in = Catalog::builtin();
    match std::fs::read(list).ok().and_then(|b| Catalog::signed(&b).ok()) {
        Some(kept) if kept.serial > built_in.serial => kept,
        _ => built_in,
    }
}

/// Takes the newer list of the apps, if there is one. Whatever goes wrong, the one in use stays.
async fn renew(hub: &Hub) {
    let now = hub.catalog.read().unwrap().clone();
    let Ok(Some((list, bytes))) = now.newer(&hub.http).await else { return };
    let _ = settings::write(&hub.list, &bytes);
    *hub.catalog.write().unwrap() = list;
}

async fn look(app: &AppHandle) {
    let hub = app.state::<Hub>();
    renew(&hub).await;
    let Some(target) = hub_core::target(OS, ARCH) else { return };
    let asked: Vec<_> = hub
        .apps()
        .iter()
        .filter(|a| a.unavailable(OS, ARCH).is_none())
        .map(|a| {
            let (a, http, target) = (a.clone(), hub.http.clone(), target.clone());
            tauri::async_runtime::spawn(async move { (a.id.clone(), hub_core::latest(&http, &a, &target).await) })
        })
        .collect();
    for t in asked {
        if let Ok((id, answer)) = t.await {
            let mut latest = hub.latest.lock().unwrap();
            // Without a connection what is already known stays.
            if answer.is_ok() || !matches!(latest.get(&id), Some(Ok(_))) {
                latest.insert(id, answer);
            }
        }
    }
}

#[tauri::command]
async fn apps(app: AppHandle) -> Result<Vec<View>, Error> {
    views(&app).await
}

/// Looks for new versions.
#[tauri::command]
async fn check(app: AppHandle) -> Result<Vec<View>, Error> {
    look(&app).await;
    views(&app).await
}

/// Installs or updates an app.
#[tauri::command]
async fn install(app: AppHandle, id: String) -> Result<Vec<View>, Error> {
    let hub = app.state::<Hub>();
    let _busy = Busy::take(&hub.busy)?;
    let what = hub.app(&id)?;
    if what.unavailable(OS, ARCH).is_some() {
        return Err(Error::Unavailable);
    }
    let target = hub_core::target(OS, ARCH).ok_or(Error::Unavailable)?;
    let release = hub_core::latest(&hub.http, &what, &target).await?;
    hub.latest.lock().unwrap().insert(id.clone(), Ok(release.clone()));
    if OS == "android" {
        // Android installs it itself, after the browser has downloaded it.
        let url = what.apk_url(&release.version).ok_or(Error::Unavailable)?;
        app.opener().open_url(url, None::<&str>).map_err(|_| Error::Install)?;
        return views(&app).await;
    }
    let mut shown = 0;
    let data = hub_core::download(&hub.http, &what, &release, &target, |done, total| {
        let percent = total.filter(|t| *t > 0).map_or(0, |t| done * 100 / t);
        if percent != shown {
            shown = percent;
            let _ = app.emit("progress", json!({ "id": id, "percent": percent }));
        }
    })
    .await?;
    let _ = app.emit("progress", json!({ "id": id, "percent": null }));
    let itself = what.kind == Kind::Hub;
    blocking(move || hub_core::install(&what, &release, &data)).await??;
    if itself {
        if cfg!(windows) {
            app.exit(0); // its installer goes on, and starts the new version
        } else {
            app.restart();
        }
    }
    views(&app).await
}

#[tauri::command]
async fn uninstall(app: AppHandle, id: String) -> Result<Vec<View>, Error> {
    let hub = app.state::<Hub>();
    let _busy = Busy::take(&hub.busy)?;
    let what = hub.app(&id)?;
    if what.kind != Kind::App {
        return Err(Error::Unavailable);
    }
    blocking(move || hub_core::uninstall(&what)).await??;
    views(&app).await
}

#[tauri::command]
async fn launch(hub: State<'_, Hub>, id: String) -> Result<(), Error> {
    let what = hub.app(&id)?;
    blocking(move || hub_core::launch(&what)).await?
}

/// Opens an app's web page. The addresses are made here, the window cannot give one.
#[tauri::command]
fn page(app: AppHandle, hub: State<Hub>, id: String, releases: bool) -> Result<(), Error> {
    let what = hub.app(&id)?;
    let url = match (what.kind, releases) {
        (Kind::Hub, false) => "https://perecix.hu/".to_string(),
        (Kind::Guide, true) => return Err(Error::Unavailable),
        (_, true) => format!("{}/releases", what.repo),
        (_, false) => format!("https://perecix.hu/{}/", what.id),
    };
    app.opener().open_url(url, None::<&str>).map_err(|_| Error::Unavailable)
}

#[tauri::command]
fn get_settings(hub: State<Hub>) -> serde_json::Value {
    let s = hub.settings.lock().unwrap();
    json!({ "language": s.language, "theme": s.theme, "watch": s.watch, "os": OS, "version": env!("CARGO_PKG_VERSION") })
}

#[tauri::command]
fn set_settings(app: AppHandle, language: String, theme: String, watch: Option<bool>, hungarian: bool) {
    let hub = app.state::<Hub>();
    {
        let mut s = hub.settings.lock().unwrap();
        let new = Settings { language, theme, watch, hungarian, told: s.told.clone() };
        if *s == new {
            return;
        }
        *s = new;
        let _ = settings::save(&hub.file, &s);
    }
    #[cfg(desktop)]
    desktop::refresh(&app);
}

/// Looks for updates now and then, and tells about each new version once.
async fn watch(app: AppHandle) {
    loop {
        tokio::time::sleep(CHECK_EVERY).await;
        look(&app).await;
        let Ok(all) = views(&app).await else { continue };
        let _ = app.emit("changed", ());
        tell(&app, &all);
    }
}

fn tell(app: &AppHandle, all: &[View]) {
    let hub = app.state::<Hub>();
    let mut names = vec![];
    {
        let mut s = hub.settings.lock().unwrap();
        for v in all.iter().filter(|v| v.update) {
            let Some(version) = &v.latest else { continue };
            if s.told.insert(v.id.clone(), version.clone()).as_ref() != Some(version) {
                names.push(format!("{} {version}", title(&v.id)));
            }
        }
        if !names.is_empty() {
            let _ = settings::save(&hub.file, &s);
        }
    }
    #[cfg(desktop)]
    if !names.is_empty() && hub.watching() {
        desktop::notify(app, &names);
    }
}

fn title(id: &str) -> String {
    if id == "perecix" {
        return "Perecix".into();
    }
    let mut c = id.chars();
    format!("Perecix {}{}", c.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default(), c.as_str())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(desktop)]
    let builder = builder
        .plugin(tauri_plugin_single_instance::init(|app, _, _| desktop::show(app)))
        .plugin(desktop::autostart())
        .plugin(tauri_plugin_notification::init())
        .on_window_event(|window, e| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                let app = window.app_handle();
                if app.state::<Hub>().watching() {
                    api.prevent_close();
                    desktop::hide(app);
                }
            }
        });
    builder
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let file = settings::file(&app.path().app_config_dir()?);
            let list = file.with_file_name("catalog.signed.json");
            app.manage(Hub {
                catalog: RwLock::new(known(&list)),
                list,
                http: hub_core::client(),
                latest: Mutex::default(),
                settings: Mutex::new(settings::load(&file)),
                file,
                busy: AtomicBool::new(false),
            });
            let handle = app.handle().clone();
            #[cfg(desktop)]
            {
                desktop::build_tray(&handle)?;
                if std::env::args().any(|a| a == desktop::HIDDEN) {
                    desktop::hide(&handle);
                    // Nobody opens the window now, so the first look is ours.
                    let h = handle.clone();
                    tauri::async_runtime::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(60)).await;
                        look(&h).await;
                        if let Ok(all) = views(&h).await {
                            tell(&h, &all);
                        }
                    });
                } else {
                    desktop::show(&handle);
                }
            }
            tauri::async_runtime::spawn(watch(handle));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![apps, check, install, uninstall, launch, page, get_settings, set_settings])
        .build(tauri::generate_context!())
        .expect("Perecix could not start")
        .run(|_app, _e| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = _e {
                desktop::show(_app);
            }
        });
}

#[cfg(test)]
mod tests {
    #[test]
    fn one_version_everywhere() {
        for file in [include_str!("../tauri.conf.json"), include_str!("../../package.json")] {
            let v: serde_json::Value = serde_json::from_str(file).unwrap();
            assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
        }
    }

    #[test]
    fn names() {
        assert_eq!(super::title("perecix"), "Perecix");
        assert_eq!(super::title("safe"), "Perecix Safe");
    }
}
