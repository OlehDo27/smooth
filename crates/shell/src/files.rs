//! rustyfiles, the file manager that goes with Smooth. Its own setup is fetched from the page of its author and checked,
//! and from then on it updates itself. Folders open in it only when the user says so: it asks that by itself.
use crate::jobs::{Link, Msg};
use smooth_core::i18n::tr;
use smooth_core::release::{self, Asset};
use smooth_platform::util::{sha256, thread};
use smooth_platform::web;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

const REPO: &str = "gelenmedya/rustyfiles";
const SETUP: &str = "rustyfiles-win-Setup.exe";
/// Nothing that setup has a reason to be bigger than.
const LARGEST: u64 = 256 << 20;
/// What it starts with, unless there are settings already.
const SETTINGS: &str = include_str!("../../core/src/rustyfiles.toml");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Files {
    Missing,
    Coming,
    There,
}

pub fn program() -> PathBuf {
    crate::install::folder("LOCALAPPDATA", r"rustyfiles\current\rustyfiles.exe")
}
pub fn stage() -> Files {
    if program().is_file() {
        Files::There
    } else {
        Files::Missing
    }
}

pub fn fetch(link: &Link) {
    let link = link.clone();
    thread("files", move || link.send(Msg::FileManager(add())));
}

/// Fetch it and set it up, without a question and without starting it.
pub fn add() -> Result<PathBuf, String> {
    if stage() == Files::There {
        return Ok(program());
    }
    let b = newest()?;
    settings(&crate::install::folder("APPDATA", r"rustyfiles\settings.toml"))?;
    // A folder of its own: a program looks for its libraries next to itself first.
    let dir = std::env::temp_dir().join(format!("smooth-files-{}", std::process::id()));
    std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
    let done = run(&dir.join(SETUP), &b);
    let _ = std::fs::remove_dir_all(&dir);
    done?;
    match stage() {
        Files::There => Ok(program()),
        _ => Err(tr("Its setup ended without installing it").into()),
    }
}
/// Its newest setup, exactly as it was published.
fn newest() -> Result<Vec<u8>, String> {
    let json = web::get(&format!("https://api.github.com/repos/{REPO}/releases/latest")).map_err(|_| tr("GitHub does not answer").to_string())?;
    let f = release::file_of(&json, REPO, SETUP, LARGEST).ok_or(tr("There is nothing to install right now"))?;
    let b = web::fetch(&f.url, LARGEST as usize, |_| {}).map_err(|e| e.message())?;
    check(&f, &b)?;
    Ok(b)
}
fn check(f: &Asset, b: &[u8]) -> Result<(), String> {
    if b.len() as u64 != f.size || sha256(b) != f.sum {
        return Err(tr("What arrived is not what was published").into());
    }
    Ok(())
}
fn settings(to: &Path) -> Result<(), String> {
    if to.exists() {
        return Ok(());
    }
    std::fs::create_dir_all(to.parent().unwrap_or(to)).and_then(|_| std::fs::write(to, SETTINGS)).map_err(|e| e.to_string())
}
fn run(setup: &Path, b: &[u8]) -> Result<(), String> {
    std::fs::write(setup, b).map_err(|e| e.to_string())?;
    let s = Command::new(setup).arg("--silent").creation_flags(CREATE_NO_WINDOW.0).status().map_err(|e| e.to_string())?;
    s.success().then_some(()).ok_or(tr("Its setup ended without installing it").into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_was_published() {
        let f = Asset { url: String::new(), api: String::new(), size: 3, sum: sha256(b"abc") };
        assert!(check(&f, b"abc").is_ok() && check(&f, b"abd").is_err() && check(&f, b"abcd").is_err());
    }
    /// Needs the network and fetches about 55 MB; nothing is started.
    #[test]
    #[ignore]
    fn the_real_setup() {
        let b = newest().unwrap();
        assert!(b.starts_with(b"MZ") && b.windows(6).any(|w| w == b"silent"), "{} bytes", b.len());
    }
    #[test]
    fn settings_that_are_there_stay() {
        let dir = std::env::temp_dir().join(format!("smooth-settings-{}", std::process::id()));
        let f = dir.join("a").join("settings.toml");
        settings(&f).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), SETTINGS);
        std::fs::write(&f, "theme = \"light\"").unwrap();
        settings(&f).unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "theme = \"light\"");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
