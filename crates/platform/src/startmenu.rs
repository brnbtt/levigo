//! StartAllBack, a program that puts a Start menu of its own in the place of the one of Windows. It reads this setting
//! each time Start is opened, so a change counts at once.
use crate::util::{reg_set_u32, reg_u32};
use std::path::PathBuf;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;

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
    reg_set_u32(HKEY_CURRENT_USER, KEY, CHOICE, v).is_ok()
}
