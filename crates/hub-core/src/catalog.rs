//! The apps this program knows. The list, with each app's public key, is built into the program, and a newer one is
//! taken from its releases, so a new app needs no new version of this program. It is taken only if it is signed with
//! this program's own key: whoever can change a web page still cannot make it install something else.

use std::collections::{BTreeMap, HashSet};

use minisign_verify::PublicKey;
use serde::Deserialize;

use crate::{release, Error};

/// The signed list, on a release of its own that is never "the latest".
const NEWEST: &str = "https://github.com/gyorgyreti/perecix-app/releases/download/catalog/catalog.signed.json";
const MAX_LIST: usize = 1024 * 1024;

#[derive(Debug, Clone)]
pub struct Catalog {
    /// Grows with every change: an old list, however well signed, never replaces a newer one.
    pub serial: u64,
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
    /// What it is good for, by language ("en", "hu").
    #[serde(default)]
    pub about: BTreeMap<String, String>,
    /// The drawing of its mark, if this program was made before the app (see perecix-logo.js).
    #[serde(default)]
    pub logo: Option<serde_json::Value>,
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
        Self::read(include_str!("../catalog.json")).expect("catalog.json")
    }

    /// An entry this program cannot use is left out, the others stay: it may be meant for a newer version ("needs").
    fn read(text: &str) -> Option<Self> {
        #[derive(Deserialize)]
        struct Raw {
            serial: u64,
            apps: Vec<serde_json::Value>,
        }
        let raw: Raw = serde_json::from_str(text).ok()?;
        let mut seen = HashSet::new();
        let apps = raw
            .apps
            .into_iter()
            .filter(|v| v["needs"].as_str().is_none_or(|n| !release::newer(n, env!("CARGO_PKG_VERSION"))))
            .filter_map(|v| serde_json::from_value::<App>(v).ok())
            .filter(|a| a.usable() && seen.insert(a.id.clone()))
            .collect();
        Some(Self { serial: raw.serial, apps })
    }

    /// A list as it is published: `{"catalog": "<the text of catalog.json>", "signature": "..."}`.
    pub fn signed(published: &[u8]) -> Result<Self, Error> {
        let own = Self::builtin();
        let own = own.apps.iter().find(|a| a.kind == Kind::Hub).ok_or(Error::Signature)?;
        Self::open(published, &release::public_key(own)?)
    }

    fn open(published: &[u8], key: &PublicKey) -> Result<Self, Error> {
        #[derive(Deserialize)]
        struct Published {
            catalog: String,
            signature: String,
        }
        let p: Published = serde_json::from_slice(published).map_err(|_| Error::Server)?;
        let signed_as = release::signed_version(key, p.catalog.as_bytes(), &p.signature)?;
        let mut list = Self::read(&p.catalog).ok_or(Error::Server)?;
        // Signed as this very list: no other file signed with the key can be passed off as one, nor the other way round.
        if signed_as != Some(format!("catalog-{}", list.serial)) {
            return Err(Error::Signature);
        }
        // Where this program itself comes from, and its key, are never changed from outside.
        list.apps.retain(|a| a.kind != Kind::Hub);
        let own = Self::builtin().apps.into_iter().filter(|a| a.kind == Kind::Hub);
        list.apps.splice(0..0, own);
        Ok(list)
    }

    /// The published list, if it is newer than this one; with it the bytes to keep for the next start.
    pub async fn newer(&self, http: &reqwest::Client) -> Result<Option<(Self, Vec<u8>)>, Error> {
        let answer = http.get(NEWEST).send().await.map_err(|_| Error::Offline)?;
        if !answer.status().is_success() {
            return Err(Error::Server);
        }
        if answer.content_length().is_some_and(|n| n > MAX_LIST as u64) {
            return Err(Error::Server);
        }
        let data = answer.bytes().await.map_err(|_| Error::Offline)?;
        let list = Self::signed(&data)?;
        Ok((list.serial > self.serial).then(|| (list, data.to_vec())))
    }

    pub fn get(&self, id: &str) -> Option<&App> {
        self.apps.iter().find(|a| a.id == id)
    }
}

/// A name for one file or folder, never a way to somewhere else.
fn plain(name: &str) -> bool {
    !name.trim().is_empty() && !name.starts_with('.') && !name.contains(['/', '\\', ':', '\0'])
}

impl App {
    /// Is the entry complete, and does it name only what it may? What is named here gets replaced and removed.
    fn usable(&self) -> bool {
        let ours = self.repo.starts_with("https://github.com/gyorgyreti/") && !self.repo.contains("..");
        !self.id.is_empty()
            && self.id.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && (ours || (self.repo.is_empty() && self.kind == Kind::Guide))
            && self.apk.as_deref().is_none_or(plain)
            && self.windows.as_ref().is_none_or(|w| !w.keys.is_empty() && w.keys.iter().all(|k| plain(k)) && plain(&w.exe) && w.exe.ends_with(".exe"))
            && self.macos.as_ref().is_none_or(|m| !m.bundle_id.is_empty() && !m.names.is_empty() && m.names.iter().all(|n| plain(n) && n.ends_with(".app")))
            && (self.pubkey.is_none() || (release::public_key(self).is_ok() && self.places_known()))
    }

    /// Is it said where it is installed, on every system it has a version for?
    fn places_known(&self) -> bool {
        let on = |system: &str| self.targets.iter().any(|t| t.split('-').next() == Some(system));
        !self.targets.is_empty() && (self.windows.is_some() || !on("windows")) && (self.macos.is_some() || !on("darwin"))
    }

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
            assert_eq!(on("notes", os, arch), None, "{os} {arch}");
        }
        for (os, arch) in [("windows", "x86_64"), ("macos", "aarch64"), ("macos", "x86_64")] {
            assert_eq!(on("capture", os, arch), None, "{os} {arch}");
            assert_eq!(on("scripts", os, arch), None, "{os} {arch}");
        }
        assert_eq!(on("scripts", "android", "aarch64"), Some(Reason::System));
        assert_eq!(on("capture", "android", "aarch64"), Some(Reason::System));
        assert_eq!(on("perecix", "macos", "x86_64"), None);
        assert_eq!(on("safe", "windows", "x86"), Some(Reason::System));
        assert_eq!(on("safe", "linux", "x86_64"), Some(Reason::System));
        assert_eq!(on("safe", "ios", "aarch64"), Some(Reason::System));
        assert_eq!(on("home", "windows", "x86_64"), Some(Reason::Guide));
        let mut coming = c.get("notes").unwrap().clone();
        coming.pubkey = None;
        coming.targets = vec!["windows-x86_64".into(), "darwin-aarch64".into()];
        assert_eq!(coming.unavailable("windows", "x86_64"), Some(Reason::NoRelease));
        assert_eq!(coming.unavailable("macos", "x86_64"), Some(Reason::AppleSilicon));
        assert_eq!(coming.unavailable("android", "aarch64"), Some(Reason::System));
    }

    #[test]
    fn every_entry_of_the_list_is_usable() {
        let raw: serde_json::Value = serde_json::from_str(include_str!("../catalog.json")).unwrap();
        let c = Catalog::builtin();
        assert_eq!(c.apps.len(), raw["apps"].as_array().unwrap().len());
        for a in c.apps.iter().filter(|a| a.kind != Kind::Hub) {
            assert!(a.about.contains_key("en") && a.about.contains_key("hu"), "{}", a.id);
        }
    }

    #[test]
    fn an_app_can_be_for_one_system_only() {
        let mut a = Catalog::builtin().get("capture").unwrap().clone();
        a.macos = None;
        assert!(!a.usable(), "a Mac version, and it is not known where it goes");
        a.targets = vec!["windows-x86_64".into()];
        assert!(a.usable());
        assert_eq!(a.unavailable("macos", "aarch64"), Some(Reason::System));
        a.windows = None;
        assert!(!a.usable());
    }

    // Lists signed with a throwaway key: fixtures/lists.sh
    fn open(published: &str) -> Result<Catalog, Error> {
        let mut a = Catalog::builtin().get("safe").unwrap().clone();
        a.pubkey = Some(include_str!("../fixtures/lists.pub").trim().into());
        Catalog::open(published.as_bytes(), &release::public_key(&a).unwrap())
    }

    #[test]
    fn a_new_app_comes_with_a_signed_list() {
        let list = open(include_str!("../fixtures/list-7.json")).unwrap();
        assert_eq!(list.serial, 7);
        // Left out: one for a much newer Perecix, one of an unknown kind, one that names a way out of its folder,
        // one from another's repository, and the second of the same name.
        assert_eq!(list.apps.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), ["perecix", "safe", "books"]);
        assert!(list.get("books").unwrap().logo.is_some());
        let (own, built_in) = (list.get("perecix").unwrap(), Catalog::builtin());
        assert_eq!((&own.repo, &own.pubkey), (&built_in.get("perecix").unwrap().repo, &built_in.get("perecix").unwrap().pubkey), "this program's own entry stays");
    }

    #[test]
    fn a_list_that_is_not_ours_is_refused() {
        let good = include_str!("../fixtures/list-7.json");
        assert_eq!(open(&good.replace("books", "bookz")).err(), Some(Error::Signature), "changed");
        assert_eq!(open(include_str!("../fixtures/list-as-a-release.json")).err(), Some(Error::Signature), "signed as something else");
        assert_eq!(open("<html>").err(), Some(Error::Server));
        assert_eq!(Catalog::signed(good.as_bytes()).err(), Some(Error::Signature), "another key");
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
