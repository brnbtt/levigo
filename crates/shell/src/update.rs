//! Updating. The new version is fetched, checked and tried before anything is replaced. The old file
//! stays next to it, and that old program watches over the first seconds of the new one: if it does not
//! start, everything goes back to how it was.
use crate::install::named;
use crate::jobs::{Link, Msg};
use crate::{guard, win};
use smooth_core::i18n::tr;
use smooth_core::release::{self, Memory, Release, LARGEST, REPO};
use smooth_core::store;
use smooth_platform::util::{quietly, sha256, thread};
use smooth_platform::web;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::{CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, DETACHED_PROCESS};

/// What came of looking for a new version.
pub enum Answer {
    Newest(Release),
    /// There is no release, or none this program could use.
    Nothing,
    Silence,
}

/// What is remembered between two runs.
pub fn memory_file() -> PathBuf {
    crate::app::file("update.json")
}
fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
/// The files next to the program that updating needs: the one to come and the one before.
fn new(exe: &Path) -> PathBuf {
    exe.with_extension("new.exe")
}
fn old(exe: &Path) -> PathBuf {
    exe.with_extension("old.exe")
}
/// Once nobody needs them any more.
pub fn clean() {
    clean_beside(&exe());
}
pub fn clean_beside(exe: &Path) {
    for f in [new(exe), old(exe)] {
        let _ = std::fs::remove_file(f);
    }
}

pub fn look(link: &Link) {
    let link = link.clone();
    thread("update", move || {
        // Without any release yet there is no such page.
        let text = match web::get(&format!("https://api.github.com/repos/{REPO}/releases/latest")) {
            Err(e) if web::missing(&e) => Ok(None),
            r => r.map(Some),
        };
        link.send(Msg::Release(match text {
            Ok(t) => t.and_then(|t| release::read(&t)).map_or(Answer::Nothing, Answer::Newest),
            Err(_) => Answer::Silence,
        }));
    });
}

/// Fetch it and put it in place. When that has worked, this program only has to end.
pub fn fetch(link: &Link, r: Release, trial: bool) {
    let link = link.clone();
    thread("update", move || {
        let done = bytes(&link, &r).and_then(|b| replace(&exe(), &b, &r, trial));
        link.send(Msg::Updated(done));
    });
}
fn bytes(link: &Link, r: &Release) -> Result<Vec<u8>, String> {
    let mut told = 0;
    let part = |n: usize| {
        let p = (n as u64 * 100 / r.size.max(1)).min(100);
        if p >= told + 2 {
            told = p;
            link.send(Msg::Fetched(p as f32 / 100.0));
        }
    };
    let b = web::fetch(&r.url, LARGEST as usize, part).map_err(|e| e.message())?;
    if b.len() as u64 != r.size || sha256(&b) != r.sum || !release::program(&b) {
        return Err(tr("What arrived is not what was published").into());
    }
    Ok(b)
}

/// Put one file in the place of another in a single step: there is a whole program under that name at every moment, even if the power goes. Windows allows
/// it for a program that is running as long as its file has a second name, `keep`.
fn swap(new: &Path, exe: &Path, keep: &Path) -> std::io::Result<()> {
    if std::fs::hard_link(exe, keep).is_ok() && std::fs::rename(new, exe).is_ok() {
        return Ok(());
    }
    // A drive that knows no second names: a running program can still be renamed.
    let _ = std::fs::remove_file(keep);
    std::fs::rename(exe, keep)?;
    std::fs::rename(new, exe).inspect_err(|_| drop(std::fs::rename(keep, exe)))
}

fn replace(exe: &Path, bytes: &[u8], r: &Release, trial: bool) -> Result<(), String> {
    let (new, old) = (new(exe), old(exe));
    if !release::program(bytes) {
        return Err(tr("The new version does not start on this computer").into());
    }
    let write = || {
        use std::io::Write;
        let mut f = std::fs::File::create(&new)?;
        f.write_all(bytes)?;
        f.sync_all()
    };
    // A folder that belongs to administrators, for example.
    write().map_err(|e| {
        let _ = std::fs::remove_file(&new);
        format!("{} {e}", named(tr("Smooth cannot change its own file:")))
    })?;
    if says(&new).as_deref() != Some(&format!("{} {}", smooth_core::NAME, r.version)) {
        let _ = std::fs::remove_file(&new);
        return Err(tr("The new version does not start on this computer").into());
    }
    make_room(&old, Duration::from_secs(30));
    swap(&new, exe, &old).map_err(|e| {
        let _ = std::fs::remove_file(&new);
        format!("{} {e}", named(tr("Smooth cannot change its own file:")))
    })?;
    let mut c = Command::new(&old);
    c.args(["--handover", &std::process::id().to_string(), &r.version.to_string()]).args(trial.then_some("--try"));
    c.creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn().map(drop).map_err(|e| {
        let _ = swap(&old, exe, &new);
        let _ = std::fs::remove_file(&new);
        e.to_string()
    })
}
/// Right after an update the program before it still watches over this one, and Windows keeps the file of whatever is running.
fn make_room(old: &Path, time: Duration) {
    let since = Instant::now();
    while std::fs::remove_file(old).is_err() && old.exists() && since.elapsed() < time {
        std::thread::sleep(Duration::from_millis(200));
    }
}
/// What a program answers to `--version`, if it does so within a moment.
fn says(exe: &Path) -> Option<String> {
    let mut p = quietly(|| Command::new(exe).arg("--version").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn()).ok()?;
    // Whoever looks for viruses wants to see a new program first, and may take a while.
    let end = wait(&mut p, Duration::from_secs(20));
    if end.is_none() {
        let _ = p.kill();
    }
    let out = p.wait_with_output().ok()?;
    end.filter(|ok| *ok).map(|_| String::from_utf8_lossy(&out.stdout).trim().to_string())
}
/// `Some(true)`: it has ended well. `None`: it is still running after that time.
fn wait(p: &mut Child, time: Duration) -> Option<bool> {
    let since = Instant::now();
    loop {
        if let Ok(Some(s)) = p.try_wait() {
            return Some(s.success());
        }
        if since.elapsed() > time {
            return None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The old program, started under its new name: wait for the running copy to end, start the new one,
/// and take its place again if it ends badly or never gets anywhere.
pub fn hand_over(pid: u32, version: &str, args: &[String]) {
    if !guard::ended(pid, Duration::from_secs(20)) {
        smooth_platform::wins::end(pid);
    }
    let me = exe();
    // levigo.old.exe → levigo.exe
    let exe = me.with_extension("").with_extension("exe");
    if exe == me {
        return;
    }
    let start = || quietly(|| Command::new(&exe).args(args).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn());
    let ok = start().is_ok_and(|mut p| match wait(&mut p, Duration::from_secs(20)) {
        // Somebody may have closed it already.
        Some(ok) => ok,
        None if win::there() => true,
        None => {
            let _ = p.kill();
            false
        }
    });
    if ok {
        return;
    }
    // Its guard may still be busy with the taskbar, so the file can be renamed but not deleted.
    let _ = std::fs::remove_file(new(&exe));
    if swap(&me, &exe, &new(&exe)).is_ok() {
        let mut m: Memory = store::load(&memory_file());
        m.failed = version.into();
        let _ = store::save(&memory_file(), &m);
    }
    let _ = start();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_of_the_files() {
        let exe = Path::new(r"C:\Some.folder\levigo.exe");
        assert_eq!(new(exe), Path::new(r"C:\Some.folder\levigo.new.exe"));
        assert_eq!(old(exe).with_extension("").with_extension("exe"), exe);
    }
    /// Two updates in a row: the second one waits for the watch of the first to end.
    #[test]
    fn waits_for_a_file_in_use() {
        use std::os::windows::fs::OpenOptionsExt;
        let old = std::env::temp_dir().join(format!("smooth-room-{}.exe", std::process::id()));
        std::fs::write(&old, "the one before").unwrap();
        let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&old).unwrap();
        make_room(&old, Duration::from_millis(100));
        assert!(old.exists());
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(held);
        });
        make_room(&old, Duration::from_secs(20));
        assert!(!old.exists());
        t.join().unwrap();
    }
    /// A folder that goes when the test ends, however it ends.
    struct Room(PathBuf);
    impl Room {
        fn new(name: &str) -> Room {
            let d = std::env::temp_dir().join(format!("smooth-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            Room(d)
        }
        fn names(&self) -> Vec<String> {
            let mut v: Vec<_> = std::fs::read_dir(&self.0).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
            v.sort();
            v
        }
    }
    impl Drop for Room {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn release() -> Release {
        Release { version: release::Version(9999, 1, 1), notes: vec![], url: String::new(), size: 0, sum: String::new(), page: String::new() }
    }
    /// Something that is not the program must leave the running one alone, and say nothing on the screen.
    #[test]
    fn a_wrong_file_changes_nothing() {
        let d = Room::new("update");
        let exe = d.0.join("levigo.exe");
        std::fs::write(&exe, "the old one").unwrap();
        // Words, half a program, and a whole one that is something else: this one, which knows no such option.
        let other = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        for b in [&b"not a program"[..], &other[..other.len() / 2], &other] {
            assert!(replace(&exe, b, &release(), false).is_err());
            assert_eq!(std::fs::read_to_string(&exe).unwrap(), "the old one");
            assert_eq!(d.names(), ["levigo.exe"]);
        }
    }
    /// Without the check before it Windows would have to refuse this file, and it must do so silently.
    #[test]
    fn a_broken_program_is_refused_without_a_window() {
        let d = Room::new("broken");
        let exe = d.0.join("x.exe");
        std::fs::write(&exe, "not a program").unwrap();
        let since = Instant::now();
        assert_eq!(says(&exe), None);
        assert!(since.elapsed() < Duration::from_secs(10));
    }
    #[test]
    fn a_running_program_is_replaced_in_one_step() {
        let d = Room::new("swap");
        let (exe, new, old) = (d.0.join("levigo.exe"), d.0.join("levigo.new.exe"), d.0.join("levigo.old.exe"));
        // Any program that waits.
        std::fs::copy(r"C:\Windows\System32\PING.EXE", &exe).unwrap();
        let mut p = Command::new(&exe).args(["-n", "30", "127.0.0.1"]).stdout(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).spawn().unwrap();
        std::fs::write(&new, "the new one").unwrap();
        let done = swap(&new, &exe, &old);
        let running = p.try_wait().unwrap().is_none();
        let _ = p.kill();
        let _ = p.wait();
        assert!(done.is_ok() && running);
        assert_eq!((std::fs::read_to_string(&exe).unwrap().as_str(), d.names()), ("the new one", vec!["levigo.exe".to_string(), "levigo.old.exe".into()]));
        // And back.
        swap(&old, &exe, &new).unwrap();
        assert!(release::program(&std::fs::read(&exe).unwrap()));
    }
    /// The whole way with two real builds, by hand: `FROM` runs in a folder of its own and is replaced with `TO`, which calls itself `VERSION`.
    #[test]
    #[ignore]
    fn update_by_hand() {
        let var = |k: &str| std::env::var(k).unwrap();
        let v = release::Version::parse(&var("VERSION")).unwrap();
        println!("{:?}", replace(Path::new(&var("FROM")), &std::fs::read(var("TO")).unwrap(), &Release { version: v, ..release() }, true));
    }
    /// Fetches a real file from GitHub and checks it, without running it: `URL`, `SIZE` and `SUM` say which.
    #[test]
    #[ignore]
    fn fetch_by_hand() {
        let var = |k: &str| std::env::var(k).unwrap();
        let (link, _rx) = Link::new(0);
        let r = |sum: String| Release { url: var("URL"), size: var("SIZE").parse().unwrap(), sum, ..release() };
        assert!(bytes(&link, &r(var("SUM"))).is_ok_and(|b| release::program(&b)));
        assert!(bytes(&link, &r("0".repeat(64))).is_err(), "another sum");
    }
}
