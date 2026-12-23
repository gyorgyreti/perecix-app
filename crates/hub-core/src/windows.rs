//! Windows: the apps' own installers (NSIS, made by Tauri) are run without questions, for this user only, so no
//! administrator is needed. What is installed is read from where Windows' Settings reads it.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;

use crate::{io, App, Error, Installed, Kind};

const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

struct Entry {
    root: winreg::HKEY,
    address: String,
    uninstaller: String,
    installed: Installed,
}

fn entry(app: &App) -> Option<Entry> {
    let w = app.windows.as_ref()?;
    for root in [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE] {
        for name in &w.keys {
            let address = format!(r"{UNINSTALL}\{name}");
            let Ok(key) = RegKey::predef(root).open_subkey(&address) else { continue };
            let value = |n: &str| key.get_value::<String, _>(n).unwrap_or_default();
            let path = PathBuf::from(value("InstallLocation").trim_matches('"'));
            let version = value("DisplayVersion");
            if path.join(&w.exe).is_file() {
                return Some(Entry { root, address, uninstaller: value("UninstallString"), installed: Installed { version, path } });
            }
        }
    }
    None
}

pub fn installed(app: &App) -> Option<Installed> {
    entry(app).map(|e| e.installed)
}

pub fn this_program() -> Option<Installed> {
    let path = std::env::current_exe().ok()?.parent()?.to_path_buf();
    Some(Installed { version: env!("CARGO_PKG_VERSION").into(), path })
}

fn exe(app: &App) -> Result<&str, Error> {
    Ok(&app.windows.as_ref().ok_or(Error::Unavailable)?.exe)
}

fn running(exe: &str) -> bool {
    Command::new("tasklist")
        .args(["/NH", "/FO", "CSV", "/FI", &format!("IMAGENAME eq {exe}")])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_lowercase().contains(&format!("\"{}\"", exe.to_lowercase())))
        .unwrap_or(false)
}

/// A folder only for this run, removed at the end.
struct Temp(PathBuf);

impl Temp {
    fn new() -> Result<Self, Error> {
        let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
        let p = std::env::temp_dir().join(format!("perecix-{}-{nanos}", std::process::id()));
        std::fs::create_dir(&p).map_err(io)?;
        Ok(Self(p))
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn install(app: &App, before: Option<&Installed>, data: &[u8]) -> Result<(), Error> {
    let temp = Temp::new()?;
    let setup = temp.0.join("setup.exe");
    std::fs::write(&setup, data).map_err(io)?;
    let mut run = Command::new(&setup);
    if app.kind == Kind::Hub {
        // A small progress window, then the new version starts. The installer replaces this very program, so the
        // caller exits, and the folder stays for Windows to clean up.
        run.args(["/P", "/R", "/UPDATE"]).spawn().map_err(io)?;
        std::mem::forget(temp);
        return Ok(());
    }
    run.arg("/S");
    if before.is_some() {
        run.arg("/UPDATE"); // keeps the shortcuts as the user left them
    }
    let was_running = running(exe(app)?);
    let status = run.status().map_err(io)?;
    if !status.success() {
        return Err(Error::Install);
    }
    if was_running {
        let _ = launch(app, &installed(app).ok_or(Error::Install)?);
    }
    Ok(())
}

pub fn uninstall(app: &App, _: &Installed) -> Result<(), Error> {
    let e = entry(app).ok_or(Error::NotInstalled)?;
    let program = Path::new(e.uninstaller.trim().trim_matches('"'));
    if !program.starts_with(&e.installed.path) {
        return Err(Error::Uninstall);
    }
    Command::new(program).arg("/S").status().map_err(io)?;
    // The uninstaller goes on from a copy of itself, and its entry is the last thing it removes.
    let start = Instant::now();
    while RegKey::predef(e.root).open_subkey(&e.address).is_ok() {
        if start.elapsed() > Duration::from_secs(60) {
            return Err(Error::Uninstall);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    if installed(app).is_some() { Err(Error::Uninstall) } else { Ok(()) }
}

pub fn launch(app: &App, at: &Installed) -> Result<(), Error> {
    Command::new(at.path.join(exe(app)?)).current_dir(&at.path).spawn().map(|_| ()).map_err(io)
}
