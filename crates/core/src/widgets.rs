//! The island on the left the way its owner wants it: a list of widgets in `left-island.json`, written by hand or by the settings.
//! docs/LEFT-ISLAND.md describes the file.
use crate::color::Color;
use crate::config::{Bar, DiskShows, Part};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

macro_rules! words {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}
words!(Kind { Cpu, Gpu, Memory, Disk, Network, Sensor, Weather, Media, Clock, Text, File, Launch, Ai, Github, ScreenTime, Wallpaper, Divider, Space });
words!(
    /// What a widget is made of.
    Piece { Icon, Label, Value, Detail, Chart }
);

words!(
    /// How the readings of the computer look when they are to read as one quiet group. Neighbours with the same style belong together.
    Style { Line, Stacked, Plate }
);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Widget {
    #[serde(rename = "type")]
    pub kind: Kind,
    /// `None`: what suits this kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub show: Option<Vec<Piece>>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// `#rrggbb`; empty for the accent colour.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub color: String,
    /// The letter of a disk; empty for the first one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub drive: String,
    /// What a disk tells.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub what: Option<DiskShows>,
    /// Part of the name of a graphics card; empty for the one with the most memory.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub card: String,
    /// The name of a reading, such as `CPU temperature`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sensor: String,
    /// Hours from UTC; without it a clock shows the time here.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zone: Option<f32>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
    /// A text file whose first line is shown.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub path: String,
    /// An address, a file or an app a click opens instead of the usual.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub open: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<Style>,
    /// From where on the value stands out: degrees, or per cent of the memory or the disk. 0: never.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alert: Option<f32>,
    /// What this version does not know is written back as it was.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Kind {
    /// What there is to choose from.
    pub fn pieces(self) -> &'static [Piece] {
        use Piece::*;
        match self {
            Kind::Cpu => &[Icon, Label, Value, Detail, Chart],
            Kind::Sensor => &[Icon, Label, Value, Chart],
            Kind::Gpu | Kind::Memory | Kind::Disk | Kind::Weather | Kind::Clock => &[Icon, Label, Value, Detail],
            Kind::Network => &[Icon, Value, Chart],
            Kind::File => &[Icon, Label, Value],
            Kind::Launch => &[Icon, Label],
            _ => &[],
        }
    }
    fn usual(self) -> &'static [Piece] {
        use Piece::*;
        match self {
            Kind::Cpu => &[Icon, Value, Chart],
            Kind::Gpu => &[Label, Value, Detail],
            Kind::Memory | Kind::Disk => &[Icon, Value, Detail],
            Kind::Clock | Kind::File | Kind::Sensor => &[Label, Value],
            _ => &[Icon, Value],
        }
    }
    /// One of these is all there can be: what the pill has to say.
    pub fn once(self) -> bool {
        matches!(self, Kind::Media)
    }
    /// It can be part of a quiet group.
    pub fn groups(self) -> bool {
        matches!(self, Kind::Cpu | Kind::Gpu | Kind::Memory | Kind::Disk | Kind::Sensor)
    }
    /// It reads the load of the computer.
    pub fn measured(self) -> bool {
        matches!(self, Kind::Cpu | Kind::Gpu | Kind::Memory | Kind::Disk | Kind::Network | Kind::Sensor)
    }
}

impl Widget {
    pub fn new(kind: Kind) -> Widget {
        Widget {
            kind,
            show: None,
            label: String::new(),
            color: String::new(),
            drive: String::new(),
            what: None,
            card: String::new(),
            sensor: String::new(),
            zone: None,
            text: String::new(),
            path: String::new(),
            open: String::new(),
            width: None,
            style: None,
            alert: None,
            rest: Map::new(),
        }
    }
    pub fn shows(&self, p: Piece) -> bool {
        self.pieces().contains(&p) && self.show.as_deref().unwrap_or(self.usual()).contains(&p)
    }
    /// Its style, if this kind has any.
    pub fn style(&self) -> Option<Style> {
        self.style.filter(|_| self.kind.groups())
    }
    /// A group is words and numbers only.
    pub fn pieces(&self) -> &'static [Piece] {
        use Piece::*;
        match self.kind {
            Kind::Sensor if self.style().is_some() => &[Label, Value],
            _ if self.style().is_some() => &[Label, Value, Detail],
            k => k.pieces(),
        }
    }
    fn usual(&self) -> &'static [Piece] {
        use Piece::*;
        match self.kind {
            Kind::Memory | Kind::Sensor if self.style().is_some() => &[Label, Value],
            _ if self.style().is_some() => &[Label, Value, Detail],
            k => k.usual(),
        }
    }
    /// It needs what others measure.
    pub fn senses(&self) -> bool {
        self.kind == Kind::Sensor || self.kind == Kind::Cpu && self.shows(Piece::Detail)
    }
    /// From where on its value stands out.
    pub fn limit(&self) -> Option<f32> {
        match (self.alert, self.kind) {
            (Some(v), _) => Some(v).filter(|v| *v > 0.0),
            (None, Kind::Cpu | Kind::Sensor) => Some(85.0),
            (None, Kind::Gpu) => self.style().map(|_| 85.0),
            (None, Kind::Memory | Kind::Disk) => self.style().map(|_| 90.0),
            _ => None,
        }
    }
    /// Show a piece or not. The last one stays: with nothing left there would be nothing to click either.
    pub fn flip(&mut self, p: Piece) {
        let mut v: Vec<Piece> = self.pieces().iter().copied().filter(|x| self.shows(*x)).collect();
        if v.contains(&p) {
            v.retain(|x| *x != p);
        } else {
            v.push(p);
        }
        if !v.is_empty() {
            self.show = Some(v);
        }
    }
    /// Which reading a sensor shows. Everybody asks for this one first.
    pub fn sensor(&self) -> &str {
        if self.sensor.is_empty() {
            "CPU temperature"
        } else {
            &self.sensor
        }
    }
    pub fn tint(&self) -> Option<Color> {
        Color::parse(&self.color)
    }
    fn repair(&mut self) {
        let cut = |s: &mut String, n: usize| *s = s.chars().filter(|c| !c.is_control()).take(n).collect();
        cut(&mut self.label, 24);
        cut(&mut self.text, 60);
        self.width = self.width.filter(|w| w.is_finite()).map(|w| w.clamp(2.0, 200.0));
        self.alert = self.alert.filter(|a| a.is_finite()).map(|a| a.clamp(0.0, 200.0));
        self.zone = self.zone.filter(|z| z.is_finite()).map(|z| z.clamp(-12.0, 14.0));
        if self.tint().is_none() {
            self.color.clear();
        }
    }
}

/// The whole file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub widgets: Vec<Widget>,
    /// Entries nobody can make sense of, and where they were. They are left out, said to the user, and written back.
    pub odd: Vec<(usize, Value, String)>,
    rest: Map<String, Value>,
}

impl Layout {
    /// Only a slip in the notation makes the whole file unreadable. The message says where it is.
    pub fn parse(text: &str) -> Result<Layout, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("line {}, column {}", e.line(), e.column()))?;
        let (list, rest) = match v {
            Value::Array(a) => (a, Map::new()),
            Value::Object(mut m) => match m.shift_remove("widgets") {
                Some(Value::Array(a)) => (a, m),
                _ => return Err("\"widgets\" is not a list".into()),
            },
            _ => return Err("this is not a list of widgets".into()),
        };
        let mut l = Layout { rest, ..Default::default() };
        for (i, v) in list.into_iter().enumerate() {
            match serde_json::from_value::<Widget>(v.clone()) {
                Ok(w) if w.kind.once() && l.widgets.iter().any(|x| x.kind == w.kind) => l.odd.push((i, v, "only one of these can be there".into())),
                Ok(mut w) => {
                    w.repair();
                    l.widgets.push(w);
                }
                Err(e) => {
                    let name = v.get("type").and_then(Value::as_str);
                    let known = name.is_some_and(|n| serde_json::from_value::<Kind>(n.into()).is_ok());
                    let why = match name {
                        Some(n) if !known => format!("there is no widget called \"{n}\""),
                        None => "it has no \"type\"".into(),
                        _ => e.to_string(),
                    };
                    l.odd.push((i, v, why));
                }
            }
        }
        Ok(l)
    }
    pub fn text(&self) -> String {
        let mut list: Vec<Value> = self.widgets.iter().filter_map(|w| serde_json::to_value(w).ok()).collect();
        for (i, v, _) in &self.odd {
            list.insert((*i).min(list.len()), v.clone());
        }
        let mut m = self.rest.clone();
        m.insert("widgets".into(), Value::Array(list));
        serde_json::to_string_pretty(&Value::Object(m)).unwrap_or_default() + "\n"
    }
    /// The processor, the graphics card, the memory and the disk as one group, where the first of them was. What says the same goes.
    pub fn group(&mut self, style: Style) {
        // They stand together already, so only the look changes.
        if self.style().is_some() {
            self.widgets.iter_mut().filter(|w| w.style().is_some()).for_each(|w| w.style = Some(style));
            return;
        }
        const ORDER: [Kind; 4] = [Kind::Cpu, Kind::Gpu, Kind::Memory, Kind::Disk];
        let same = |w: &Widget| {
            let n = w.sensor().to_lowercase();
            w.kind == Kind::Sensor && (n == "cpu temperature" || n == "cpu usage" || n.starts_with("gpu") && (n.ends_with(" temperature") || n.ends_with(" usage") && !n.contains("memory")))
        };
        let ours = |w: &Widget| ORDER.contains(&w.kind) || same(w);
        let at = self.widgets.iter().position(ours).unwrap_or(0);
        let mut all = vec![];
        for k in ORDER {
            let mut have: Vec<Widget> = self.widgets.iter().filter(|w| w.kind == k).cloned().collect();
            if have.is_empty() {
                have.push(Widget::new(k));
            }
            for mut w in have {
                (w.style, w.show) = (Some(style), None);
                all.push(w);
            }
        }
        self.widgets.retain(|w| !ours(w));
        if self.widgets.get(at).is_some_and(|w| !matches!(w.kind, Kind::Divider | Kind::Space | Kind::Media)) {
            all.push(Widget::new(Kind::Divider));
        }
        self.widgets.splice(at..at, all);
    }
    /// The style of the first widget that has one.
    pub fn style(&self) -> Option<Style> {
        self.widgets.iter().find_map(Widget::style)
    }
    pub fn ungroup(&mut self) {
        for w in self.widgets.iter_mut().filter(|w| w.style().is_some()) {
            (w.style, w.show) = (None, None);
        }
    }
    /// What was on the bar before there was such a file.
    pub fn before(bar: &Bar) -> Layout {
        let one = |p: Part| {
            let kind = match p {
                Part::Cpu => Kind::Cpu,
                Part::Gpu => Kind::Gpu,
                Part::Memory => Kind::Memory,
                Part::Disk => Kind::Disk,
                Part::Network => Kind::Network,
                Part::Weather => Kind::Weather,
                Part::Media => Kind::Media,
                Part::Ai => Kind::Ai,
                Part::Github => Kind::Github,
                Part::ScreenTime => Kind::ScreenTime,
                Part::Wallpaper => Kind::Wallpaper,
            };
            let mut w = Widget::new(kind);
            match kind {
                Kind::Gpu => w.card.clone_from(&bar.gpu),
                Kind::Disk => w.what = Some(bar.disk).filter(|d| *d != DiskShows::Free),
                _ => {}
            }
            w
        };
        Layout { widgets: bar.left().into_iter().map(one).collect(), ..Default::default() }
    }
}

/// `+9`, `-3:30` or `5.5` as hours.
pub fn hours(s: &str) -> Option<f32> {
    let s = s.trim().trim_start_matches("UTC").trim_start_matches("GMT").trim();
    let (sign, n) = match s.strip_prefix(['-', '−']) {
        Some(n) => (-1.0, n),
        None => (1.0, s.trim_start_matches('+')),
    };
    let h = match n.split_once(':') {
        Some((h, m)) => h.parse::<u8>().ok()? as f32 + m.parse::<u8>().ok().filter(|m| *m < 60)? as f32 / 60.0,
        None => n.parse::<f32>().ok()?,
    };
    (0.0..=14.0).contains(&h).then_some(sign * h).filter(|h| *h >= -12.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    #[test]
    fn the_layout_there_was_carries_over() {
        let c = Config::parse("[bar]\norder = [\"pill\", \"disk\", \"cpu\", \"memory\", \"apps\", \"status\"]\ndisk = \"activity\"\n");
        let l = Layout::before(&c.bar);
        assert_eq!(l.widgets.iter().map(|w| w.kind).collect::<Vec<_>>(), [Kind::Disk, Kind::Cpu, Kind::Memory, Kind::Weather, Kind::Media]);
        assert_eq!(l.widgets[0].what, Some(DiskShows::Activity));
        assert_eq!(Layout::parse(&l.text()).unwrap(), l);
        let c = Config::parse("[bar]\nleft = [\"gpu\", \"media\"]\ngpu = \"RTX\"\n");
        assert_eq!(Layout::before(&c.bar).widgets[0].card, "RTX");
    }
    #[test]
    fn one_bad_widget_costs_one_widget_and_stays_in_the_file() {
        let l = Layout::parse(
            r##"{"note":"mine","widgets":[{"type":"cpu","color":"#ff0000","mood":"good"},{"type":"toaster"},{"type":"disk","drive":"D","width":1e9},7,{"type":"media"},{"type":"media"}]}"##,
        )
        .unwrap();
        assert_eq!(l.widgets.iter().map(|w| w.kind).collect::<Vec<_>>(), [Kind::Cpu, Kind::Disk, Kind::Media]);
        assert_eq!((l.odd.len(), l.odd[0].0, l.widgets[1].width), (3, 1, Some(200.0)));
        assert_eq!((l.odd[0].2.as_str(), l.odd[1].2.as_str()), ("there is no widget called \"toaster\"", "it has no \"type\""));
        let t = l.text();
        assert!(["\"note\": \"mine\"", "\"mood\": \"good\"", "\"toaster\""].iter().all(|x| t.contains(x)), "{t}");
        assert_eq!(Layout::parse(&t).unwrap(), l);
    }
    #[test]
    fn says_where_a_slip_is() {
        assert_eq!(Layout::parse("{\n \"widgets\": [,]\n}").unwrap_err(), "line 2, column 14");
        assert!(["", "7", "{}", r#"{"widgets":3}"#].iter().all(|t| Layout::parse(t).is_err()));
        // A bare list is good enough, and so is an empty one.
        assert_eq!(Layout::parse("[]").unwrap().widgets, []);
    }
    #[test]
    fn something_is_always_left_to_see() {
        let mut w = Widget::new(Kind::Launch);
        assert!(w.shows(Piece::Icon));
        w.flip(Piece::Icon);
        assert!(w.shows(Piece::Icon));
        w.flip(Piece::Label);
        w.flip(Piece::Icon);
        assert_eq!(w.show, Some(vec![Piece::Label]));
    }
    #[test]
    fn readings_become_one_group() {
        let mut l = Layout::parse(
            r#"[{"type":"clock"},{"type":"cpu","show":["icon"]},{"type":"sensor","show":["value"]},{"type":"gpu","card":"RTX"},{"type":"disk","label":"SSD"},{"type":"weather"},{"type":"sensor","sensor":"GPU1 power"},{"type":"media"}]"#,
        )
        .unwrap();
        l.group(Style::Line);
        use Kind::*;
        assert_eq!(l.widgets.iter().map(|w| w.kind).collect::<Vec<_>>(), [Clock, Cpu, Gpu, Memory, Disk, Divider, Weather, Sensor, Media]);
        assert_eq!((l.widgets[2].card.as_str(), l.widgets[4].label.as_str(), l.widgets[1].shows(Piece::Detail), l.widgets[1].shows(Piece::Icon)), ("RTX", "SSD", true, false));
        // Once more changes nothing.
        let before = l.clone();
        l.group(Style::Line);
        assert_eq!(l, before);
        assert_eq!(Layout::parse(&l.text()).unwrap(), l);
        // What was chosen for one of them stays with another look.
        l.widgets[1].show = Some(vec![Piece::Value]);
        l.group(Style::Stacked);
        assert_eq!((l.style(), l.widgets[1].shows(Piece::Label)), (Some(Style::Stacked), false));
        l.ungroup();
        assert_eq!((l.style(), l.widgets[1].shows(Piece::Chart)), (None, true));
    }
    #[test]
    fn what_stands_out_is_up_to_the_user() {
        let w = |t: &str| Layout::parse(&format!("[{t}]")).unwrap().widgets.remove(0);
        assert_eq!(w(r#"{"type":"cpu","style":"line"}"#).limit(), Some(85.0));
        assert_eq!(w(r#"{"type":"cpu","style":"line","alert":70}"#).limit(), Some(70.0));
        assert_eq!(w(r#"{"type":"disk","style":"line","alert":0}"#).limit(), None);
        // As they always were.
        assert_eq!((w(r#"{"type":"memory"}"#).limit(), w(r#"{"type":"cpu"}"#).senses(), w(r#"{"type":"weather","style":"line"}"#).style()), (None, false, None));
    }
    #[test]
    fn reads_time_zones() {
        assert_eq!(["+9", "-3:30", "UTC+5.5", "0", "−4"].map(hours), [Some(9.0), Some(-3.5), Some(5.5), Some(0.0), Some(-4.0)]);
        assert_eq!(["", "Tokyo", "+99", "-13", "3:75"].map(hours), [None; 5]);
    }
}
