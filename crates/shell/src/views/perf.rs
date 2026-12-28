//! The performance panel: the page of Task Manager with that name, in our glass.
use super::bar::{percent, speed};
use crate::history::KEPT;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::perf::{Detail, Drive, Gpu, Link};

const SIZE: (f32, f32) = (900.0, 580.0);
const PAD: f32 = 20.0;
const NAV: f32 = 252.0;
const ROW: f32 = 66.0;
/// A quiet network or drive should not look busy.
const LEAST_NET: f32 = 12_500.0;
const LEAST_DISK: f32 = 102_400.0;

pub fn size(ctx: Ctx) -> (f32, f32) {
    (SIZE.0.min(ctx.w - 24.0), SIZE.1.min(ctx.h - 90.0))
}

/// `9.8 Mbps`, from bytes per second.
fn bits(v: f64) -> String {
    let v = v * 8.0;
    let (n, u) = match v {
        v if v >= 1e9 => (v / 1e9, "Gbps"),
        v if v >= 1e6 => (v / 1e6, "Mbps"),
        _ => (v / 1e3, "Kbps"),
    };
    let s = if n >= 100.0 || u == "Kbps" { format!("{n:.0}") } else { format!("{n:.1}") };
    format!("{} {u}", s.trim_end_matches(".0"))
}
fn ghz(mhz: u32) -> String {
    format!("{:.2} GHz", mhz as f32 / 1000.0)
}
fn degrees(t: f32) -> String {
    format!("{} °C", t.round() as i32)
}
/// `2:06:53:58`: days, hours, minutes, seconds.
fn uptime(s: u64) -> String {
    format!("{}:{:02}:{:02}:{:02}", s / 86400, s / 3600 % 24, s / 60 % 60, s % 60)
}
/// Without the maker, which says less than the end of the name and takes its place.
fn model(name: &str) -> String {
    ["(R)", "(TM)"].iter().fold(name.to_string(), |s, x| s.replace(x, "")).trim_start_matches("NVIDIA ").trim_start_matches("AMD ").to_string()
}
fn disk_name(d: &Drive) -> String {
    format!("{} {} ({})", tr("Disk"), d.number, d.letters)
}

/// One line of the list on the left.
struct Item {
    what: Perf,
    name: String,
    about: String,
    now: String,
    line: &'static str,
    key: String,
    least: f32,
}
fn items(d: &Detail) -> Vec<Item> {
    let share = 0.0;
    let item = |what, name: &str, about: String, now: String, key: &str, least| Item { what, name: name.into(), about, now, line: "", key: key.into(), least };
    let m = &d.memory;
    let mut v = vec![
        item(Perf::Cpu, "CPU", String::new(), [Some(percent(d.cpu.load)), d.cpu.mhz.map(ghz)].into_iter().flatten().collect::<Vec<_>>().join("  "), "cpu", share),
        item(Perf::Memory, tr("Memory"), String::new(), format!("{} / {} ({})", bytes(m.used), bytes(m.total), percent(m.used as f32 / m.total.max(1) as f32)), "memory", share),
    ];
    for x in &d.drives {
        v.push(item(Perf::Disk(x.number), &disk_name(x), x.kind.clone(), percent(x.busy), &format!("disk:{}", x.number), share));
    }
    if let Some(n) = &d.net {
        let kind = if n.wireless { "Wi-Fi" } else { "Ethernet" };
        let about = if n.name == kind { String::new() } else { n.name.clone() };
        v.push(Item { line: "net:up", ..item(Perf::Network, kind, about, format!("↓ {}  ↑ {}", bits(n.down), bits(n.up)), "net:down", LEAST_NET) });
    }
    for (i, g) in d.gpus.iter().enumerate() {
        let now = [g.load.map(percent), g.temperature.map(|t| format!("({})", degrees(t)))].into_iter().flatten().collect::<Vec<_>>().join(" ");
        v.push(item(Perf::Gpu(i), &format!("GPU {i}"), model(&g.name), now, &format!("gpu:{i}"), share));
    }
    v
}

/// What the peak of these lines is, but no less than `least`; shares of a whole have no `least` and fill it at 1.
fn peak(st: &State, keys: &[&str], least: f32) -> f32 {
    if least == 0.0 {
        return 1.0;
    }
    round_up(keys.iter().filter_map(|k| st.traces.get(*k)).flatten().copied().fold(0.0, f32::max), least)
}
/// The end of a scale, no less than `least`: 1, 2 or 5 and zeros, of a unit people know. So a line has room above it, and the scale stays while the
/// peak moves a little.
fn round_up(v: f32, least: f32) -> f32 {
    // Bits go by thousands, bytes by 1024.
    let (unit, kilo) = if least == LEAST_NET { (125.0, 1000.0) } else { (1024.0, 1024.0f32) };
    (0..4).flat_map(|n| [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0].map(|x| x * unit * kilo.powi(n))).find(|top| *top >= least && *top >= v).unwrap_or(v.max(least))
}
/// The parts of a line that were measured: where each begins, and its values.
fn parts(t: impl Iterator<Item = f32>) -> Vec<(usize, Vec<f32>)> {
    let mut out: Vec<(usize, Vec<f32>)> = vec![];
    for (i, v) in t.enumerate().filter(|x| !x.1.is_nan()) {
        match out.last_mut() {
            Some((from, p)) if *from + p.len() == i => p.push(v),
            _ => out.push((i, vec![v])),
        }
    }
    out
}
/// Lines over the last minute, the newest reading at the right edge. Before the first one there is nothing.
fn graph(ui: &mut Ui, r: Rect, keys: &[(&str, Color)], top: f32, cells: (usize, usize)) {
    let c = ui.c;
    let q = 8.0f32.min(r.h / 6.0);
    ui.p.fill(r, q, c.well);
    for i in 1..cells.0 {
        ui.p.fill(rect(r.x + r.w * i as f32 / cells.0 as f32, r.y, 1.0, r.h), 0.0, c.line.alpha(c.line.a * 0.5));
    }
    for i in 1..cells.1 {
        ui.p.fill(rect(r.x, r.y + r.h * i as f32 / cells.1 as f32, r.w, 1.0), 0.0, c.line.alpha(c.line.a * 0.5));
    }
    let a = r.inset(1.0, 2.0);
    for (n, (k, col)) in keys.iter().enumerate() {
        let Some(t) = ui.st.traces.get(*k) else { continue };
        let step = a.w / (KEPT - 1) as f32;
        for (from, v) in parts(t.iter().map(|v| v / top)) {
            let x = a.right() - (t.len() - 1 - from) as f32 * step;
            if let [v] = v[..] {
                ui.p.circle(x, a.bottom() - v.clamp(0.0, 1.0) * a.h, 1.0, *col);
                continue;
            }
            ui.p.plot(rect(x, a.y, (v.len() - 1) as f32 * step, a.h), &v, if r.h > 90.0 { 1.8 } else { 1.3 }, *col, n == 0);
        }
    }
    ui.p.stroke(r, q, 1.0, c.line);
}
fn caption(ui: &Ui, a: &mut Rect, left: &str, right: &str) {
    let r = a.cut_top(20.0);
    let w = ui.p.measure(right, 11.5, 400) + 4.0;
    ui.right(right, rect(r.right() - w, r.y, w, r.h), 11.5, 400, ui.c.dim);
    ui.text(left, rect(r.x, r.y, r.w - w - 6.0, r.h), 11.5, 400, ui.c.dim);
}

/// Which line is which, after the words of a caption.
fn legend(ui: &Ui, r: Rect, after: &str, all: &[(&str, Color)]) {
    let mut x = r.x + ui.p.measure(after, 11.5, 400) + 16.0;
    for (name, col) in all {
        ui.p.circle(x + 3.0, r.y + 10.0, 3.0, *col);
        let w = ui.p.measure(name, 11.5, 400) + 2.0;
        ui.text(name, rect(x + 11.0, r.y, w, 20.0), 11.5, 400, ui.c.dim);
        x += w + 25.0;
    }
}

/// The one that is chosen, unless it has been taken out.
fn chosen(st: &State, d: &Detail) -> Perf {
    if let Perf::Volume(l) = st.chosen {
        return d.drives.iter().find(|x| x.letters.contains(l)).map_or(Perf::Cpu, |x| Perf::Disk(x.number));
    }
    items(d).iter().map(|i| i.what).find(|w| *w == st.chosen).unwrap_or_default()
}

pub fn draw(ui: &mut Ui) {
    let c = ui.c;
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(34.0);
    let label = tr("Task Manager");
    let w = ui.p.measure(label, 13.0, 600) + 44.0;
    ui.button(head.cut_right(w).inset(0.0, 1.0), Some(g::SPEED), label, Kind::Normal, Act::Url("taskmgr.exe".into()));
    ui.text(tr("Performance"), head, 17.0, 600, c.text);
    a.cut_top(12.0);
    let st = ui.st;
    let Some(d) = &st.perf else {
        ui.center(tr("Reading…"), a, 13.0, 400, c.faint);
        return;
    };
    let list = a.cut_left(NAV);
    a.cut_left(20.0);
    ui.out.body = Some((list, items(d).len() as f32 * ROW));
    match chosen(st, d) {
        Perf::Cpu => cpu(ui, a, d),
        Perf::Memory => memory(ui, a, d),
        // `chosen` has turned it into its drive.
        Perf::Volume(_) => {}
        Perf::Disk(n) => {
            if let Some(x) = d.drives.iter().find(|x| x.number == n) {
                disk(ui, a, x);
            }
        }
        Perf::Network => {
            if let Some(n) = &d.net {
                net(ui, a, n);
            }
        }
        Perf::Gpu(i) => {
            if let Some(x) = d.gpus.get(i) {
                gpu(ui, a, i, x);
            }
        }
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(d) = &st.perf else { return };
    let mut a = ui.p.area();
    let on = chosen(st, d);
    for i in items(d) {
        let r = a.cut_top(ROW).inset(0.0, 2.0);
        if i.what == on {
            ui.p.fill(r, 14.0, c.card);
        }
        let s = ui.spot(r, &i.name, 14.0, Act::Perf(i.what));
        s.role = Role::Radio(i.what == on);
        s.detail = i.now.clone();
        let mut q = r.inset(9.0, 8.0);
        let small = q.cut_left(64.0);
        let mut keys = vec![(i.key.as_str(), c.accent)];
        if !i.line.is_empty() {
            keys.push((i.line, c.good));
        }
        let top = peak(st, &keys.iter().map(|k| k.0).collect::<Vec<_>>(), i.least);
        graph(ui, small, &keys, top, (1, 1));
        q.cut_left(11.0);
        let lines = 2 + !i.about.is_empty() as usize;
        let mut t = q.center(q.w, 19.0 + (lines - 1) as f32 * 15.0);
        ui.text(&i.name, t.cut_top(19.0), 13.5, 600, c.text);
        if !i.about.is_empty() {
            ui.text(&i.about, t.cut_top(15.0), 11.0, 400, c.dim);
        }
        ui.text(&i.now, t.cut_top(15.0), 11.0, 400, c.dim);
    }
}

fn heading(ui: &Ui, a: &mut Rect, name: &str, model: &str) {
    let r = a.cut_top(36.0);
    let w = ui.p.measure(name, 24.0, 600) + 16.0;
    ui.text(name, r, 24.0, 600, ui.c.text);
    ui.right(model, rect(r.x + w, r.y + 4.0, r.w - w, r.h - 4.0), 13.5, 400, ui.c.dim);
}
type Fact = (&'static str, String);
/// Large numbers that move on the left, small ones that stay on the right.
fn facts(ui: &Ui, mut a: Rect, large: &[Fact], small: &[Fact]) {
    let c = ui.c;
    a.cut_top(14.0);
    // An address of the new kind is long.
    let long = small.iter().any(|f| f.1.chars().count() > 24);
    let right = a.cut_right(a.w * if long { 0.6 } else { 0.44 });
    let names = small.iter().map(|f| ui.p.measure(f.0, 11.5, 400)).fold(0.0, f32::max) + 16.0;
    a.cut_right(12.0);
    for (row, y) in large.chunks(3).zip(0..) {
        for ((name, v), r) in row.iter().zip(rect(a.x, a.y + y as f32 * 48.0, a.w, 44.0).columns(if long { 2 } else { 3 }, 6.0)) {
            ui.text(name, rect(r.x, r.y, r.w, 16.0), 11.5, 400, c.dim);
            ui.text(v, rect(r.x, r.y + 16.0, r.w, 25.0), if v.chars().count() > 9 { 14.5 } else { 18.0 }, 600, c.text);
        }
    }
    let step = (right.h / small.len().max(1) as f32).min(20.0);
    for ((name, v), y) in small.iter().zip(0..) {
        let r = rect(right.x, right.y + y as f32 * step, right.w, step);
        ui.text(name, rect(r.x, r.y, names, r.h), 11.5, 400, c.dim);
        ui.text(v, rect(r.x + names, r.y, r.w - names, r.h), 11.5, 600, c.text);
    }
}
/// Only what is known.
fn known(all: Vec<(&'static str, Option<String>)>) -> Vec<Fact> {
    all.into_iter().filter_map(|(n, v)| Some((n, v?))).collect()
}

fn cpu(ui: &mut Ui, mut a: Rect, d: &Detail) {
    let x = &d.cpu;
    heading(ui, &mut a, "CPU", &x.name);
    caption(ui, &mut a, tr("Load over 60 seconds, each logical processor"), &percent(1.0));
    let area = a.cut_top(a.h - 178.0);
    let n = x.each.len().max(1);
    let cols = match n {
        1..=4 => n.min(2),
        5..=16 => 4,
        17..=64 => 8,
        _ => 16,
    };
    let rows = n.div_ceil(cols);
    let gap = 5.0;
    let h = (area.h - gap * (rows - 1) as f32) / rows as f32;
    for i in 0..n {
        let r = rect(area.x, area.y + (i / cols) as f32 * (h + gap), area.w, h).columns(cols, gap)[i % cols];
        let col = ui.c.accent;
        graph(ui, r, &[(&format!("cpu:{i}"), col)], 1.0, (4, 3));
    }
    let large = known(vec![
        (tr("Load"), Some(percent(x.load))),
        (tr("Speed"), x.mhz.map(ghz)),
        (tr("Up time"), Some(uptime(x.uptime))),
        (tr("Processes"), Some(x.processes.to_string())),
        (tr("Threads"), Some(x.threads.to_string())),
        (tr("Handles"), Some(x.handles.to_string())),
    ]);
    let cache = |i: usize| (x.cache[i] > 0).then(|| bytes(x.cache[i]));
    let count = |n: u32| (n > 0).then(|| n.to_string());
    let small = known(vec![
        (tr("Base speed"), x.base_mhz.map(ghz)),
        (tr("Sockets"), count(x.sockets)),
        (tr("Cores"), count(x.cores)),
        (tr("Logical processors"), Some(x.each.len().to_string())),
        (tr("Virtualization"), x.virtualization.map(|v| if v { tr("On") } else { tr("Off") }.to_string())),
        (tr("L1 cache"), cache(0)),
        (tr("L2 cache"), cache(1)),
        (tr("L3 cache"), cache(2)),
    ]);
    facts(ui, a, &large, &small);
}

fn memory(ui: &mut Ui, mut a: Rect, d: &Detail) {
    let (m, c) = (&d.memory, ui.c);
    heading(ui, &mut a, tr("Memory"), &bytes(m.total));
    caption(ui, &mut a, tr("In use over 60 seconds"), &bytes(m.total));
    let g = a.cut_top(a.h - 212.0);
    graph(ui, g, &[("memory", c.accent)], 1.0, (6, 4));
    a.cut_top(8.0);
    caption(ui, &mut a, tr("In use, cached, free"), "");
    let bar = a.cut_top(14.0);
    ui.p.fill(bar, 7.0, c.track);
    let share = |v: u64| bar.w * (v as f32 / m.total.max(1) as f32).min(1.0);
    ui.p.fill(rect(bar.x, bar.y, share(m.used + m.cached), bar.h), 7.0, c.accent.alpha(0.35));
    ui.p.fill(rect(bar.x, bar.y, share(m.used), bar.h), 7.0, c.accent);
    let large = [(tr("In use"), bytes(m.used)), (tr("Available"), bytes(m.total - m.used)), (tr("Cached"), bytes(m.cached))];
    let small = known(vec![
        (tr("Speed"), m.modules.and_then(|x| x.speed).map(|s| format!("{s} MT/s"))),
        (tr("Slots used"), m.modules.map(|x| format!("{} / {}", x.used, x.slots))),
        (tr("Committed"), Some(format!("{} / {}", bytes(m.committed), bytes(m.commit_limit)))),
        (tr("Reserved for hardware"), m.reserved.map(bytes)),
        (tr("Paged pool"), Some(bytes(m.paged))),
        (tr("Non-paged pool"), Some(bytes(m.nonpaged))),
    ]);
    facts(ui, a, &large, &small);
}

fn disk(ui: &mut Ui, mut a: Rect, x: &Drive) {
    let (st, c) = (ui.st, ui.c);
    heading(ui, &mut a, &disk_name(x), &x.model);
    caption(ui, &mut a, tr("Active time over 60 seconds"), &percent(1.0));
    let room = a.h - 162.0;
    let g = a.cut_top(room * 0.6 - 14.0);
    graph(ui, g, &[(&format!("disk:{}", x.number), c.accent)], 1.0, (6, 4));
    a.cut_top(8.0);
    let (read, write) = (format!("disk:{}:read", x.number), format!("disk:{}:write", x.number));
    let top = peak(st, &[&read, &write], LEAST_DISK);
    legend(ui, a, tr("Read and written over 60 seconds"), &[(tr("Reads"), c.accent), (tr("Writes"), c.good)]);
    caption(ui, &mut a, tr("Read and written over 60 seconds"), &speed(top as f64));
    let g = a.cut_top(room * 0.4 - 14.0);
    graph(ui, g, &[(&read, c.accent), (&write, c.good)], top, (6, 2));
    let large = known(vec![
        (tr("Active time"), Some(percent(x.busy))),
        (tr("Response time"), x.response.map(|r| format!("{r:.1} ms"))),
        (tr("Reads"), Some(speed(x.read))),
        (tr("Writes"), Some(speed(x.write))),
    ]);
    let free: Vec<_> = st.stats.disks.iter().filter(|d| x.letters.contains(d.letter)).collect();
    let small = known(vec![
        (tr("Capacity"), x.capacity.map(bytes)),
        (tr("Free"), (!free.is_empty()).then(|| bytes(free.iter().map(|d| d.free).sum()))),
        (tr("Volumes"), Some(x.letters.clone())),
        (tr("Type"), Some(x.kind.clone()).filter(|k| !k.is_empty())),
    ]);
    facts(ui, a, &large, &small);
}

fn net(ui: &mut Ui, mut a: Rect, x: &Link) {
    let c = ui.c;
    heading(ui, &mut a, if x.wireless { "Wi-Fi" } else { "Ethernet" }, &x.adapter);
    let top = peak(ui.st, &["net:down", "net:up"], LEAST_NET);
    legend(ui, a, tr("Throughput over 60 seconds"), &[(tr("Receives"), c.accent), (tr("Sends"), c.good)]);
    caption(ui, &mut a, tr("Throughput over 60 seconds"), &bits(top as f64));
    let g = a.cut_top(a.h - 140.0);
    graph(ui, g, &[("net:down", c.accent), ("net:up", c.good)], top, (6, 4));
    let large = [(tr("Receives"), bits(x.down)), (tr("Sends"), bits(x.up))];
    let small =
        known(vec![(tr("Connection"), Some(x.name.clone())), (tr("Link speed"), x.speed.map(|s| bits(s as f64 / 8.0))), (tr("IPv4 address"), x.v4.clone()), (tr("IPv6 address"), x.v6.clone())]);
    facts(ui, a, &large, &small);
}

fn gpu(ui: &mut Ui, mut a: Rect, i: usize, x: &Gpu) {
    let c = ui.c;
    heading(ui, &mut a, &format!("GPU {i}"), &x.name);
    let below = 128.0;
    let memory: Vec<_> =
        [("dedicated", tr("Dedicated memory"), x.dedicated_used, x.dedicated), ("shared", tr("Shared memory"), x.shared_used, x.shared)].into_iter().filter(|m| m.2.is_some()).collect();
    let bottom = memory.len() as f32 * 66.0;
    let area = a.cut_top(a.h - below - bottom);
    let four = &x.engines[..x.engines.len().min(4)];
    let rows = four.len().div_ceil(2).max(1);
    for (n, (what, v)) in four.iter().enumerate() {
        let mut r = rect(area.x, area.y + (n / 2) as f32 * area.h / rows as f32, area.w, area.h / rows as f32 - 4.0).columns(2, 10.0)[n % 2];
        caption(ui, &mut r, what, &percent(*v));
        graph(ui, r, &[(&format!("gpu:{i}:{what}"), c.accent)], 1.0, (6, 4));
    }
    if four.is_empty() {
        ui.center(tr("Windows does not measure this one"), area, 13.0, 400, c.faint);
    }
    for (k, name, used, of) in &memory {
        let mut r = a.cut_top(66.0);
        caption(ui, &mut r, name, &format!("{} / {}", bytes(used.unwrap_or(0)), bytes(*of)));
        graph(ui, rect(r.x, r.y, r.w, r.h - 6.0), &[(&format!("gpu:{i}:{k}"), c.accent)], 1.0, (6, 2));
    }
    let of = |used: Option<u64>, all: u64| used.map(|u| format!("{} / {}", bytes(u), bytes(all)));
    let large = known(vec![(tr("Load"), x.load.map(percent)), (tr("Temperature"), x.temperature.map(degrees))]);
    let small = known(vec![(tr("Dedicated memory"), of(x.dedicated_used, x.dedicated)), (tr("Shared memory"), of(x.shared_used, x.shared)), (tr("Driver version"), x.driver.clone())]);
    facts(ui, a, &large, &small);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn detail() -> Detail {
        let mut d = Detail::default();
        d.cpu.each = vec![0.5, 1.0];
        d.gpus = vec![Gpu { name: "Built in".into(), load: Some(0.2), ..Default::default() }, Gpu { load: Some(0.5), temperature: Some(41.4), ..Default::default() }];
        d
    }
    #[test]
    fn a_scale_has_round_ends() {
        let net = |mbps: f32| bits(round_up(mbps * 125_000.0, LEAST_NET) as f64);
        assert_eq!([net(0.0), net(0.09), net(0.4), net(60.3), net(940.0), net(1000.1)], ["100 Kbps", "100 Kbps", "500 Kbps", "100 Mbps", "1 Gbps", "2 Gbps"]);
        let disk = |mb: f32| bytes(round_up(mb * 1024.0 * 1024.0, LEAST_DISK) as u64);
        assert_eq!([disk(0.0), disk(0.7), disk(1.2), disk(7.0), disk(600.0), disk(3500.0)], ["100 KB", "1.0 MB", "2.0 MB", "10.0 MB", "1.0 GB", "5.0 GB"]);
    }
    #[test]
    fn a_line_is_not_drawn_across_a_gap() {
        let n = f32::NAN;
        assert_eq!(parts([n, 1.0, 2.0, n, n, 3.0].into_iter()), [(1, vec![1.0, 2.0]), (5, vec![3.0])]);
        assert!(parts([n, n].into_iter()).is_empty());
    }
    #[test]
    fn names_of_cards_are_short() {
        assert_eq!([model("NVIDIA Example 10"), model("AMD Example(TM) 20"), model("Maker(R) Built-in")], ["Example 10", "Example 20", "Maker Built-in"]);
    }
    #[test]
    fn a_temperature_is_only_shown_where_there_is_one() {
        let v = items(&detail());
        assert_eq!(v.iter().map(|i| i.what).collect::<Vec<_>>(), [Perf::Cpu, Perf::Memory, Perf::Gpu(0), Perf::Gpu(1)]);
        assert_eq!((v[2].now.as_str(), v[3].now.as_str()), ("20%", "50% (41 °C)"));
    }
    #[test]
    fn a_letter_leads_to_its_drive() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let mut d = detail();
        d.drives = vec![Drive { number: 0, letters: "D:".into(), ..Default::default() }, Drive { number: 1, letters: "C: E:".into(), ..Default::default() }];
        st.chosen = Perf::Volume('C');
        assert_eq!(chosen(&st, &d), Perf::Disk(1));
        st.chosen = Perf::Volume('X');
        assert_eq!(chosen(&st, &d), Perf::Cpu);
    }
    #[test]
    fn amounts_in_words() {
        assert_eq!([bits(1_225_000.0), bits(37_500.0), bits(125_000_000.0)], ["9.8 Mbps", "300 Kbps", "1 Gbps"]);
        assert_eq!(uptime(2 * 86400 + 6 * 3600 + 53 * 60 + 58), "2:06:53:58");
    }
}
