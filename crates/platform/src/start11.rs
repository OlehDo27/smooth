//! The groups of tiles Start11 keeps in the registry. Only read, never changed.
use crate::util::{reg_keys, reg_text};
use smooth_core::tiles::{self, Group};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

const INI: &str = r"Software\Stardock\Start8\Start8.ini";
/// More than anyone has.
const MOST: usize = 200;

pub fn groups() -> Vec<Group> {
    // Values are numbered from 0, without a gap.
    let lines = |key: &str| (0..MOST).map_while(|n| reg_text(HKEY_CURRENT_USER, key, &n.to_string())).collect::<Vec<_>>();
    if !reg_keys(HKEY_CURRENT_USER, INI).iter().any(|k| k == "Groups") {
        return vec![];
    }
    let list: Vec<_> = lines(&format!("{INI}\\Groups"))
        .into_iter()
        .map(|line| {
            let tiles = lines(&format!("{INI}\\GroupContents\\{}", line.split('|').next().unwrap_or("")));
            (line, tiles)
        })
        .collect();
    tiles::start11(&list)
}
