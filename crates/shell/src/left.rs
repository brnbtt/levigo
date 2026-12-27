//! The file of the island on the left: read, watched and written.
use crate::app::{file, App, Tick};
use crate::state::*;
use crate::views::topic;
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::layout::move_item;
use smooth_core::sensors;
use smooth_core::store::write_atomic;
use smooth_core::widgets::{hours, Kind, Layout, Piece, Widget};
use std::path::PathBuf;

pub fn path() -> PathBuf {
    file("left-island.json")
}
/// As it was before somebody else wrote to it.
pub fn before() -> PathBuf {
    file("left-island.previous.json")
}

impl App {
    /// Somebody may have written to it. With a mistake in it the island stays as it is.
    pub fn read_left(&mut self) {
        let text = match std::fs::read_to_string(path()) {
            Ok(t) => t.trim_start_matches('\u{feff}').to_string(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return self.write_left(),
            // An editor is just writing it.
            Err(_) => return self.later(Tick::Left, 500),
        };
        if text == self.left_text {
            return;
        }
        match Layout::parse(&text) {
            Ok(l) => {
                if let Some(odd) = l.odd.first() {
                    self.say(tr("A widget was left out"), &format!("{}: {}", odd.0 + 1, odd.2));
                }
                if !self.left_text.is_empty() && l != self.st.left {
                    // Who writes in several steps still gets back to what was there at first.
                    if self.outside.is_none_or(|t| t.elapsed().as_secs() > 600) || self.st.left_before.is_none() {
                        let _ = write_atomic(&before(), self.st.left.text().as_bytes());
                        self.st.left_before = Some((self.st.left.clone(), tr("The file was changed by another program").into()));
                    }
                    self.outside = Some(std::time::Instant::now());
                    self.say(tr("The left island has changed"), tr("Settings → Left island can undo it"));
                }
                (self.st.left, self.st.left_error) = (l, None);
            }
            Err(e) => {
                self.say(tr("There is a mistake in the file of the left island"), &e);
                self.st.left_error = Some(e);
            }
        }
        self.left_text = text;
        self.left_changed();
    }
    fn write_left(&mut self) {
        let text = self.st.left.text();
        if write_atomic(&path(), text.as_bytes()).is_err() {
            self.say(tr("Left island"), tr("That did not work"));
        }
        self.left_text = text;
    }
    fn left_changed(&mut self) {
        let n = self.st.left.widgets.len();
        self.st.picked = self.st.picked.filter(|p| *p < n);
        for t in [Tick::Stats, Tick::Texts, Tick::Limits] {
            self.later(t, 0);
        }
        self.dirty = topic::ALL;
    }
    pub fn edit_left(&mut self, e: Edit) {
        if self.st.left_error.take().is_some() {
            // What was written there by hand is not lost.
            let _ = std::fs::copy(path(), path().with_extension("broken.json"));
        }
        let was = self.st.left.clone();
        let name = |i: usize| was.widgets.get(i).map_or(String::new(), |w| if w.label.is_empty() { crate::views::settings::widget_name(w).to_string() } else { w.label.clone() });
        let mut did = None;
        let v = &mut self.st.left.widgets;
        let n = v.len();
        match e {
            Edit::Repair => {}
            Edit::Undo => {
                let Some((l, _)) = self.st.left_before.take() else { return };
                self.st.left = l;
                self.outside = None;
                self.pick_widget(None);
                self.write_left();
                return self.left_changed();
            }
            Edit::Add(k) if k.once() && v.iter().any(|w| w.kind == k) => return,
            Edit::Add(k) => {
                v.push(Widget::new(k));
                self.pick_widget(Some(n));
            }
            Edit::Overlay => {
                let mut last = String::new();
                let have: Vec<String> = v.iter().filter(|w| w.kind == Kind::Sensor).map(|w| w.sensor().to_string()).collect();
                for r in self.st.sensors.iter().filter(|r| !sensors::single(&r.name) && !r.name.contains("otal") && !have.contains(&r.name)) {
                    let mut w = Widget::new(Kind::Sensor);
                    w.sensor.clone_from(&r.name);
                    // One name for all there is about the same thing.
                    let of = sensors::short(&r.name).to_string();
                    if of == last {
                        w.show = Some(vec![Piece::Value]);
                    }
                    last = of;
                    v.push(w);
                }
                did = Some(tr("Readings of your overlay were added").into());
                self.pick_widget(None);
            }
            Edit::Group(style) => {
                did = Some(tr("The look of the readings was changed").into());
                match style {
                    Some(s) => self.st.left.group(s),
                    None => self.st.left.ungroup(),
                }
                self.pick_widget(None);
            }
            Edit::Remove(i) if i < n => {
                did = Some(tr("{} was removed").replace("{}", &name(i)));
                v.remove(i);
                self.pick_widget(None);
            }
            Edit::Move(i, by) if i < n => {
                let to = (i as isize + by).clamp(0, n as isize - 1) as usize;
                if to == i {
                    return;
                }
                move_item(v, i, to);
                did = Some(tr("{} was moved").replace("{}", &name(i)));
                self.st.picked = self.st.picked.map(|_| to);
                self.follow = Some((to, self.on_button().then_some(by)));
                let place = tr("{} of {}").replacen("{}", &(to + 1).to_string(), 1).replacen("{}", &n.to_string(), 1);
                crate::uia::announce(self, &format!("{}: {place}", name(i)));
            }
            Edit::Change(i, f) if i < n => f(&mut v[i]),
            Edit::Reset => {
                did = Some(tr("All widgets were replaced").into());
                self.st.left = Layout::before(&self.st.cfg.bar);
                self.pick_widget(None);
            }
            _ => return,
        }
        if did.is_some() {
            self.outside = None;
        } else if self.outside.is_none() {
            // To undo what came before would take this back too.
            self.st.left_before = None;
        }
        if let Some(did) = did {
            self.st.left_before = Some((was, did));
        }
        self.write_left();
        self.left_changed();
    }
    /// Everything an agent has to know for the wish that was typed. levigo sends it nowhere.
    pub fn request(&mut self, copy: bool) {
        let wish = self.st.draft(Field::Wish).trim().to_string();
        if wish.is_empty() {
            return self.set_field(Some(Field::Wish));
        }
        let show = |p: PathBuf| p.to_string_lossy().into_owned();
        // Without this there would be nothing to go back to before the first change.
        let _ = write_atomic(&before(), self.st.left.text().as_bytes());
        let unset: Vec<&str> =
            [(Kind::Weather, "weather"), (Kind::Ai, "ai"), (Kind::Github, "github")].into_iter().filter(|k| crate::views::settings::missing(&self.st, k.0).is_some()).map(|k| k.1).collect();
        let t = smooth_core::agent::request(&wish, &self.st.left, &show(path()), &show(before()), include_str!("../../../docs/LEFT-ISLAND.md"), &self.st.sensors, &unset);
        if copy {
            if self.copy(&t) {
                self.st.requested = Some(wish);
                self.dirty |= topic::VIEW;
            }
            return;
        }
        let p = file("agent-request.txt");
        if write_atomic(&p, t.as_bytes()).is_ok() && !self.run.hands_off {
            smooth_platform::util::open(&show(p));
        }
    }
    /// Which widget the settings show in full.
    pub fn pick_widget(&mut self, n: Option<usize>) {
        self.set_field(None);
        self.st.picked = n;
        if let Some(w) = n.and_then(|n| self.st.left.widgets.get(n)) {
            let content = match w.kind {
                Kind::Text => w.text.clone(),
                Kind::File => w.path.clone(),
                Kind::Launch => w.open.clone(),
                Kind::Clock => w.zone.map_or(String::new(), |z| format!("{z:+}")),
                _ => String::new(),
            };
            for (f, t) in [(Field::Label, w.label.clone()), (Field::Content, content)] {
                self.st.drafts.insert(f, TextBox::new(&t));
            }
        }
        self.dirty |= topic::VIEW;
    }
    /// What was typed for the widget that is picked.
    pub fn widget_field(&mut self, f: Field, t: String) {
        let Some(n) = self.st.picked else { return };
        let Some(w) = self.st.left.widgets.get(n) else { return };
        let mut new = w.clone();
        // Explorer copies paths in quotes.
        let plain = || t.trim_matches('"').to_string();
        match (f, w.kind) {
            (Field::Label, _) => new.label = t,
            (_, Kind::Text) => new.text = t,
            (_, Kind::File) => new.path = plain(),
            (_, Kind::Launch) => new.open = plain(),
            (_, Kind::Clock) => new.zone = hours(&t),
            _ => {}
        }
        if new != *w {
            self.edit_left(Edit::Change(n, std::rc::Rc::new(move |w| *w = new.clone())));
        }
    }
}
