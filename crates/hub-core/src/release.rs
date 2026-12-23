//! An app's newest release: `latest.json` (the format of Tauri's updater), the download and its signature.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD, Engine};
use minisign_verify::{PublicKey, Signature};
use serde::Deserialize;

use crate::{App, Error};

const MAX_FILE: u64 = 500 * 1024 * 1024;

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub version: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub pub_date: Option<String>,
    pub platforms: HashMap<String, File>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct File {
    pub url: String,
    pub signature: String,
}

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent("Perecix")
        .connect_timeout(Duration::from_secs(15))
        .read_timeout(Duration::from_secs(30))
        .build()
        .expect("http client")
}

/// The newest release, if it is already out for this system (`target`): the files of a release arrive one by one, the
/// slowest may come many minutes after the first.
pub async fn latest(http: &reqwest::Client, app: &App, target: &str) -> Result<Release, Error> {
    let answer = http.get(app.manifest_url()).send().await.map_err(|_| Error::Offline)?;
    if !answer.status().is_success() {
        return Err(Error::Server);
    }
    let body = answer.bytes().await.map_err(|_| Error::Offline)?;
    let r = read(&body)?;
    let out = match app.apk_url(&r.version).filter(|_| target == "android") {
        Some(apk) => http.head(apk).send().await.map_err(|_| Error::Offline)?.status().is_success(),
        None => r.platforms.contains_key(target),
    };
    if out { Ok(r) } else { Err(Error::NotYet) }
}

fn read(body: &[u8]) -> Result<Release, Error> {
    let r: Release = serde_json::from_slice(body).map_err(|_| Error::Server)?;
    if parts(&r.version).is_some() { Ok(r) } else { Err(Error::Server) }
}

/// Downloads the app's file for this system. It is returned only if its signature is right.
pub async fn download(
    http: &reqwest::Client,
    app: &App,
    release: &Release,
    target: &str,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<Vec<u8>, Error> {
    let file = release.platforms.get(target).ok_or(Error::Server)?;
    if !file.url.starts_with(&app.files_prefix()) || file.url.contains("..") {
        return Err(Error::Signature);
    }
    let mut answer = http.get(&file.url).send().await.map_err(|_| Error::Offline)?;
    if !answer.status().is_success() {
        return Err(Error::Server);
    }
    let total = answer.content_length();
    let mut data = Vec::new();
    while let Some(chunk) = answer.chunk().await.map_err(|_| Error::Offline)? {
        data.extend_from_slice(&chunk);
        if data.len() as u64 > MAX_FILE {
            return Err(Error::Server);
        }
        progress(data.len() as u64, total);
    }
    verify(app, &data, &file.signature, &release.version)?;
    Ok(data)
}

fn text(encoded: &str) -> Result<String, Error> {
    let raw = STANDARD.decode(encoded.trim()).map_err(|_| Error::Signature)?;
    String::from_utf8(raw).map_err(|_| Error::Signature)
}

pub(crate) fn public_key(app: &App) -> Result<PublicKey, Error> {
    let key = app.pubkey.as_deref().ok_or(Error::Signature)?;
    PublicKey::decode(&text(key)?).map_err(|_| Error::Signature)
}

/// The signature must be from the app's own key, and made for this very version: an old, once valid file cannot be
/// passed off as a new one.
fn verify(app: &App, data: &[u8], signature: &str, version: &str) -> Result<(), Error> {
    match signed_version(&public_key(app)?, data, signature)? {
        Some(v) if v != version => Err(Error::Signature),
        _ => Ok(()),
    }
}

/// Checks the signature; the answer is the version it was made for, if it says one.
pub(crate) fn signed_version(key: &PublicKey, data: &[u8], signature: &str) -> Result<Option<String>, Error> {
    let signature = Signature::decode(&text(signature)?).map_err(|_| Error::Signature)?;
    key.verify(data, &signature, true).map_err(|_| Error::Signature)?;
    // "timestamp:1797983046\tfile:Perecix Safe.app.tar.gz\tversion:0.7.1"
    Ok(signature.trusted_comment().split('\t').find_map(|p| p.trim().strip_prefix("version:")).map(str::to_string))
}

fn parts(version: &str) -> Option<Vec<u64>> {
    let plain = version.trim().trim_start_matches('v').split(['-', '+']).next()?;
    let mut p: Vec<u64> = plain.split('.').map(|n| n.parse().ok()).collect::<Option<_>>()?;
    while p.last() == Some(&0) {
        p.pop();
    }
    Some(p)
}

/// Is `candidate` newer than `installed`? A version that cannot be read is never newer.
pub fn newer(candidate: &str, installed: &str) -> bool {
    match (parts(candidate), parts(installed)) {
        (Some(c), Some(i)) => c.cmp(&i) == Ordering::Greater,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Catalog;

    #[test]
    fn versions() {
        for (a, b, want) in [
            ("0.7.1", "0.7.0", true),
            ("0.10.0", "0.9.9", true),
            ("1.0", "0.99.99", true),
            ("0.7.1", "0.7.1", false),
            ("1.0.0", "1.0", false),
            ("0.7.0", "0.7.1", false),
            ("x", "0.1", false),
            ("0.2", "", false),
        ] {
            assert_eq!(newer(a, b), want, "{a} > {b}");
        }
    }

    // "hello\n", signed as version 1.2.3 with a throwaway key: tauri signer sign --app-version 1.2.3
    const KEY: &str = include_str!("../fixtures/key.pub");
    const SIG: &str = include_str!("../fixtures/hello.sig");

    fn app() -> App {
        let mut a = Catalog::builtin().get("safe").unwrap().clone();
        a.pubkey = Some(KEY.trim().into());
        a
    }

    #[test]
    fn answers() {
        let r = read(br#"{"version":"1.2.3","platforms":{"windows-x86_64":{"url":"u","signature":"s"}}}"#).unwrap();
        assert!(r.platforms.contains_key("windows-x86_64") && !r.platforms.contains_key("darwin-aarch64"));
        for bad in ["", "<html>", "{}", r#"{"version":"new","platforms":{}}"#] {
            assert_eq!(read(bad.as_bytes()).err(), Some(Error::Server), "{bad}");
        }
    }

    #[test]
    fn signatures() {
        verify(&app(), b"hello\n", SIG, "1.2.3").unwrap();
        assert_eq!(verify(&app(), b"hellO\n", SIG, "1.2.3"), Err(Error::Signature), "changed file");
        assert_eq!(verify(&app(), b"hello\n", SIG, "1.2.4"), Err(Error::Signature), "old file as a new version");
        let safe = Catalog::builtin().get("safe").unwrap().clone();
        assert_eq!(verify(&safe, b"hello\n", SIG, "1.2.3"), Err(Error::Signature), "another key");
        assert_eq!(verify(&app(), b"hello\n", "", "1.2.3"), Err(Error::Signature), "no signature");
    }
}
