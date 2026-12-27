//! Readings other programs have taken: temperatures, clocks, power, fans, frames. Reading the sensors of a computer needs a driver, and those who
//! care have one running already: MSI Afterburner, or RivaTuner Statistics Server (RTSS) with an overlay. Both leave what they know in shared memory.

/// One value and what it is called, such as `CPU temperature`, 49, `°C`.
#[derive(Clone, Debug, PartialEq)]
pub struct Reading {
    pub name: String,
    pub value: f32,
    pub unit: String,
}

fn text(b: &[u8]) -> String {
    // Both write the letters of Windows' own page, where the first 256 are nearly those of Unicode.
    b.iter().take_while(|c| **c != 0).map(|c| *c as char).collect::<String>().trim().to_string()
}
fn int(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at + 4).map(|x| u32::from_le_bytes(x.try_into().unwrap()))
}

/// Shared memory, or something like it: so many bytes from there.
pub type Memory<'a> = &'a dyn Fn(usize, usize) -> Option<Vec<u8>>;

/// `MAHMSharedMemory`: what is ticked in the monitoring of Afterburner. `now` in seconds since 1970; what is old is not worth showing.
pub fn afterburner(m: Memory, now: i64) -> Vec<Reading> {
    let read = || {
        let h = m(0, 24)?;
        let (sign, head, count, size, time) = (int(&h, 0)?, int(&h, 8)?, int(&h, 12)?, int(&h, 16)?, int(&h, 20)?);
        // `MAHM`; zeros or 0xDEAD while it is not measuring.
        if sign != 0x4D41_484D || (now - time as i64).abs() > 15 || !(1324..=4096).contains(&size) || count > 512 {
            return None;
        }
        let one = |i: u32| {
            let b = m((head + i * size) as usize, 1324)?;
            let value = f32::from_bits(int(&b, 1300)?);
            Some(Reading { name: text(&b[..260]), value, unit: text(&b[260..520]) }).filter(|r| !r.name.is_empty() && r.value.is_finite() && r.value < f32::MAX / 2.0)
        };
        Some((0..count).filter_map(one).collect())
    };
    read().unwrap_or_default()
}

/// `RTSSSharedMemoryV2`: the text of an overlay somebody else has put there, and a number that grows while it is alive.
pub fn overlay(m: Memory) -> Option<(String, u32)> {
    let h = m(0, 36)?;
    let (sign, size, from, count, frame) = (int(&h, 0)?, int(&h, 20)? as usize, int(&h, 24)? as usize, int(&h, 28)?, int(&h, 32)?);
    if sign != 0x5254_5353 || count > 64 {
        return None;
    }
    (0..count as usize)
        .find_map(|i| {
            let at = from + i * size;
            if text(&m(at + 256, 256)?) != "RTSSOverlayEditor" {
                return None;
            }
            // Three places, for ever longer texts.
            let long = (size >= 512 + 4096 + 262_144 + 32_768).then(|| m(at + 512 + 4096 + 262_144, 32_768)).flatten();
            [long, m(at + 512, 4096), m(at, 256)].into_iter().flatten().map(|b| text(&b)).find(|t| !t.is_empty())
        })
        .map(|t| (t, frame))
}
/// Frames per second and the time of one frame, of the program `front` or of whichever draws. `now`: milliseconds since the computer was started.
pub fn frames(m: Memory, front: u32, now: u32) -> Vec<Reading> {
    let read = || {
        let h = m(0, 36)?;
        let (sign, size, from, count) = (int(&h, 0)?, int(&h, 8)? as usize, int(&h, 12)? as usize, int(&h, 16)?);
        if sign != 0x5254_5353 || count > 1024 {
            return None;
        }
        let one = |i: usize| {
            let b = m(from + i * size, 284)?;
            let (pid, t0, t1, n, frame) = (int(&b, 0)?, int(&b, 268)?, int(&b, 272)?, int(&b, 276)?, int(&b, 280)?);
            (pid != 0 && t1 > t0 && now.wrapping_sub(t1) < 2500 && n > 0).then(|| (pid == front, t1, n as f32 * 1000.0 / (t1 - t0) as f32, frame as f32 / 1000.0))
        };
        let best = (0..count as usize).filter_map(one).max_by_key(|a| (a.0, a.1))?;
        Some(vec![Reading { name: "Framerate".into(), value: best.2, unit: "FPS".into() }, Reading { name: "Frametime".into(), value: best.3, unit: "ms".into() }])
    };
    read().unwrap_or_default()
}

/// How an overlay is laid out: the text of each layer with `%names%` in it, and what these are measured in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    layers: Vec<(u32, String)>,
    units: Vec<(String, String)>,
}
/// The file of the Overlay Editor, an old-fashioned list of sections.
pub fn plan(b: &[u8]) -> Plan {
    let all: String = b.iter().map(|c| *c as char).collect();
    let (mut p, mut section, mut name) = (Plan::default(), String::new(), String::new());
    for line in all.lines().map(str::trim) {
        if let Some(s) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = s.to_string();
            name.clear();
        } else if let Some((k, v)) = line.split_once('=') {
            let layer = section.strip_prefix("Layer").and_then(|n| n.parse().ok());
            match (k, layer) {
                ("Text", Some(n)) => p.layers.push((n, v.to_string())),
                ("Name", None) if section.starts_with("Source") => name = v.to_string(),
                ("Units", None) if section.starts_with("Source") && !name.is_empty() => p.units.push((std::mem::take(&mut name), v.to_string())),
                _ => {}
            }
        }
    }
    p
}
/// Without the marks for colours, sizes and places.
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut within = false;
    for c in s.chars() {
        match c {
            '<' => within = true,
            '>' if within => within = false,
            _ if !within => out.push(c),
            _ => {}
        }
    }
    out.trim().to_string()
}
/// Find the values in the finished text of an overlay: each layer is compared with what it was made from.
pub fn values(p: &Plan, shown: &str) -> Vec<Reading> {
    let mut out: Vec<Reading> = vec![];
    for part in shown.split("<L").skip(1) {
        let Some((n, rest)) = part.split_once('>') else { continue };
        let Some((_, made)) = n.parse::<u32>().ok().and_then(|n| p.layers.iter().find(|l| l.0 == n)) else { continue };
        let (made, text) = (plain(made), plain(rest));
        let mut left = text.as_str();
        // Words, name, words, name, words.
        let mut parts = made.split('%').peekable();
        let fits = |words: &str, left: &mut &str| match left.trim_start().strip_prefix(words.trim()) {
            Some(l) => {
                *left = l;
                true
            }
            None => false,
        };
        if !fits(parts.next().unwrap_or(""), &mut left) {
            continue;
        }
        while let Some(name) = parts.next() {
            // A sign of its own, as in `6 %`.
            let Some((unit_name, unit)) = p.units.iter().find(|u| u.0 == name) else { break };
            let number = left.trim_start();
            let end = number.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(number.len());
            let Ok(value) = number[..end].parse::<f32>() else { break };
            left = &number[end..];
            if !out.iter().any(|r| r.name == *unit_name) {
                out.push(Reading { name: unit_name.clone(), value, unit: unit.clone() });
            }
            if !fits(parts.next().unwrap_or(""), &mut left) {
                break;
            }
        }
    }
    out
}

/// Add what is not there yet.
pub fn join(mut a: Vec<Reading>, b: Vec<Reading>) -> Vec<Reading> {
    for r in b {
        if !a.iter().any(|x| x.name.eq_ignore_ascii_case(&r.name)) {
            a.push(r);
        }
    }
    a
}

impl Reading {
    /// As it is written on the bar, and the widest it is likely to get, so that nothing beside it moves.
    pub fn text(&self) -> (String, String) {
        let unit = match self.unit.as_str() {
            "" | "FPS" => String::new(),
            u => format!(" {u}"),
        };
        let digits = match self.unit.as_str() {
            "GB" | "ms" => 1,
            "V" => 2,
            _ => 0,
        };
        let one = format!("{:.digits$}", self.value);
        let least = match self.unit.as_str() {
            "°C" | "%" | "°F" => "88",
            "W" | "FPS" => "888",
            "GB" | "ms" => "88.8",
            _ => "",
        };
        let wide: String = one.chars().map(|c| if c.is_ascii_digit() { '8' } else { c }).collect();
        let wide = if wide.len() < least.len() { least.to_string() } else { wide };
        (one + &unit, wide + &unit)
    }
    /// 0 to 1, for a chart, when there is a natural end.
    pub fn most(&self) -> Option<f32> {
        matches!(self.unit.as_str(), "%" | "°C").then_some(100.0)
    }
}
/// What stands in front of a value when nobody has named it.
pub fn short(name: &str) -> &str {
    match name {
        "Framerate" => "FPS",
        "Frametime" => "",
        _ => name.split(' ').next().unwrap_or(name),
    }
}
/// One of many of its kind, such as `CPU17 clock`.
pub fn single(name: &str) -> bool {
    name.strip_prefix("CPU").and_then(|n| n.split(' ').next()).is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn reading(name: &str, value: f32, unit: &str) -> Reading {
        Reading { name: name.into(), value, unit: unit.into() }
    }
    fn put(b: &mut [u8], at: usize, v: &[u8]) {
        b[at..at + v.len()].copy_from_slice(v);
    }
    fn from(b: &[u8]) -> impl Fn(usize, usize) -> Option<Vec<u8>> + '_ {
        |at, n| b.get(at..at + n).map(<[u8]>::to_vec)
    }

    const FILE: &[u8] = b"[General]\r\nSources=4\r\n[Source0]\r\nName=CPU temperature\r\nUnits=\xb0C\r\nProvider=HAL\r\n[Source1]\r\nName=CPU usage\r\nUnits=%\r\n[Source2]\r\nName=RAM usage\r\nUnits=GB\r\n[Source3]\r\nName=Total RAM\r\nUnits=GB\r\n\
        [Layer0]\r\nName=background\r\nText=\r\n[Layer1]\r\nText=FPS <FR>\r\n[Layer5]\r\nName=CPU usage\r\nText=%CPU usage% %\r\n[Layer7]\r\nText=%CPU temperature%\r\n[Layer8]\r\nText=\xb0C\r\n[Layer15]\r\nText=RAM %RAM usage%/%Total RAM%\r\n";

    #[test]
    fn finds_the_values_of_an_overlay() {
        let p = plan(FILE);
        let shown = "<FNT><S0=200><C1=FFFFFF><P=0,0><L0><C=81000000><B=0,0><C><E=-195,-4> <P=-1,-1><L1><S0><C1>FPS <FR><C><S><P=-53,-1><L5><S0><C1>6 %<C><S><P=-77,-1><L7><S0><C1>49<C><S><P=-81,-1><L8><C1>°C<C><P=-1,-1><L15>RAM 12.57/32.00<C>";
        assert_eq!(values(&p, shown), [reading("CPU usage", 6.0, "%"), reading("CPU temperature", 49.0, "°C"), reading("RAM usage", 12.57, "GB"), reading("Total RAM", 32.0, "GB")]);
        // Something else than expected is no value, and does no harm.
        for odd in ["", "<L", "<L5>", "<L5>N/A %", "<L99>7", "<L7><C1>", "<L15>12.57", "<L5"] {
            assert_eq!(values(&p, odd), [], "{odd}");
        }
        assert_eq!(values(&plan(b""), shown), []);
        assert_eq!(values(&p, "<L15>RAM 12/x"), [reading("RAM usage", 12.0, "GB")]);
    }
    #[test]
    fn reads_afterburner_while_it_measures() {
        let mut b = vec![0u8; 32 + 3 * 1324];
        assert_eq!(afterburner(&from(&b), 1000), [], "paused");
        for (i, v) in [0x4D41_484Du32, 0x20000, 32, 3, 1324, 995].into_iter().enumerate() {
            put(&mut b, i * 4, &v.to_le_bytes());
        }
        for (i, (n, u, v)) in [("CPU temperature", &b"\xb0C"[..], 61.0f32), ("Fan speed", b"%", f32::MAX), ("Core clock", b"MHz", 2805.0)].into_iter().enumerate() {
            let at = 32 + i * 1324;
            put(&mut b, at, n.as_bytes());
            put(&mut b, at + 260, u);
            put(&mut b, at + 1300, &v.to_le_bytes());
        }
        // The largest number means that there is none.
        assert_eq!(afterburner(&from(&b), 1000), [reading("CPU temperature", 61.0, "°C"), reading("Core clock", 2805.0, "MHz")]);
        assert_eq!(afterburner(&from(&b), 1060), [], "it was closed a minute ago");
        assert_eq!(afterburner(&from(&b[..40]), 1000), [], "cut off");
    }
    #[test]
    fn frames_are_those_of_the_program_in_front() {
        let (size, from_) = (300usize, 64usize);
        let mut b = vec![0u8; from_ + 3 * size];
        for (i, v) in [0x5254_5353u32, 0x20015, size as u32, from_ as u32, 3].into_iter().enumerate() {
            put(&mut b, i * 4, &v.to_le_bytes());
        }
        for (i, app) in [[7u32, 9000, 10000, 144, 6900], [8, 9000, 10100, 66, 16600], [9, 1000, 2000, 60, 16600]].iter().enumerate() {
            let at = from_ + i * size;
            put(&mut b, at, &app[0].to_le_bytes());
            for (j, v) in app[1..].iter().enumerate() {
                put(&mut b, at + 268 + j * 4, &v.to_le_bytes());
            }
        }
        assert_eq!(frames(&from(&b), 7, 10500), [reading("Framerate", 144.0, "FPS"), reading("Frametime", 6.9, "ms")]);
        // The latest, if the one in front draws nothing.
        assert_eq!(frames(&from(&b), 1, 10500)[0].value, 60.0);
        assert_eq!(frames(&from(&b), 7, 60000), [], "the game is over");
    }
    #[test]
    fn what_is_on_the_bar_does_not_twitch() {
        for (r, t) in [
            (reading("a", 49.4, "°C"), ("49 °C", "88 °C")),
            (reading("a", 7.0, "W"), ("7 W", "888 W")),
            (reading("a", 12.57, "GB"), ("12.6 GB", "88.8 GB")),
            (reading("a", 143.6, "FPS"), ("144", "888")),
            (reading("a", 5088.0, "MHz"), ("5088 MHz", "8888 MHz")),
        ] {
            assert_eq!(r.text(), (t.0.to_string(), t.1.to_string()));
        }
        assert_eq!((short("CPU temperature"), short("Framerate"), short("GPU1 power")), ("CPU", "FPS", "GPU1"));
        assert!(single("CPU17 clock") && !single("CPU clock") && !single("GPU1 usage"));
    }
}
