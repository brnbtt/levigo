//! Says when the screen is about to show its next picture, for what is painted anew for each of them. What the compositor moves by itself needs
//! none of this: it goes at the pace of the screen it is on anyway.
use crate::Post;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, OnceLock};
use std::thread::Thread;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

type Clock = unsafe extern "system" fn(u32, *const HANDLE, u32) -> u32;
/// Of several screens the fastest sets the pace. Only Windows 11 has it.
fn clock() -> Option<Clock> {
    static CLOCK: OnceLock<Option<Clock>> = OnceLock::new();
    *CLOCK.get_or_init(|| unsafe {
        let m = LoadLibraryExW(w!("dcomp.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
        GetProcAddress(m, s!("DCompositionWaitForCompositorClock")).map(|f| std::mem::transmute::<unsafe extern "system" fn() -> isize, Clock>(f))
    })
}
/// Wait until the next picture of the screen begins.
pub fn wait() {
    let since = Instant::now();
    match clock() {
        Some(f) => drop(unsafe { f(0, std::ptr::null(), 100) }),
        None => drop(unsafe { DwmFlush() }),
    }
    // Without a screen it may come back at once, and nothing should go round for that.
    if since.elapsed() < Duration::from_micros(300) {
        std::thread::sleep(Duration::from_millis(4));
    }
}

/// Calls for every picture of the screen while it is on, and sleeps otherwise.
pub struct Frames {
    on: Arc<AtomicBool>,
    /// The last call was not answered yet.
    asked: Arc<AtomicBool>,
    thread: Option<Thread>,
    post: Post<()>,
}
impl Frames {
    pub fn new(post: Post<()>) -> Frames {
        Frames { on: Default::default(), asked: Default::default(), thread: None, post }
    }
    pub fn running(&self) -> bool {
        self.on.load(SeqCst)
    }
    pub fn answered(&self) {
        self.asked.store(false, SeqCst);
    }
    pub fn run(&mut self, on: bool) {
        if self.on.swap(on, SeqCst) == on || !on {
            return;
        }
        self.answered();
        if let Some(t) = &self.thread {
            return t.unpark();
        }
        let (on, asked, post) = (self.on.clone(), self.asked.clone(), self.post.clone());
        let t = std::thread::Builder::new().name("frames".into()).stack_size(128 * 1024).spawn(move || loop {
            if !on.load(SeqCst) {
                std::thread::park();
                continue;
            }
            wait();
            // Whoever is slower than the screen leaves some out, instead of falling behind.
            if on.load(SeqCst) && !asked.swap(true, SeqCst) {
                post(());
            }
        });
        self.thread = t.ok().map(|t| t.thread().clone());
    }
}
