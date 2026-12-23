//! The apps this program knows. The list, with each app's public key, is built into the program: whoever can
//! change a web page still cannot make it install something else.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Catalog {
    pub apps: Vec<App>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    App,
    /// Installed in its own way: only described here.
    Guide,
    /// This program itself.
    #[serde(rename = "self")]
    Hub,
}

#[derive(Debug, Clone, Deserialize)]
pub struct App {
    pub id: String,
    pub kind: Kind,
    pub repo: String,
    /// The key its releases are signed with. None: it has no release to install yet.
    pub pubkey: Option<String>,
    pub targets: Vec<String>,
    pub apk: Option<String>,
    pub windows: Option<Windows>,
    pub macos: Option<Macos>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Windows {
    /// Its keys under ...\CurrentVersion\Uninstall, the present name first.
    pub keys: Vec<String>,
    pub exe: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Macos {
    pub bundle_id: String,
    /// Its bundle names, the present one first.
    pub names: Vec<String>,
}

/// Why an app cannot be installed on this machine. The user interface has a text for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reason {
    /// Installed in its own way, see its guide.
    Guide,
    /// It runs on this system, but there is no release yet.
    NoRelease,
    /// Only for Apple silicon.
    AppleSilicon,
    /// There is no version for this system.
    System,
    /// There is a version for this system, but not for this processor.
    Processor,
}

impl Catalog {
    pub fn builtin() -> Self {
        serde_json::from_str(include_str!("../catalog.json")).expect("catalog.json")
    }

    pub fn get(&self, id: &str) -> Option<&App> {
        self.apps.iter().find(|a| a.id == id)
    }
}

impl App {
    /// `os` and `arch` as in `std::env::consts`.
    pub fn unavailable(&self, os: &str, arch: &str) -> Option<Reason> {
        if self.kind == Kind::Guide {
            return Some(Reason::Guide);
        }
        let Some(target) = target(os, arch) else { return Some(Reason::System) };
        if self.targets.contains(&target) {
            return self.pubkey.is_none().then_some(Reason::NoRelease);
        }
        let system = target.split('-').next().unwrap_or_default();
        Some(if !self.targets.iter().any(|t| t.split('-').next() == Some(system)) {
            Reason::System
        } else if system == "darwin" {
            Reason::AppleSilicon
        } else {
            Reason::Processor
        })
    }

    pub fn manifest_url(&self) -> String {
        format!("{}/releases/latest/download/latest.json", self.repo)
    }

    /// Every file of a release is under this address; nothing is downloaded from anywhere else.
    pub fn files_prefix(&self) -> String {
        format!("{}/releases/download/", self.repo)
    }

    pub fn apk_url(&self, version: &str) -> Option<String> {
        self.apk.as_ref().map(|name| format!("{}v{version}/{}", self.files_prefix(), name.replace("{version}", version)))
    }
}

/// The name of a system in `latest.json`.
pub fn target(os: &str, arch: &str) -> Option<String> {
    match (os, arch) {
        // Windows on Arm runs x64 programs too.
        ("windows", "x86_64" | "aarch64") => Some("windows-x86_64".into()),
        ("macos", _) => Some(format!("darwin-{arch}")),
        ("linux", _) => Some(format!("linux-{arch}")),
        ("android" | "ios", _) => Some(os.into()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_can_be_installed_where() {
        let c = Catalog::builtin();
        let on = |id: &str, os: &str, arch: &str| c.get(id).unwrap().unavailable(os, arch);
        for (os, arch) in [("windows", "x86_64"), ("windows", "aarch64"), ("macos", "aarch64"), ("macos", "x86_64"), ("android", "aarch64")] {
            assert_eq!(on("safe", os, arch), None, "{os} {arch}");
        }
        assert_eq!(on("notes", "macos", "x86_64"), Some(Reason::AppleSilicon));
        assert_eq!(on("perecix", "macos", "x86_64"), None);
        assert_eq!(on("safe", "windows", "x86"), Some(Reason::System));
        assert_eq!(on("safe", "linux", "x86_64"), Some(Reason::System));
        assert_eq!(on("safe", "ios", "aarch64"), Some(Reason::System));
        assert_eq!(on("notes", "windows", "x86_64"), Some(Reason::NoRelease));
        assert_eq!(on("notes", "android", "aarch64"), Some(Reason::System));
        assert_eq!(on("home", "windows", "x86_64"), Some(Reason::Guide));
    }

    #[test]
    fn a_release_is_signed_for_the_key_the_app_knows() {
        let release: serde_json::Value = serde_json::from_str(include_str!("../../../app/src-tauri/tauri.release.json")).unwrap();
        assert_eq!(release["plugins"]["updater"]["pubkey"].as_str(), Catalog::builtin().get("perecix").unwrap().pubkey.as_deref());
    }

    #[test]
    fn an_app_with_a_key_can_be_found_after_its_install() {
        for a in Catalog::builtin().apps.iter().filter(|a| a.pubkey.is_some()) {
            crate::release::public_key(a).unwrap();
            assert!(a.repo.starts_with("https://github.com/"), "{}", a.id);
            assert!(a.windows.is_some() && a.macos.is_some(), "{}", a.id);
        }
    }

    #[test]
    fn apk_address() {
        let c = Catalog::builtin();
        assert_eq!(
            c.get("safe").unwrap().apk_url("0.7.1").unwrap(),
            "https://github.com/gyorgyreti/perecix-safe/releases/download/v0.7.1/perecix-safe-0.7.1.apk"
        );
    }
}
