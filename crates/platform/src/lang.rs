//! The languages of the keyboard, and which of them the user is writing in.
use crate::util::{hwnd, reg_keys, reg_text, text};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::UI::Input::Ime::ImmGetDefaultIMEWnd;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::SHLoadIndirectString;
use windows::Win32::UI::WindowsAndMessaging::*;

const LAYOUTS: &str = r"SYSTEM\CurrentControlSet\Control\Keyboard Layouts";

#[derive(Clone, Debug, PartialEq)]
pub struct Language {
    /// What Windows calls it: the language in the lower half, the keys in the upper one.
    pub id: u32,
    /// Three letters, as on the taskbar of Windows.
    pub code: String,
    /// In the language itself.
    pub name: String,
    /// How the keys are laid out.
    pub keys: String,
}

/// The languages to choose from, in the order Windows goes through them.
pub fn ids() -> Vec<u32> {
    unsafe {
        let mut v = vec![HKL::default(); GetKeyboardLayoutList(None).max(0) as usize];
        let n = GetKeyboardLayoutList(Some(&mut v)).max(0) as usize;
        v.iter().take(n).map(|h| h.0 as usize as u32).collect()
    }
}

/// Everything there is to say about one of them. Reads the registry.
pub fn describe(id: u32) -> Language {
    let name = capital(&locale(id & 0xffff, LOCALE_SNATIVELANGUAGENAME));
    Language { id, code: code(&name), keys: layout(id), name }
}
fn code(name: &str) -> String {
    name.chars().take(3).collect::<String>().to_uppercase()
}
fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}
fn locale(lang: u32, what: u32) -> String {
    let mut b = [0u16; 128];
    unsafe { GetLocaleInfoW(lang, what, Some(&mut b)) };
    text(&b)
}

/// The key of a layout in the registry; `number` finds the one with that `Layout Id`.
fn key(id: u32, number: impl Fn(u32) -> Option<String>) -> Option<String> {
    let keys = id >> 16;
    match keys >> 12 {
        0xf => number(keys & 0xfff),
        // An input method has a layout of its own for each language.
        0xe => Some(format!("{id:08x}")),
        _ => Some(format!("{keys:08x}")),
    }
}
fn layout(id: u32) -> String {
    let at = |k: &str| format!("{LAYOUTS}\\{k}");
    let number = |n: u32| reg_keys(HKEY_LOCAL_MACHINE, LAYOUTS).into_iter().find(|k| reg_text(HKEY_LOCAL_MACHINE, &at(k), "Layout Id").and_then(|t| u32::from_str_radix(&t, 16).ok()) == Some(n));
    let Some(path) = key(id, number).map(|k| at(&k)) else { return String::new() };
    // In the language of Windows, if it has a word for it.
    let own = reg_text(HKEY_LOCAL_MACHINE, &path, "Layout Display Name").and_then(|t| {
        let mut b = [0u16; 128];
        unsafe { SHLoadIndirectString(&HSTRING::from(t), &mut b, None) }.ok()?;
        Some(text(&b)).filter(|t| !t.is_empty())
    });
    own.or_else(|| reg_text(HKEY_LOCAL_MACHINE, &path, "Layout Text")).unwrap_or_default()
}

/// The window the user is writing in.
fn writing() -> HWND {
    let mut g = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    unsafe {
        if GetGUIThreadInfo(0, &mut g).is_ok() && !g.hwndFocus.is_invalid() {
            g.hwndFocus
        } else {
            GetForegroundWindow()
        }
    }
}
/// What is being written in now; 0 if nobody knows.
pub fn current() -> u32 {
    of(crate::util::id(writing()))
}
pub fn of(window: isize) -> u32 {
    unsafe {
        let h = hwnd(window);
        let ask = |h: HWND| GetKeyboardLayout(GetWindowThreadProcessId(h, None)).0 as usize as u32;
        match ask(h) {
            // A console says it belongs to the program that runs in it, and that one has no keyboard.
            0 => ask(ImmGetDefaultIMEWnd(h)),
            id => id,
        }
    }
}

/// Write in this one from now on.
pub fn switch(id: u32) {
    to(crate::util::id(writing()), id);
}
pub fn to(window: isize, id: u32) {
    unsafe {
        // As Windows names it: the upper half has a sign.
        let l = LPARAM(id as i32 as isize);
        let h = hwnd(window);
        let top = GetAncestor(h, GA_ROOT);
        // Some boxes for text do not pass it on, but the window around them listens.
        for h in [h, top].into_iter().take(if top == h || top.is_invalid() { 1 } else { 2 }) {
            let _ = PostMessageW(Some(h), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), l);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn where_windows_keeps_a_layout() {
        let number = |n: u32| (n == 0xa8).then(|| "00020422".to_string());
        assert_eq!(key(0x04190419, number).as_deref(), Some("00000419"));
        assert_eq!(key(0xf0a80422, number).as_deref(), Some("00020422"));
        assert_eq!(key(0xe0010411, number).as_deref(), Some("e0010411"));
        assert_eq!(key(0xf0010409, number), None);
    }
    #[test]
    fn names_as_on_the_taskbar() {
        for (id, c, n) in [(0x04090409, "ENG", "English"), (0x04190419, "РУС", "Русский"), (0x04220422, "УКР", "Українська"), (0x04150415, "POL", "Polski")] {
            let l = describe(id);
            assert_eq!((l.code.as_str(), l.name.as_str()), (c, n));
            assert!(!l.keys.is_empty());
        }
    }
    #[test]
    fn there_is_always_one() {
        assert!(!ids().is_empty());
    }
}
