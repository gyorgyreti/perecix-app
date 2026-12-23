//! Systems where nothing can be installed from here: on Android the APK is opened in the browser, for the others there
//! is no app yet.

use crate::{App, Error, Installed};

pub fn this_program() -> Option<Installed> {
    None
}

pub fn installed(_: &App) -> Option<Installed> {
    None
}

pub fn install(_: &App, _: Option<&Installed>, _: &[u8]) -> Result<(), Error> {
    Err(Error::Unavailable)
}

pub fn uninstall(_: &App, _: &Installed) -> Result<(), Error> {
    Err(Error::Unavailable)
}

pub fn launch(_: &App, _: &Installed) -> Result<(), Error> {
    Err(Error::Unavailable)
}
