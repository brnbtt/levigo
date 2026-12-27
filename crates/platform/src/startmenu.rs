//! StartAllBack, a program that puts a Start menu of its own in the place of the one of Windows. It keeps its
//! settings in the memory of Explorer and has to be told to read them again.
use crate::util::{reg_set_u32, reg_u32};
use std::path::PathBuf;
use windows::core::w;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};

const KEY: &str = r"Software\StartIsBack";
/// 0: its own menu; 1: that of Windows.
const CHOICE: &str = "WinkeyFunction";

/// Whether it is here and switched on.
pub fn installed() -> bool {
    let homes = ["LOCALAPPDATA", "ProgramFiles"].iter().filter_map(std::env::var_os).map(PathBuf::from);
    homes.map(|h| h.join(r"StartAllBack\StartAllBackX64.dll")).any(|f| f.exists()) && reg_u32(HKEY_CURRENT_USER, KEY, "Disabled") != Some(1)
}
pub fn choice() -> u32 {
    reg_u32(HKEY_CURRENT_USER, KEY, CHOICE).unwrap_or(0)
}
pub fn choose(v: u32) -> bool {
    let before = choice();
    let write = |v| reg_set_u32(HKEY_CURRENT_USER, KEY, CHOICE, v).is_ok();
    let done = write(v) && reload();
    if !done {
        write(before);
    }
    done
}
/// What its own settings window sends to the taskbar after a change.
fn reload() -> bool {
    let Some(bar) = crate::taskbar::explorer_bars().first().copied() else { return false };
    unsafe { SendMessageTimeoutW(bar, WM_SETTINGCHANGE, WPARAM(0), LPARAM(w!("SIBSettings").as_ptr() as isize), SMTO_ABORTIFHUNG, 1500, None).0 != 0 }
}
