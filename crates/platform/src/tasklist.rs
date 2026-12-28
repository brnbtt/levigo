//! What programs tell the taskbar about their buttons: small pictures on the icon and progress.
//!
//! `ITaskbarList` looks for `Shell_TrayWnd`, reads the property `TaskbandHWND` there and sends its messages to that window. Ours names
//! this one, which looks at them and passes every one on, so Explorer knows the same when it takes over again. What they refer to
//! (icons, windows, atoms) means the same in every program, so nothing has to be translated on the way.
use crate::image::{self, Pixels};
use crate::util::{hwnd, id};
use crate::Post;
use std::cell::RefCell;
use std::sync::atomic::{AtomicIsize, Ordering::Relaxed};
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Signal {
    /// A small picture for the icon of the app with this window, or none any more.
    Overlay(isize, Option<Arc<Pixels>>),
    /// How far, in parts of 65536.
    Progress(isize, u32),
    State(isize, State),
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    #[default]
    None,
    /// Busy, without knowing for how long.
    Busy,
    Normal,
    Error,
    Paused,
}

/// What a window has said about its progress, understood the way Explorer does (`CTaskItem` in Taskbar.dll):
/// a value of 0 shows nothing at all, and saying that all is normal does not show anything by itself either.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    value: u32,
    /// Never `Busy`: that is a value of its own.
    state: State,
}
const BUSY: u32 = 0xFFFF;
impl Progress {
    pub fn value(&mut self, v: u32) {
        self.value = v;
    }
    pub fn state(&mut self, s: State) {
        match s {
            State::None => *self = Progress::default(),
            // It takes the place of the value and leaves the rest.
            State::Busy => self.value = BUSY,
            State::Normal => self.state = State::None,
            _ => {
                if matches!(self.value, 0 | BUSY) {
                    self.value = 1;
                }
                self.state = s;
            }
        }
    }
    /// What there is to see: a percent at a time, but something for everything that has begun.
    pub fn shown(self) -> Option<(f32, State)> {
        let part = (self.value as f32 / 655.36).round().max(1.0) / 100.0;
        match (self.value, self.state) {
            (0, _) => None,
            (BUSY, _) => Some((1.0, State::Busy)),
            (_, State::None) => Some((part, State::Normal)),
            (_, s) => Some((part, s)),
        }
    }
    /// The one that stands for an app with several windows: a mistake before a pause, and then whoever is least far.
    pub fn of(all: impl Iterator<Item = Progress>) -> Option<(f32, State)> {
        let rank = |p: &Progress| (matches!(p.state, State::Error) as u8 * 2 + matches!(p.state, State::Paused) as u8, std::cmp::Reverse(p.value));
        all.filter(|p| p.value != 0).max_by_key(rank).and_then(Progress::shown)
    }
}

// Not documented by Microsoft; seen on Windows 11 build 26300. The window is in `wparam`.
const PROGRESS: u32 = 0x440;
const STATE: u32 = 0x441;
const OVERLAY: u32 = 0x44F;

static REAL: AtomicIsize = AtomicIsize::new(0);
thread_local!(static POST: RefCell<Option<Post<Signal>>> = const { RefCell::new(None) });

/// `None` for the many other messages.
fn read(m: u32, w: usize, l: isize, picture: impl Fn(isize) -> Option<Pixels>) -> Option<Signal> {
    let h = w as isize;
    Some(match m {
        // Explorer takes no more than this for a value.
        PROGRESS if (0..=0xFFFE).contains(&l) => Signal::Progress(h, l as u32),
        STATE => Signal::State(
            h,
            match l {
                1 => State::Busy,
                2 => State::Normal,
                4 => State::Error,
                8 => State::Paused,
                _ => State::None,
            },
        ),
        OVERLAY => Signal::Overlay(h, if l == 0 { None } else { picture(l).map(Arc::new) }),
        _ => return None,
    })
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m < WM_USER {
        return unsafe { DefWindowProcW(h, m, w, l) };
    }
    // Before it goes on: Explorer owns the picture from then on.
    let news = read(m, w.0, l.0, |i| image::from_hicon(HICON(i as _)));
    let mut out = 0usize;
    let real = REAL.load(Relaxed);
    if real != 0 {
        unsafe { SendMessageTimeoutW(hwnd(real), m, w, l, SMTO_ABORTIFHUNG | SMTO_NOTIMEOUTIFNOTHUNG, 1500, Some(&mut out)) };
    }
    if let Some(n) = news {
        let post = POST.with_borrow(|p| p.clone());
        if let Some(post) = post {
            post(n);
        }
    }
    LRESULT(out as isize)
}

/// Make the window, inside the one that stands in for the taskbar and on its thread. `None`: then programs talk to Explorer directly.
pub(crate) unsafe fn start(parent: HWND, post: Post<Signal>) -> Option<HWND> {
    const CLASS: PCWSTR = w!("SmoothTaskList");
    unsafe {
        let hi = GetModuleHandleW(None).ok()?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: hi.into(), lpszClassName: CLASS, ..Default::default() });
        let h = CreateWindowExW(Default::default(), CLASS, None, WS_CHILD, 0, 0, 0, 0, Some(parent), None, Some(hi.into()), None).ok()?;
        // Browsers and store apps run with fewer rights than this.
        for m in (WM_USER..WM_USER + 0x100).chain([RegisterWindowMessageW(w!("SHELLHOOK"))]) {
            let _ = ChangeWindowMessageFilterEx(h, m, MSGFLT_ALLOW, None);
        }
        POST.set(Some(post));
        Some(h)
    }
}
/// Which window of Explorer the messages go on to.
pub(crate) fn pass_on_to(real: HWND) {
    REAL.store(id(real), Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn progress_is_what_explorer_shows() {
        let after = |all: &[Signal]| {
            let mut p = Progress::default();
            for s in all {
                match s {
                    Signal::Progress(_, v) => p.value(*v),
                    Signal::State(_, s) => p.state(*s),
                    _ => {}
                }
            }
            p.shown()
        };
        use Signal::{Progress as V, State as S};
        // Spotify: a download that has begun and is at 0 %. Chromium says nothing but the value until it is done.
        assert_eq!(after(&[V(1, 0)]), None);
        assert_eq!(after(&[S(1, State::Normal), V(1, 0)]), None);
        assert_eq!(after(&[S(1, State::Normal)]), None);
        // One that is slow is there from the first percent on, however long it stays at that.
        assert_eq!(after(&[V(1, 0), V(1, 656)]), Some((0.01, State::Normal)));
        assert_eq!(after(&[V(1, 100)]), Some((0.01, State::Normal)));
        assert_eq!(after(&[V(1, 32768), S(1, State::None)]), None);
        assert_eq!(after(&[V(1, 32768), V(1, 0)]), None);
        // Whoever says how far no longer has to say that it is busy.
        assert_eq!(after(&[S(1, State::Busy)]), Some((1.0, State::Busy)));
        assert_eq!(after(&[S(1, State::Busy), V(1, 32768)]), Some((0.5, State::Normal)));
        assert_eq!(after(&[S(1, State::Error)]), Some((0.01, State::Error)));
        assert_eq!(after(&[V(1, 32768), S(1, State::Paused), S(1, State::Normal)]), Some((0.5, State::Normal)));
    }
    #[test]
    fn several_windows_have_one_progress() {
        let p = |value, state| Progress { value, state };
        let of = |v: &[Progress]| Progress::of(v.iter().copied());
        assert_eq!(of(&[p(0, State::None), p(50000, State::None), p(32768, State::None)]), Some((0.5, State::Normal)));
        assert_eq!(of(&[p(9, State::None), p(32768, State::Error), p(9, State::Paused)]), Some((0.5, State::Error)));
        assert_eq!(of(&[p(0, State::None)]), None);
    }
    #[test]
    fn knows_what_is_said_about_a_button() {
        let one = || Some(Pixels { w: 1, h: 1, bgra: vec![255; 4] });
        assert_eq!(read(PROGRESS, 7, 0x4000, |_| None), Some(Signal::Progress(7, 0x4000)));
        assert_eq!(read(PROGRESS, 7, 0x1_0000, |_| None), None);
        assert_eq!(read(STATE, 7, 4, |_| None), Some(Signal::State(7, State::Error)));
        assert_eq!(read(STATE, 7, 0, |_| None), Some(Signal::State(7, State::None)));
        assert_eq!(read(OVERLAY, 7, 0, |_| one()), Some(Signal::Overlay(7, None)));
        assert!(matches!(read(OVERLAY, 7, 9, |_| one()), Some(Signal::Overlay(7, Some(_)))));
        assert_eq!(read(0x455, 7, 9, |_| one()), None);
    }
}
