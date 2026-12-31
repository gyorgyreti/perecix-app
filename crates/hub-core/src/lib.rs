//! What the Perecix app does, without its window: which apps can be installed on this machine, which are, whether there
//! is a newer version, and installing, updating, starting and removing them.

mod catalog;
mod release;

#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;
#[cfg(not(any(windows, target_os = "macos")))]
#[path = "other.rs"]
mod system;

use std::path::PathBuf;

use serde::Serialize;

pub use catalog::{target, App, Catalog, Kind, Macos, Reason, Windows};
pub use release::{client, download, latest, newer, Release};
pub use system::this_program;

/// What can go wrong. The user interface has a text for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Error {
    Offline,
    /// The release page answered something unusable.
    Server,
    /// The newest release is not out for this system yet.
    NotYet,
    /// Not signed by us: nothing was installed.
    Signature,
    /// The system did not let us change the app's folder.
    Permission,
    /// Windows asked for an administrator, and the answer was no.
    Declined,
    /// The app is running and did not close.
    Running,
    /// This system is too old for the app.
    OldSystem,
    /// This program runs from the disk image: it must be moved to Applications first.
    Misplaced,
    /// The installer finished with an error, or the new version is not there after it.
    Install,
    Uninstall,
    NotInstalled,
    Unavailable,
    Busy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub version: String,
    /// Windows: the folder; macOS: the bundle.
    pub path: PathBuf,
}

/// Is it on this machine? This program itself is looked for where it runs from.
pub fn installed(app: &App) -> Option<Installed> {
    if app.kind == Kind::Hub {
        return this_program();
    }
    system::installed(app)
}

/// Installs the app, or updates it in place; an app that was running is started again. For this program itself on
/// Windows it returns once its installer has started: the caller must exit.
pub fn install(app: &App, release: &Release, data: &[u8]) -> Result<(), Error> {
    if app.unavailable(std::env::consts::OS, std::env::consts::ARCH).is_some() {
        return Err(Error::Unavailable);
    }
    let before = installed(app);
    if app.kind == Kind::Hub && before.is_none() {
        return Err(Error::Misplaced);
    }
    system::install(app, before.as_ref(), data)?;
    if app.kind == Kind::Hub {
        return Ok(());
    }
    match installed(app) {
        Some(now) if !newer(&release.version, &now.version) => Ok(()),
        _ => Err(Error::Install),
    }
}

/// Removes the app. What the user made in it stays.
pub fn uninstall(app: &App) -> Result<(), Error> {
    system::uninstall(app, &installed(app).ok_or(Error::NotInstalled)?)
}

pub fn launch(app: &App) -> Result<(), Error> {
    system::launch(app, &installed(app).ok_or(Error::NotInstalled)?)
}

#[cfg_attr(not(any(windows, target_os = "macos")), allow(dead_code))]
fn io(e: std::io::Error) -> Error {
    if e.kind() == std::io::ErrorKind::PermissionDenied { Error::Permission } else { Error::Install }
}
