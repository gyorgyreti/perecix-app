//! macOS: the app's bundle comes in a .tar.gz, and is swapped in one step: the old one is put aside first, and put back
//! if anything fails.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use objc2_foundation::{NSFileManager, NSString, NSURL};

use crate::{io, App, Error, Installed, Kind, Macos};

fn plist(bundle: &Path, key: &str) -> Option<String> {
    let out = Command::new("/usr/libexec/PlistBuddy")
        .args(["-c", &format!("Print :{key}")])
        .arg(bundle.join("Contents/Info.plist"))
        .output()
        .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn mac(app: &App) -> Result<&Macos, Error> {
    app.macos.as_ref().ok_or(Error::Unavailable)
}

/// Where apps are looked for: everybody's folder, then the user's own.
fn folders() -> Vec<PathBuf> {
    let own = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Applications"));
    std::iter::once(PathBuf::from("/Applications")).chain(own).collect()
}

pub fn installed(app: &App) -> Option<Installed> {
    let m = app.macos.as_ref()?;
    folders().iter().flat_map(|f| m.names.iter().map(move |n| f.join(n))).find_map(|path| {
        if !path.is_dir() || plist(&path, "CFBundleIdentifier")? != m.bundle_id {
            return None;
        }
        Some(Installed { version: plist(&path, "CFBundleShortVersionString")?, path })
    })
}

pub fn this_program() -> Option<Installed> {
    let exe = std::env::current_exe().ok()?;
    let bundle = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app"))?;
    Some(Installed { version: env!("CARGO_PKG_VERSION").into(), path: bundle.to_path_buf() })
}

/// The app's processes: those started from inside its bundle.
fn processes(bundle: &Path) -> Vec<String> {
    let inside = format!("{}/Contents/MacOS/", bundle.display());
    let Ok(out) = Command::new("/bin/ps").args(["-axo", "pid=,comm="]).output() else { return vec![] };
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| l.trim().split_once(' '))
        .filter(|(_, command)| command.trim().starts_with(&inside))
        .map(|(pid, _)| pid.to_string())
        .collect()
}

/// Asks the app to close (never by force), and waits for it. Was it running?
fn close(bundle: &Path) -> Result<bool, Error> {
    let pids = processes(bundle);
    if pids.is_empty() {
        return Ok(false);
    }
    let _ = Command::new("/bin/kill").arg("-TERM").args(&pids).status();
    let start = Instant::now();
    while !processes(bundle).is_empty() {
        if start.elapsed() > Duration::from_secs(10) {
            return Err(Error::Running);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(true)
}

/// A hidden folder beside the app's place (the swap is a rename only on the same disk), removed at the end.
struct Staging(PathBuf);

impl Staging {
    fn new(folder: &Path) -> std::io::Result<Self> {
        let p = folder.join(format!(".perecix-{}", std::process::id()));
        std::fs::create_dir(&p)?;
        Ok(Self(p))
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// "14.2" >= "11.0"
fn system_is_enough(needed: &str) -> bool {
    let now = Command::new("/usr/bin/sw_vers").arg("-productVersion").output();
    now.map(|o| !crate::newer(needed, String::from_utf8_lossy(&o.stdout).trim())).unwrap_or(true)
}

pub fn install(app: &App, before: Option<&Installed>, data: &[u8]) -> Result<(), Error> {
    let m = mac(app)?;
    let (staging, place) = match before {
        Some(b) => {
            let p = b.path.to_string_lossy();
            if app.kind == Kind::Hub && (p.starts_with("/Volumes/") || p.contains("/AppTranslocation/")) {
                return Err(Error::Misplaced);
            }
            (Staging::new(b.path.parent().ok_or(Error::Install)?).map_err(io)?, b.path.clone())
        }
        None => {
            let name = m.names.first().ok_or(Error::Unavailable)?;
            let mut last = Error::Permission;
            let found = folders().into_iter().find_map(|f| {
                let _ = std::fs::create_dir(&f); // the user's own folder may not exist yet
                match Staging::new(&f) {
                    Ok(s) => Some((s, f.join(name))),
                    Err(e) => {
                        last = io(e);
                        None
                    }
                }
            });
            found.ok_or(last)?
        }
    };
    if before.is_none() && place.exists() {
        return Err(Error::Install); // something else has this name: it is not ours to replace
    }

    let archive = staging.0.join("app.tar.gz");
    std::fs::write(&archive, data).map_err(io)?;
    let fresh = staging.0.join("new.app");
    std::fs::create_dir(&fresh).map_err(io)?;
    let unpacked =
        Command::new("/usr/bin/tar").arg("-xzf").arg(&archive).arg("-C").arg(&fresh).args(["--strip-components", "1"]).status();
    if !unpacked.map_err(io)?.success() || plist(&fresh, "CFBundleIdentifier").as_deref() != Some(&m.bundle_id) {
        return Err(Error::Install);
    }
    if plist(&fresh, "LSMinimumSystemVersion").is_some_and(|v| !system_is_enough(&v)) {
        return Err(Error::OldSystem);
    }

    // This program itself cannot wait for its own end: a running program's bundle may be moved on macOS.
    let was_running = app.kind != Kind::Hub && before.is_some() && close(&place)?;
    let swapped = swap(&place, &fresh, before.is_some().then(|| staging.0.join("old.app")));
    if was_running {
        let _ = open(&place); // the new one, or the old one if the swap failed
    }
    swapped
}

/// Puts `fresh` at `place`; what was there goes to `aside`, and comes back if this fails.
fn swap(place: &Path, fresh: &Path, aside: Option<PathBuf>) -> Result<(), Error> {
    if let Some(a) = &aside {
        std::fs::rename(place, a).map_err(io)?;
    }
    std::fs::rename(fresh, place).map_err(|e| {
        if let Some(a) = &aside {
            let _ = std::fs::rename(a, place);
        }
        io(e)
    })
}

pub fn uninstall(_: &App, at: &Installed) -> Result<(), Error> {
    close(&at.path)?;
    let url = NSURL::fileURLWithPath(&NSString::from_str(&at.path.to_string_lossy()));
    NSFileManager::defaultManager()
        .trashItemAtURL_resultingItemURL_error(&url, None)
        .map_err(|_| Error::Permission)
}

fn open(bundle: &Path) -> Result<(), Error> {
    match Command::new("/usr/bin/open").arg(bundle).status() {
        Ok(s) if s.success() => Ok(()),
        _ => Err(Error::Install),
    }
}

pub fn launch(_: &App, at: &Installed) -> Result<(), Error> {
    open(&at.path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_swap_leaves_the_old_app() {
        let t = std::env::temp_dir().join(format!("perecix-swap-{}", std::process::id()));
        let (place, fresh, aside) = (t.join("App.app"), t.join("new.app"), t.join("old.app"));
        std::fs::create_dir_all(place.join("old")).unwrap();
        assert!(swap(&place, &fresh, Some(aside.clone())).is_err(), "there is no new one");
        assert!(place.join("old").is_dir() && !aside.exists());
        std::fs::create_dir_all(fresh.join("new")).unwrap();
        swap(&place, &fresh, Some(aside.clone())).unwrap();
        assert!(place.join("new").is_dir() && aside.join("old").is_dir());
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn the_system_is_new_enough() {
        assert!(system_is_enough("11.0"));
        assert!(!system_is_enough("99.0"));
    }
}
