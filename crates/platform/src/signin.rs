//! The first moments after signing in, when this program may be there before Explorer.
//!
//! Explorer reads from the registry whether its taskbar hides by itself. For the time it takes to start, the answer is yes: then the taskbar
//! is made outside the screen, and its window is hidden before anything has pulled it in. As soon as it is hidden the registry says again
//! what it said before, so whatever happens to this program, the next sign-in without it begins with the usual taskbar.
use crate::util::*;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::WindowsAndMessaging::*;

const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StuckRects3";
const VALUE: &str = "Settings";

/// Started before Explorer, and it is not there yet.
static AHEAD: AtomicBool = AtomicBool::new(false);

/// What Explorer keeps about its taskbar: a size, a number, then how it behaves. Bit 0 of that is to hide by itself.
fn hides(b: &[u8]) -> Option<bool> {
    (b.len() >= 12 && b[..4] == (b.len() as u32).to_le_bytes()).then(|| b[8] & 1 != 0)
}
fn hiding(b: &[u8], on: bool) -> Option<Vec<u8>> {
    let is = hides(b)?;
    (is != on).then(|| {
        let mut b = b.to_vec();
        b[8] ^= 1;
        b
    })
}
fn read() -> Option<Vec<u8>> {
    reg_bytes(HKEY_CURRENT_USER, KEY, VALUE)
}
fn write(b: &[u8]) -> bool {
    use windows::Win32::System::Registry::{RegSetKeyValueW, REG_BINARY};
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(KEY), &HSTRING::from(VALUE), REG_BINARY.0, Some(b.as_ptr() as _), b.len() as u32) }.is_ok()
}
/// Put the registry back to what the note about the taskbar says.
pub fn as_it_was(state: u32) {
    if let Some(b) = read().and_then(|b| hiding(&b, state & 1 != 0)) {
        write(&b);
    }
}

static BEGUN: AtomicBool = AtomicBool::new(false);
/// Whether this has been seen to already.
pub fn begun() -> bool {
    BEGUN.load(SeqCst)
}
/// Whether Explorer has not made its taskbar yet. Nobody may ask it for anything until then: some requests would start a second one.
pub fn ahead() -> bool {
    AHEAD.load(SeqCst)
}
/// For threads that need Explorer. At once, unless this is the moment of signing in.
pub fn wait() {
    let since = Instant::now();
    while ahead() && since.elapsed() < Duration::from_secs(90) {
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn clock() -> u64 {
    let t = unsafe { GetSystemTimeAsFileTime() };
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
fn born(p: HANDLE) -> Option<u64> {
    let (mut c, mut e, mut k, mut u) = Default::default();
    unsafe { GetProcessTimes(p, &mut c, &mut e, &mut k, &mut u) }.ok()?;
    Some((c.dwHighDateTime as u64) << 32 | c.dwLowDateTime as u64)
}
fn born_of(h: HWND) -> Option<u64> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, crate::wins::pid(h)).ok()?;
        let t = born(p);
        let _ = CloseHandle(p);
        t
    }
}

static STEPS: Mutex<Vec<(&str, Instant)>> = Mutex::new(vec![]);
/// A part of the start is done. What took long is written down when the bar is there.
pub fn step(name: &'static str) {
    if let Ok(mut s) = STEPS.lock() {
        s.push((name, Instant::now()));
    }
}
/// The steps that took this long or longer, and forget them all.
pub fn slow_steps(least: Duration) -> String {
    let s = STEPS.lock().map(|mut s| std::mem::take(&mut *s)).unwrap_or_default();
    let took = s.windows(2).map(|w| (w[1].0, w[1].1 - w[0].1)).filter(|x| x.1 >= least);
    took.map(|(n, t)| format!("{n} {} ms", t.as_millis())).collect::<Vec<_>>().join(", ")
}

/// When things happened, in a file that stays on this computer: the only way to know how a sign-in went is to look afterwards.
pub fn log(what: &str) {
    use std::io::Write;
    let p = data_dir().join("signin.log");
    // A few hundred sign-ins.
    if p.metadata().is_ok_and(|m| m.len() > 200_000) {
        let _ = std::fs::remove_file(&p);
    }
    let start = born(unsafe { GetCurrentProcess() }).unwrap_or(0);
    let ms = clock().saturating_sub(start) / 10_000;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = writeln!(f, "+{ms:>6} ms  {what}");
    }
}

/// Is a part of this window to be seen?
fn in_view(h: HWND) -> bool {
    use windows::Win32::Graphics::Gdi::*;
    unsafe {
        let mut r = RECT::default();
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !IsWindowVisible(h).as_bool() || GetWindowRect(h, &mut r).is_err() || !GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() {
            return false;
        }
        let s = m.rcMonitor;
        // Two lines of it stay on the screen even when it hides.
        r.bottom.min(s.bottom) - r.top.max(s.top) > 4 && r.right.min(s.right) - r.left.max(s.left) > 4
    }
}

/// Is this colour what is left of glass with nothing behind it? `tint` lies over black then.
fn blind(seen: (u8, u8, u8), tint: smooth_core::color::Color) -> bool {
    let near = |s: u8, t: f32| (s as f32 - t * tint.a * 255.0).abs() <= 3.0;
    near(seen.0, tint.r) && near(seen.1, tint.g) && near(seen.2, tint.b)
}
/// Windows made before there is a desktop never get to see what is behind them, whatever is done to them later. Looks at some places on
/// the screen where there is nothing but glass.
pub fn no_view(places: &[(i32, i32)], tint: (smooth_core::color::Color, smooth_core::color::Color)) -> bool {
    use windows::Win32::Graphics::Gdi::*;
    unsafe {
        let dc = GetDC(None);
        let dark = |p: &(i32, i32)| {
            let c = GetPixel(dc, p.0, p.1).0;
            let seen = (c as u8, (c >> 8) as u8, (c >> 16) as u8);
            // Somewhere between the two colours it goes from top to bottom.
            c != u32::MAX && (0..=4).any(|i| blind(seen, tint.0.mix(tint.1, i as f32 / 4.0)))
        };
        let all = !places.is_empty() && places.iter().all(dark);
        ReleaseDC(None, dc);
        all
    }
}
/// Called first of all. When Explorer has no taskbar yet, it will start with one that is out of sight.
pub fn begin() {
    BEGUN.store(true, SeqCst);
    let at = local_now();
    let date = smooth_core::date::Date::of(at).key();
    let first = crate::taskbar::explorer_bars();
    log(&format!(
        "--- {date} {:02}:{:02}:{:02}, {}",
        at.rem_euclid(86_400) / 3600,
        at.rem_euclid(3600) / 60,
        at.rem_euclid(60),
        if first.is_empty() { "before the Windows taskbar" } else { "the Windows taskbar was there already" }
    ));
    if let Some(h) = first.first() {
        if let (Some(e), Some(o)) = (born_of(*h), born(unsafe { GetCurrentProcess() })) {
            log(&format!("Explorer had started {} ms earlier; its taskbar was {}", o.saturating_sub(e) / 10_000, if in_view(*h) { "in view" } else { "hidden" }));
        }
        // Too late to begin out of sight, but not to go there at once.
        crate::taskbar::hide();
        return;
    }
    AHEAD.store(true, SeqCst);
    // First the note, then the change. A note that is there already knows better what it was like.
    if let Some(b) = read() {
        if let Some(on) = hides(&b) {
            if crate::taskbar::remember(on as u32) {
                if let Some(b) = hiding(&b, true) {
                    write(&b);
                }
            }
        }
    }
    thread("signin", move || {
        unsafe { timeBeginPeriod(1) };
        let since = Instant::now();
        let (mut there, mut seen, mut lost) = (None::<Instant>, Duration::ZERO, None::<Instant>);
        let mut covered = Instant::now() - Duration::from_secs(1);
        // Until some seconds after it has come: Explorer shows it more than once while it starts.
        while there.map_or(since.elapsed() < Duration::from_secs(90), |t| t.elapsed() < Duration::from_secs(12)) {
            let bars = crate::taskbar::explorer_bars();
            if let (Some(h), None) = (bars.first(), there) {
                there = Some(Instant::now());
                let e = born_of(*h).zip(born(unsafe { GetCurrentProcess() })).map_or(0, |(e, o)| (e as i64 - o as i64) / 10_000);
                log(&format!("the Windows taskbar was made; Explorer had started {e} ms after this program"));
            }
            let shown = bars.iter().any(|h| in_view(*h));
            match (shown, lost) {
                (true, None) => {
                    lost = Some(Instant::now());
                    log("the Windows taskbar came into view");
                }
                (false, Some(t)) => {
                    seen += t.elapsed();
                    lost = None;
                    log(&format!("and was gone after {} ms", t.elapsed().as_millis()));
                }
                _ => {}
            }
            // Explorer is busy and answers late; asking again and again would only pile up.
            if covered.elapsed() > Duration::from_millis(16) {
                covered = Instant::now();
                crate::taskbar::cover();
            }
            // It has read the registry by the time its window can be seen or hidden.
            if ahead() && there.is_some_and(|t| t.elapsed() > Duration::from_millis(1500)) {
                crate::taskbar::unremark();
                AHEAD.store(false, SeqCst);
            }
            std::thread::sleep(Duration::from_millis(if there.is_some() { 2 } else { 4 }));
        }
        unsafe { timeEndPeriod(1) };
        log(&format!("the Windows taskbar was in view for {} ms in all", (seen + lost.map_or(Duration::ZERO, |t| t.elapsed())).as_millis()));
        // Explorer never came. Then nobody should wait any longer, or find its registry changed.
        if ahead() {
            crate::taskbar::unremark();
            AHEAD.store(false, SeqCst);
        }
    });
}

fn scheduler() -> Result<ITaskFolder> {
    unsafe {
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_ALL)?;
        s.Connect(&VARIANT::default(), &VARIANT::default(), &VARIANT::default(), &VARIANT::default())?;
        s.GetFolder(&BSTR::from("\\"))
    }
}
fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
/// Windows starts tasks at sign-in at once. What is under `Run` waits until Explorer finds the time, often half a minute.
fn definition(user: &str, exe: &str) -> String {
    let (user, exe) = (escape(user), escape(exe));
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <Triggers><LogonTrigger><UserId>{user}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{user}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>Parallel</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>false</AllowHardTerminate>
    <IdleSettings><StopOnIdleEnd>false</StopOnIdleEnd></IdleSettings>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command></Exec></Actions>
</Task>"#
    )
}
/// Start `exe` when the current user signs in.
pub fn task_set(name: &str, exe: &str) -> Result<()> {
    let var = |k: &str| std::env::var(k).unwrap_or_default();
    let user = format!("{}\\{}", var("USERDOMAIN"), var("USERNAME"));
    unsafe {
        let none = VARIANT::default();
        scheduler()?.RegisterTask(&BSTR::from(name), &BSTR::from(definition(&user, exe)), TASK_CREATE_OR_UPDATE.0, &none, &none, TASK_LOGON_INTERACTIVE_TOKEN, &none).map(drop)
    }
}
/// Is there such a task, and may it run?
pub fn task_on(name: &str) -> bool {
    unsafe { scheduler().and_then(|f| f.GetTask(&BSTR::from(name))).and_then(|t| t.Enabled()).is_ok_and(|e| e.as_bool()) }
}
pub fn task_delete(name: &str) {
    if let Ok(f) = scheduler() {
        let _ = unsafe { f.DeleteTask(&BSTR::from(name), 0) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_one_bit_of_what_explorer_keeps_changes() {
        let mut b = vec![0x30, 0, 0, 0, 0xfe, 0xff, 0xff, 0xff, 2, 0, 0, 0, 3];
        b.resize(0x30, 7);
        assert_eq!(hides(&b), Some(false));
        let on = hiding(&b, true).unwrap();
        assert_eq!((hides(&on), on.iter().zip(&b).filter(|(a, b)| a != b).count()), (Some(true), 1));
        assert_eq!(hiding(&on, true), None, "already");
        assert_eq!(hiding(&on, false).unwrap(), b);
        // Something else than expected stays as it is.
        for odd in [&b[..11], &b[..20], &[]] {
            assert_eq!(hiding(odd, true), None);
        }
    }
    #[test]
    fn knows_glass_with_nothing_behind_it() {
        use smooth_core::color::{rgb, Color};
        let t = rgb(0x1c1a17).alpha(0.55);
        assert!(blind((15, 14, 13), t));
        assert!(!blind((49, 39, 44), t) && !blind((28, 26, 23), t));
        // Whatever is white behind it shows.
        assert!(!blind((130, 129, 127), Color { a: 0.55, ..t }));
    }
    #[test]
    fn the_task_survives_odd_names() {
        let t = definition(r"PC\a&b", r"C:\Users\a & <b>\levigo.exe");
        assert!(t.contains(r"<Command>C:\Users\a &amp; &lt;b&gt;\levigo.exe</Command>") && t.contains(r"<UserId>PC\a&amp;b</UserId>"));
    }
    /// Windows takes the definition. Made and removed at once, and it starts nothing: nobody signs in meanwhile.
    #[test]
    fn a_task_can_be_made_and_removed() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let name = format!("levigo-test-{}", std::process::id());
        // Not every computer that runs tests allows it.
        if task_set(&name, r"C:\Windows\System32\where.exe").is_ok() {
            let on = task_on(&name);
            task_delete(&name);
            assert!(on && !task_on(&name));
        }
    }
}
