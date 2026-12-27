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
    /// What this version does not know is written back as it was.
    #[serde(flatten)]
    pub rest: Map<String, Value>,
}

impl Kind {
    /// What there is to choose from.
    pub fn pieces(self) -> &'static [Piece] {
        use Piece::*;
        match self {
            Kind::Cpu | Kind::Sensor => &[Icon, Label, Value, Chart],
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
            rest: Map::new(),
        }
    }
    pub fn shows(&self, p: Piece) -> bool {
        self.show.as_deref().unwrap_or(self.kind.usual()).contains(&p)
    }
    /// Show a piece or not. The last one stays: with nothing left there would be nothing to click either.
    pub fn flip(&mut self, p: Piece) {
        let mut v: Vec<Piece> = self.kind.pieces().iter().copied().filter(|x| self.shows(*x)).collect();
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
    fn reads_time_zones() {
        assert_eq!(["+9", "-3:30", "UTC+5.5", "0", "−4"].map(hours), [Some(9.0), Some(-3.5), Some(5.5), Some(0.0), Some(-4.0)]);
        assert_eq!(["", "Tokyo", "+99", "-13", "3:75"].map(hours), [None; 5]);
    }
}
