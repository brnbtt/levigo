//! What typing in Start finds.
use crate::state::*;
use crate::ui::g;
use smooth_core::i18n::tr;
use smooth_core::removal::Remove;
use smooth_core::{calc, quickadd, search};

/// Pages of Windows settings people look for, with words they might type.
const PAGES: &[(&str, &str, char)] = &[
    ("Display", "ms-settings:display", g::SCREEN),
    ("Sound", "ms-settings:sound", g::SPEAKER),
    ("Bluetooth and devices", "ms-settings:bluetooth", g::BLUETOOTH),
    ("Wi-Fi", "ms-settings:network-wifi", g::WIFI[4]),
    ("Network and internet", "ms-settings:network", g::NETWORK),
    ("Wallpaper", "ms-settings:personalization-background", g::PICTURE),
    ("Colours", "ms-settings:personalization-colors", g::BRUSH),
    ("Installed apps", "ms-settings:appsfeatures", g::APPS),
    ("Default apps", "ms-settings:defaultapps", g::APPS),
    ("Startup apps", "ms-settings:startupapps", g::APPS),
    ("Windows Update", "ms-settings:windowsupdate", g::RESTART),
    ("Power and sleep", "ms-settings:powersleep", g::POWER),
    ("Storage", "ms-settings:storagesense", g::DISK),
    ("Mouse", "ms-settings:mousetouchpad", g::SETTINGS),
    ("Keyboard", "ms-settings:easeofaccess-keyboard", g::KEYBOARD),
    ("Language and region", "ms-settings:regionlanguage", g::GLOBE),
    ("Date and time", "ms-settings:dateandtime", g::CLOCK),
    ("Printers and scanners", "ms-settings:printers", g::FILE),
    ("Accounts", "ms-settings:yourinfo", g::PERSON),
    ("Privacy and security", "ms-settings:privacy", g::SHIELD),
    ("Windows Security", "windowsdefender:", g::SHIELD),
    ("Night light", "ms-settings:nightlight", g::NIGHT),
    ("Taskbar", "ms-settings:taskbar", g::APPS),
    ("About this PC", "ms-settings:about", g::INFO),
];

fn hit(title: &str, sub: &str, icon: IconRef, kind: &'static str, act: Act, score: i32) -> Hit {
    Hit { title: title.into(), sub: sub.into(), icon, act, kind, more: vec![], score }
}

pub fn app_hit(st: &State, id: &str, score: i32) -> Hit {
    let key = st.cfg.bar.icons.get(id).cloned().unwrap_or(id.into());
    let game = id.starts_with("steam:");
    let mut h = hit(&st.app_name(id), "", IconRef::App(key), if game { tr("Game") } else { tr("App") }, Act::Launch(id.into()), score);
    h.more = with_app(st, id).concat();
    h
}
/// Where the program of an app is.
pub fn place(st: &State, id: &str) -> Option<(char, &'static str, Act)> {
    let a = st.app(id);
    let act = match a {
        // A pinned program goes by its path.
        None if id.contains(":\\") => Act::Reveal(id.into()),
        Some(a) if a.target.contains(":\\") => Act::Reveal(a.target.clone()),
        Some(a) if !a.place.is_empty() => Act::Url(a.place.clone()),
        _ => return None,
    };
    Some((g::FOLDER, tr("Open file location"), act))
}
/// What else can be done with an app: to run it, to have it at hand, to be rid of it.
pub fn with_app(st: &State, id: &str) -> [Vec<(char, &'static str, Act)>; 3] {
    let mut run = vec![];
    if !id.starts_with("steam:") {
        run.push((g::SHIELD, tr("Run as administrator"), Act::Admin(id.into())));
    }
    run.extend(place(st, id));
    if let Some((family, _)) = id.split_once('!') {
        run.push((g::SETTINGS, tr("App settings"), Act::Url(format!("ms-settings:appsfeatures-app?{family}"))));
    }
    let mut v = vec![];
    let start = crate::views::start::pinned(st).iter().any(|p| p == id);
    v.push(if start { (g::UNPIN, tr("Unpin from Start"), Act::StartPin(id.into(), false)) } else { (g::PIN, tr("Pin to Start"), Act::StartPin(id.into(), true)) });
    let bar = st.pins().iter().any(|p| p == id);
    v.push(if bar { (g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.into())) } else { (g::PIN, tr("Pin to the bar"), Act::Pin(id.into())) });
    let gone = match st.app(id).map_or(&Remove::No, |a| &a.remove) {
        Remove::No => vec![],
        // Steam asks by itself, and the list of Windows has a button of its own.
        Remove::Steam(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Uninstall(id.into()))],
        Remove::List => vec![(g::DELETE, tr("Uninstall…"), Act::Url("ms-settings:appsfeatures".into()))],
        Remove::Package(_) | Remove::Entry(_) => vec![(g::DELETE, tr("Uninstall…"), Act::Open(What::Menu(Menu::Uninstall(id.into()))))],
    };
    [run, v, gone]
}
/// After something was pinned or unpinned, with the results still on the screen.
pub fn pins_changed(st: &mut State) {
    let more: Vec<_> = st.results.iter().map(|h| if let Act::Launch(id) = &h.act { Some(with_app(st, id).concat()) } else { None }).collect();
    for (h, more) in st.results.iter_mut().zip(more) {
        h.more = more.unwrap_or(std::mem::take(&mut h.more));
    }
}
pub fn file_hit(f: &smooth_platform::files::Hit) -> Hit {
    let dir = std::path::Path::new(&f.path).parent().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let mut h = hit(&f.name, &dir, IconRef::File(f.path.clone()), if f.folder { tr("Folder") } else { tr("File") }, Act::Url(f.path.clone()), 60);
    h.more = vec![(g::FOLDER, tr("Show in folder"), Act::Reveal(f.path.clone())), (g::COPY, tr("Copy the path"), Act::Copy(f.path.clone()))];
    h
}

/// Everything that can be answered at once. Files arrive later, from `file_hit`.
pub fn results(st: &State, query: &str) -> Vec<Hit> {
    let q = query.trim();
    if q.is_empty() {
        return vec![];
    }
    let mut v = vec![];
    if let Some(x) = calc::eval(q, smooth_platform::util::decimal_comma()) {
        let s = calc::show(x);
        v.push(hit(&s, q, IconRef::Glyph(g::CALC), tr("Result"), Act::Copy(s.replace(' ', "")), 1000));
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    if let Some(s) = quickadd::timer(q) {
        v.push(hit(&format!("{} {}", tr("Timer"), smooth_core::i18n::exact(s)), "", IconRef::Glyph(g::TIMER), tr("Command"), Act::Timer(s), 990));
    }
    if let Some((name, url)) = search::shortcut(q) {
        v.push(hit(&format!("{}: {}", name, words[1..].join(" ")), "", IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(url), 950));
    }
    for a in &st.apps {
        if let Some(s) = search::score(q, &a.name) {
            // Something already open or pinned is more likely to be meant.
            let known = st.tasks.iter().any(|t| t.id == a.id) as i32 * 25;
            v.push(app_hit(st, &a.id, s + known));
        }
    }
    let commands: [(&'static str, char, Act); 13] = [
        ("Settings", g::SETTINGS, Act::Open(What::Settings(Page::General))),
        ("Lock", g::LOCK, Act::Session(Session::Lock)),
        ("Sleep", g::MOON, Act::Session(Session::Sleep)),
        ("Restart", g::RESTART, Act::Session(Session::Restart)),
        ("Shut down", g::POWER, Act::Session(Session::ShutDown)),
        ("Sign out", g::SIGN_OUT, Act::Session(Session::SignOut)),
        ("Focus", g::FOCUS, Act::Focus),
        ("Quick settings", g::SETTINGS, Act::Open(What::Quick(Quick::Main))),
        ("Screenshot", g::PICTURE, Act::Url("ms-screenclip:".into())),
        ("Clipboard", g::STASH, Act::Open(What::Clips)),
        ("Colour picker", g::PICKER, Act::ColorPicker),
        ("Task Manager", g::SPEED, Act::Url("taskmgr.exe".into())),
        ("Weather", g::SUN, Act::Open(What::Weather)),
    ];
    for (name, glyph, act) in commands {
        if name == "Weather" && st.weather.is_none() {
            continue;
        }
        if let Some(s) = search::score(q, tr(name)).max(search::score(q, name)) {
            v.push(hit(tr(name), smooth_core::NAME, IconRef::Glyph(glyph), tr("Command"), act, s - 30));
        }
    }
    for (name, url, glyph) in PAGES {
        if let Some(s) = search::score(q, tr(name)).max(search::score(q, name)) {
            v.push(hit(tr(name), tr("Windows settings"), IconRef::Glyph(*glyph), tr("Settings"), Act::Url(url.to_string()), s - 45));
        }
    }
    for w in &st.wins {
        if q.chars().count() >= 3 {
            if let Some(s) = search::score(q, &w.title).filter(|s| *s > 100) {
                let id = st.owner.get(&w.hwnd).cloned().unwrap_or_default();
                v.push(hit(&w.title, &st.app_name(&id), IconRef::App(id), tr("Open window"), Act::Window(w.hwnd), s - 70));
            }
        }
    }
    if let Some(u) = search::as_url(q) {
        v.push(hit(q, tr("Open in the browser"), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(u), 940));
    }
    let e = st.cfg.search.engine;
    v.push(hit(q, &tr("Search with {}").replace("{}", e.name()), IconRef::Glyph(g::GLOBE), tr("Web"), Act::Url(e.url(q)), 40));
    sort(&mut v);
    v
}
pub fn sort(v: &mut [Hit]) {
    v.sort_by(|a, b| b.score.cmp(&a.score).then(a.title.len().cmp(&b.title.len())));
}
/// Recompute search results after the app list changed, keeping file hits that arrived earlier.
pub fn refresh(st: &State, query: &str, previous: &[Hit]) -> Vec<Hit> {
    let mut v = results(st, query);
    if !v.is_empty() {
        v.extend(previous.iter().filter(|h| matches!(h.icon, IconRef::File(_))).cloned());
        sort(&mut v);
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.apps = ["Notepad", "Notion", "Steam", "Calculator"].iter().map(|n| smooth_platform::apps::App { id: n.to_lowercase(), name: n.to_string(), ..Default::default() }).collect();
        st
    }
    #[test]
    fn the_obvious_answer_comes_first() {
        let st = state();
        let first = |q: &str| results(&st, q)[0].title.clone();
        assert_eq!(first("notep"), "Notepad");
        assert_eq!(first("2+2*3"), "8");
        assert_eq!(first("timer 10"), "Timer 10m");
        assert_eq!(first("таймер 10"), "Timer 10m");
        assert_eq!(first("таймер 1ч 30м"), "Timer 1h 30m");
        assert_eq!(first("yt lofi beats"), "YouTube: lofi beats");
        assert_eq!(first("rust-lang.org"), "rust-lang.org");
        assert_eq!(first("shut"), "Shut down");
        assert_eq!(first("how tall is the eiffel tower"), "how tall is the eiffel tower");
        assert!(results(&st, "  ").is_empty());
    }
    #[test]
    fn pinning_from_the_results_can_be_taken_back() {
        let mut st = state();
        st.results = results(&st, "notep");
        let can = |st: &State, on: bool| st.results[0].more.iter().any(|m| matches!(&m.2, Act::StartPin(id, x) if id == "notepad" && *x == on));
        assert!(can(&st, true) && !can(&st, false));
        st.cfg.bar.start_pins = Some(vec!["notepad".into()]);
        pins_changed(&mut st);
        assert!(can(&st, false) && !can(&st, true));
        assert!(st.results.iter().filter(|h| !matches!(h.act, Act::Launch(_))).all(|h| h.more.is_empty()));
    }
    #[test]
    fn an_app_can_be_found_and_removed() {
        let mut st = state();
        let what = |st: &State, id: &str| with_app(st, id).concat().iter().map(|m| m.1).collect::<Vec<_>>();
        let (at, off) = ("Open file location", "Uninstall…");
        assert!(![at, off].iter().any(|t| what(&st, "notepad").contains(t)));
        (st.apps[0].target, st.apps[0].remove) = (r"C:\Notes\n.exe".into(), Remove::Entry(Default::default()));
        assert!([at, off].iter().all(|t| what(&st, "notepad").contains(t)));
        // Nothing goes without a question.
        assert!(with_app(&st, "notepad")[2].iter().all(|m| matches!(&m.2, Act::Open(What::Menu(Menu::Uninstall(id))) if id == "notepad")));
        (st.apps[1].id, st.apps[1].place) = ("Notion_x!App".into(), r"C:\Apps\Notion".into());
        assert!([at, "App settings"].iter().all(|t| what(&st, "Notion_x!App").contains(t)));
        assert!(what(&st, r"D:\tool.exe").contains(&at));
    }
    /// Reads the sources, so that no text of the interface is forgotten.
    /// What this build adds to the original. It is only there in English.
    const OWN: &[&str] = &[
        "The look of the readings was changed",
        "Stands out",
        "from {}",
        "Computer readings",
        "As one quiet group",
        "Each by itself",
        "One line",
        "Names above",
        "On a plate",
        "Clear all",
        "The file was changed by another program",
        "The left island has changed",
        "Settings → Left island can undo it",
        "Readings of your overlay were added",
        "{} was removed",
        "{} was moved",
        "{} of {}",
        "All widgets were replaced",
        "Copied. Paste it into your agent, for example Copilot, Claude or Codex. The island changes when the agent saves the file, and you can undo it at the top of this page.",
        "levigo writes a complete request with your words in it. You paste it into the AI agent you use, as an app or in a terminal, and the agent arranges the island. levigo itself sends nothing.",
        "Your agent will also read what is on the island now, the readings of this PC, and:",
        "What should the island show?",
        "CPU temperature in orange, and the time in Tokyo",
        "Copy the request",
        "Read it first",
        "Move down",
        "Move up",
        "Choose a town",
        "Enter a user name",
        "Connect a plan",
        "Accent colour",
        "For the greeting in the home panel",
        "Bar, panels and this window",
        "What shows through the islands. The wallpaper needs less power than what is behind them",
        "What is behind",
        "Nothing, solid",
        "Of songs that do not fit on the island",
        "While music plays, the accent takes the colour of its cover",
        "Also makes the bar lower or higher",
        "Corners",
        "Of all islands and panels",
        "Set each one by itself",
        "The background is solid, so nothing shows through. You can change that under Appearance.",
        "Transparency effects are switched off in Windows, so the islands are solid.",
        "Background strength",
        "Less lets more of what is behind show through",
        "Below the islands and panels",
        "The thin line around them",
        "Everything on this page",
        "The original look is back",
        "Undo brings back what you had",
        "Undo",
        "This is the original look",
        "Back to the original look",
        "Spacing, corners, background, shadow and outline",
        "The bar shows how it was before",
        "Go back writes that into the file and keeps yours beside it",
        "Go back",
        "Undo brings back how it was before",
        "Drag a row to move it",
        "Or press Ctrl with ↑ or ↓. Click one to change what it shows",
        "Let your AI agent do it",
        "Back to the first widgets",
        "Replaces the whole list; you can undo it",
        "The bar leaves while a window reaches it. The left island still comes out for notifications, codes and the volume.",
        "The left island still comes out for notifications, codes and the volume.",
        "Which stay on the bar and which wait behind the arrow",
        "A narrow button at the end of the bar",
        "They grow under the pointer",
        "What you copied, and what you put aside",
        "For what you copied it needs “Remember what I copy”, under Privacy",
        "Of a focus session",
        "The Start menu of levigo has a search and a few settings of its own. They appear here when you choose it.",
        "Nothing on this page works before you allow it",
        "Show on the left island",
        "Each new one, for a moment",
        "How long it stays",
        "They wait on the left island for a moment, to be dragged where you need them",
        "You see each one twice?",
        "Windows shows banners of its own; you can switch them off there",
        "Win+1–9, Win+A, Win+N, Win+B, and the Start menu you chose",
        "The left island shows the volume instead of the Windows bubble",
        "Switched off above, so Windows answers it",
        "Change",
        "Login codes are forgotten when levigo closes, unless you pin one. Notifications are only read while the home panel, app icons, the left island or login codes need them.",
        "Check again",
        "Check for updates",
        "Check by itself",
        "Quit levigo",
        "From the wallpaper",
        "Sensor",
        "Temperature, power, FPS",
        "Everything your overlay measures",
        "One widget for each reading of RTSS or MSI Afterburner",
        "When something opens",
        "When something happens",
        "Songs, copies, screenshots and notifications on the left island",
        "Subtle",
        "Lively",
        "Minimise",
        "To the bottom of the screen",
        "To the top of the screen",
        "To the sides of the screen",
        "Inside the islands",
        "Start menu",
        "A widget was left out",
        "There is a mistake in the file of the left island",
        "active",
        "Text",
        "Move this window",
        "Shows",
        "Tells",
        "Name",
        "Colour",
        "There is nothing to set here",
        "Add",
        "Load and its last minute",
        "Load and temperature",
        "How much is in use",
        "Free space or activity",
        "What comes and goes",
        "The sky over your town",
        "Songs, timers and news",
        "Here or in another zone",
        "Whatever you write",
        "Line of a file",
        "For scripts of your own",
        "Shortcut",
        "An app, file or address",
        "What is left of your plans",
        "Your last seven days",
        "Today, by app",
        "A click changes it",
        "Line",
        "Between two widgets",
        "Space",
        "Sets things apart",
        "Icon",
        "Value",
        "Details",
        "Chart",
        "Opens",
        "An address, a file or a program",
        "Hours from UTC",
        "Empty for the time here; +9, -3:30",
        "Panels",
        "Light and shadow",
        "Shadow",
        "Outline",
        "Between the islands",
        "Reset",
        "There is a mistake in the file",
        "On the bar, from left to right",
        "There is nothing here yet. Notifications, timers and the volume appear there all the same, for as long as they last.",
        "Add a widget",
        "The file",
        "Changes there show at once",
        "Widget {} was left out",
        "Left and right island",
        "Next to the apps",
        "At the sides",
        "Maximised windows",
        "The space between the islands is empty either way: clicks go to what is behind",
        "Stop above the islands",
        "Fill the screen",
        "Screens",
        "On app icons",
        "How many wait there, also badges and progress of the apps themselves",
        "Number",
        "Dot",
        "Wants your attention",
        "Changes the plan to Balanced",
        "Graphics card",
        "Left island",
        "Right island",
        "Roundness",
        "For the button and the Windows key",
        "Made from Smooth by fursonek and its contributors. Free software under the GPL 3.0 licence, not connected with Microsoft.",
        "Show hidden icons",
        "{} is watching",
        "Battery",
        "Reading…",
        "Load over 60 seconds, each logical processor",
        "Load",
        "Up time",
        "Processes",
        "Threads",
        "Handles",
        "Base speed",
        "Sockets",
        "Cores",
        "Logical processors",
        "Virtualization",
        "L1 cache",
        "L2 cache",
        "L3 cache",
        "In use over 60 seconds",
        "In use, cached, free",
        "In use",
        "Available",
        "Cached",
        "Committed",
        "Slots used",
        "Reserved for hardware",
        "Paged pool",
        "Non-paged pool",
        "Active time over 60 seconds",
        "Read and written over 60 seconds",
        "Active time",
        "Response time",
        "Reads",
        "Writes",
        "Capacity",
        "Free",
        "Volumes",
        "Type",
        "Throughput over 60 seconds",
        "Receives",
        "Sends",
        "Connection",
        "Link speed",
        "IPv4 address",
        "IPv6 address",
        "Dedicated memory",
        "Shared memory",
        "Windows does not measure this one",
        "Temperature",
        "Driver version",
        "Airplane mode",
        "Live captions",
        "Mobile hotspot",
        "Nearby sharing",
        "Project",
        "Page {}",
        "Previous page",
        "Next page",
        "Sound output and volume mixer",
        "What the clock opens",
    ];
    #[test]
    fn everything_has_a_translation() {
        fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
            for f in std::fs::read_dir(dir).unwrap().flatten() {
                if f.path().is_dir() {
                    walk(&f.path(), out);
                } else if f.path().extension().is_some_and(|e| e == "rs") {
                    let s = std::fs::read_to_string(f.path()).unwrap();
                    out.extend(s.split("tr(\"").skip(1).filter_map(|t| Some(t[..t.find("\")")?].to_string())));
                }
            }
        }
        let mut all: Vec<String> = PAGES.iter().map(|p| p.0.to_string()).collect();
        walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        all.retain(|t| !t.contains("\").skip"));
        assert!(all.len() > 300);
        let missing: Vec<_> = all.iter().filter(|t| !OWN.contains(&t.as_str()) && !smooth_core::i18n::known(t)).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
    #[test]
    fn the_web_is_always_an_option() {
        assert!(results(&state(), "zzzz").iter().any(|h| matches!(&h.act, Act::Url(u) if u.contains("zzzz"))));
    }
    #[test]
    fn refresh_drops_uninstalled_apps_and_keeps_files() {
        let mut st = state();
        let mut prev = results(&st, "notep");
        prev.push(file_hit(&smooth_platform::files::Hit { name: "notes.txt".into(), path: r"C:\notes.txt".into(), folder: false }));
        st.apps.retain(|a| a.id != "notepad");
        let after = refresh(&st, "notep", &prev);
        assert!(!after.iter().any(|h| matches!(&h.act, Act::Launch(id) if id == "notepad")));
        assert!(after.iter().any(|h| matches!(&h.icon, IconRef::File(p) if p == r"C:\notes.txt")));
    }
}
