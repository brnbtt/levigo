//! The shared memory of MSI Afterburner and of RivaTuner Statistics Server. Read only; `core/sensors.rs` knows what is in it.
use crate::util::reg_text;
use smooth_core::sensors::{afterburner, frames, join, overlay, plan, values, Plan, Reading};
use std::path::PathBuf;
use std::time::{Instant, SystemTime};
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::SystemInformation::GetTickCount;

struct View {
    map: HANDLE,
    at: MEMORY_MAPPED_VIEW_ADDRESS,
    size: usize,
}
impl View {
    fn open(name: &str) -> Option<View> {
        unsafe {
            let map = OpenFileMappingW(FILE_MAP_READ.0, false, &HSTRING::from(name)).ok()?;
            let at = MapViewOfFile(map, FILE_MAP_READ, 0, 0, 0);
            let mut v = View { map, at, size: 0 };
            let mut i = MEMORY_BASIC_INFORMATION::default();
            if at.Value.is_null() || VirtualQuery(Some(at.Value), &mut i, size_of_val(&i)) == 0 {
                return None;
            }
            v.size = i.RegionSize;
            Some(v)
        }
    }
    fn read(&self, from: usize, n: usize) -> Option<Vec<u8>> {
        if from.checked_add(n)? > self.size {
            return None;
        }
        let mut v = vec![0u8; n];
        // Somebody else writes to it at any time. At worst a value is from the moment before.
        unsafe { std::ptr::copy_nonoverlapping((self.at.Value as *const u8).add(from), v.as_mut_ptr(), n) };
        Some(v)
    }
}
impl Drop for View {
    fn drop(&mut self) {
        unsafe {
            if !self.at.Value.is_null() {
                let _ = UnmapViewOfFile(self.at);
            }
            let _ = CloseHandle(self.map);
        }
    }
}

#[derive(Default)]
pub struct Sensors {
    /// The layout of the overlay, and when its two files were written.
    plan: Option<([Option<SystemTime>; 2], Plan)>,
    alive: Option<(u32, Instant)>,
}
impl Sensors {
    pub fn read(&mut self) -> Vec<Reading> {
        let mut out = vec![];
        if let Some(v) = View::open("RTSSSharedMemoryV2") {
            let m = |at, n| v.read(at, n);
            out = frames(&m, crate::wins::pid(crate::util::hwnd(crate::wins::foreground())), unsafe { GetTickCount() });
            if let Some((text, frame)) = overlay(&m) {
                // Whoever wrote it may be gone, and the text still there.
                if self.alive.is_none_or(|a| a.0 != frame) {
                    self.alive = Some((frame, Instant::now()));
                }
                if self.alive.is_some_and(|a| a.1.elapsed().as_secs() < 6) {
                    self.look();
                    if let Some((_, p)) = &self.plan {
                        out = join(out, values(p, &text));
                    }
                }
            }
        }
        if let Some(v) = View::open("MAHMSharedMemory") {
            out = join(out, afterburner(&|at, n| v.read(at, n), crate::util::now()));
        }
        out
    }
    /// Read the layout again if it is another one, or was changed.
    fn look(&mut self) {
        let home =
            reg_text(HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Unwinder\RTSS", "InstallDir").map_or_else(|| PathBuf::from(r"C:\Program Files (x86)\RivaTuner Statistics Server"), PathBuf::from);
        let plugin = home.join(r"Plugins\Client");
        let own = plugin.join("OverlayEditor.cfg");
        let which = std::fs::read(&own).ok().and_then(|b| {
            let t: String = b.iter().map(|c| *c as char).collect();
            t.lines().find_map(|l| l.trim().strip_prefix("Layout=").map(str::to_string))
        });
        let Some(which) = which.filter(|w| !w.is_empty()) else { return self.plan = None };
        // Those that came with it are named without a folder.
        let file = if which.contains(':') { PathBuf::from(which) } else { plugin.join("Overlays").join(which) };
        let when = [&own, &file].map(|p| p.metadata().and_then(|m| m.modified()).ok());
        if self.plan.as_ref().is_none_or(|p| p.0 != when) {
            self.plan = std::fs::read(&file).ok().map(|b| (when, plan(&b)));
        }
    }
}
