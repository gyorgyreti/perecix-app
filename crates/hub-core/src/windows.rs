//! Windows: the apps' own installers (NSIS, made by Tauri) are run without questions, for this user only, so no
//! administrator is needed. An app that itself works as administrator says so in its files, and then Windows asks the user.
//! What is installed is read from where Windows' Settings reads it.

use std::os::windows::ffi::OsStrExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use winreg::enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use winreg::RegKey;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_CANCELLED, ERROR_ELEVATION_REQUIRED, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject, INFINITE};
use windows_sys::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SEE_MASK_NO_CONSOLE, SHELLEXECUTEINFOW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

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

/// Starts a program, and waits for its end if asked: was that a success? The switches must need no quotes.
fn run(program: &Path, switches: &[&str], wait: bool) -> Result<bool, Error> {
    let mut c = Command::new(program);
    c.args(switches);
    if let Some(folder) = program.parent() {
        c.current_dir(folder);
    }
    match c.spawn() {
        Ok(mut child) => Ok(!wait || child.wait().map_err(io)?.success()),
        // Only the shell can have the user asked, a plain start is refused.
        Err(e) if e.raw_os_error() == Some(ERROR_ELEVATION_REQUIRED as i32) => through_shell(program, switches, wait),
        Err(e) => Err(io(e)),
    }
}

fn through_shell(program: &Path, switches: &[&str], wait: bool) -> Result<bool, Error> {
    let wide = |s: &std::ffi::OsStr| s.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (file, switches) = (wide(program.as_os_str()), wide(switches.join(" ").as_ref()));
    let folder = wide(program.parent().unwrap_or(Path::new("")).as_os_str());
    let mut i = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // Without Windows' own error box: what went wrong is told in our window. The question to the user still comes.
        fMask: SEE_MASK_FLAG_NO_UI | SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_NO_CONSOLE,
        lpFile: file.as_ptr(),
        lpParameters: switches.as_ptr(),
        lpDirectory: folder.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    // It returns when the user has answered.
    if unsafe { ShellExecuteExW(&mut i) } == 0 {
        let e = std::io::Error::last_os_error();
        return Err(if e.raw_os_error() == Some(ERROR_CANCELLED as i32) { Error::Declined } else { io(e) });
    }
    if i.hProcess.is_null() {
        return if wait { Err(Error::Install) } else { Ok(true) };
    }
    let mut code = 1;
    let good = !wait || unsafe { WaitForSingleObject(i.hProcess, INFINITE) == WAIT_OBJECT_0 && GetExitCodeProcess(i.hProcess, &mut code) != 0 && code == 0 };
    unsafe { CloseHandle(i.hProcess) };
    Ok(good)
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
    if app.kind == Kind::Hub {
        // A small progress window, then the new version starts. The installer replaces this very program, so the
        // caller exits, and the folder stays for Windows to clean up.
        run(&setup, &["/P", "/R", "/UPDATE"], false)?;
        std::mem::forget(temp);
        return Ok(());
    }
    // An update keeps the shortcuts as the user left them.
    let switches: &[&str] = if before.is_some() { &["/S", "/UPDATE"] } else { &["/S"] };
    let was_running = running(exe(app)?);
    if !run(&setup, switches, true)? {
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
    run(program, &["/S"], true)?;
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
    run(&at.path.join(exe(app)?), &[], false).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    // Without a window and without asking anybody: regsvr32 /s fails quietly for a file that is not there.
    #[test]
    fn both_ways_of_starting_tell_how_it_ended() {
        let system = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32");
        for start in [run, through_shell] {
            assert_eq!(start(&system.join("regsvr32.exe"), &["/s", "no-such-file.dll"], true), Ok(false));
            assert_eq!(start(&system.join("rundll32.exe"), &[], true), Ok(true));
            assert!(start(&system.join("no-such-program.exe"), &[], true).is_err());
        }
    }
}
