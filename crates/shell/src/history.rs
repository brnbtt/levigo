//! The last minute of everything the performance panel shows. It is kept all the time, so the panel opens with it.
use smooth_platform::perf::Detail;
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// A minute, one place for each second. What nobody measured in a second is `NAN` there.
pub const KEPT: usize = 60;
/// After more than this something was missed: the computer slept, or had no time for us.
const LATE: Duration = Duration::from_millis(2500);

pub type Traces = HashMap<String, VecDeque<f32>>;

pub fn lock(h: &Mutex<History>) -> MutexGuard<'_, History> {
    h.lock().unwrap_or_else(|e| e.into_inner())
}
#[derive(Clone, Default)]
pub struct History {
    pub now: Option<Box<Detail>>,
    pub traces: Traces,
    last: Option<Instant>,
}
impl History {
    pub fn add(&mut self, d: Detail, at: Instant) {
        // The cards have other numbers now, so their lines would be those of others.
        let names = |d: &Detail| d.gpus.iter().map(|g| g.name.clone()).collect::<Vec<_>>();
        if self.now.as_ref().is_some_and(|n| names(n) != names(&d)) {
            self.traces.retain(|k, _| !k.starts_with("gpu:"));
        }
        let missed = self.last.map(|l| at.saturating_duration_since(l)).filter(|t| *t > LATE).map_or(0, |t| (t.as_secs_f32().round() as usize - 1).min(KEPT));
        for t in self.traces.values_mut() {
            t.extend(std::iter::repeat_n(f32::NAN, missed + 1));
        }
        let mut put = |k: String, v: f32| match self.traces.get_mut(&k) {
            Some(t) => drop(t.back_mut().map(|x| *x = v)),
            None => drop(self.traces.insert(k, [v].into())),
        };
        put("cpu".into(), d.cpu.load);
        for (i, v) in d.cpu.each.iter().enumerate() {
            put(format!("cpu:{i}"), *v);
        }
        put("memory".into(), d.memory.used as f32 / d.memory.total.max(1) as f32);
        for x in &d.drives {
            put(format!("disk:{}", x.number), x.busy);
            put(format!("disk:{}:read", x.number), x.read as f32);
            put(format!("disk:{}:write", x.number), x.write as f32);
        }
        if let Some(n) = &d.net {
            put("net:down".into(), n.down as f32);
            put("net:up".into(), n.up as f32);
        }
        for (i, g) in d.gpus.iter().enumerate() {
            if let Some(v) = g.load {
                put(format!("gpu:{i}"), v);
            }
            for (what, v) in &g.engines {
                put(format!("gpu:{i}:{what}"), *v);
            }
            for (k, used, of) in [("dedicated", g.dedicated_used, g.dedicated), ("shared", g.shared_used, g.shared)] {
                if let Some(u) = used {
                    put(format!("gpu:{i}:{k}"), u as f32 / of.max(1) as f32);
                }
            }
        }
        for t in self.traces.values_mut() {
            t.drain(..t.len().saturating_sub(KEPT));
        }
        // A drive that was taken out a minute ago.
        self.traces.retain(|_, t| t.iter().any(|v| !v.is_nan()));
        (self.now, self.last) = (Some(Box::new(d)), Some(at));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_platform::perf::{Drive, Gpu, Link};
    fn detail(load: f32) -> Detail {
        let mut d = Detail::default();
        (d.cpu.load, d.cpu.each) = (load, vec![0.5, 1.0]);
        d.gpus = vec![Gpu { name: "Built in".into(), load: None, ..Default::default() }, Gpu { load: Some(0.5), ..Default::default() }];
        d
    }
    #[test]
    fn a_minute_is_kept_and_no_more() {
        let (mut h, t) = (History::default(), Instant::now());
        for i in 0..KEPT + 5 {
            h.add(detail(i as f32 / 100.0), t + Duration::from_secs(i as u64));
        }
        assert_eq!((h.traces["cpu"].len(), h.traces["cpu"][0], h.traces["cpu"][KEPT - 1]), (KEPT, 0.05, 0.64));
        assert_eq!(h.traces["gpu:1"].back(), Some(&0.5));
        assert!(!h.traces.contains_key("net:down") && !h.traces.contains_key("gpu:0"), "what cannot be read has no line");
    }
    #[test]
    fn time_nobody_measured_is_missing() {
        let (mut h, t) = (History::default(), Instant::now());
        let at = |ms| t + Duration::from_millis(ms);
        h.add(detail(0.1), at(0));
        // A little late is not a gap.
        h.add(detail(0.2), at(1700));
        h.add(detail(0.3), at(6700));
        let v = &h.traces["cpu"];
        assert_eq!((v.len(), v[1], v[6]), (7, 0.2, 0.3));
        assert!((2..6).all(|i| v[i].is_nan()), "{v:?}");
        // After a night there is nothing left of the evening.
        h.add(detail(0.4), at(30_000_000));
        assert_eq!(h.traces["cpu"].iter().filter(|v| !v.is_nan()).collect::<Vec<_>>(), [&0.4]);
    }
    #[test]
    fn what_comes_and_goes_stays_in_its_place() {
        let (mut h, t) = (History::default(), Instant::now());
        for i in 0..100 {
            let mut d = detail(0.1);
            if i < 10 {
                d.drives = vec![Drive { number: 7, busy: 0.7, ..Default::default() }];
            }
            if i % 2 == 0 {
                d.net = Some(Link { down: 5.0, ..Default::default() });
            }
            h.add(d, t + Duration::from_secs(i));
            if i == 20 {
                let v = &h.traces["disk:7"];
                assert_eq!((v[v.len() - 12], v[v.len() - 11].is_nan()), (0.7, true));
            }
        }
        assert!(!h.traces.contains_key("disk:7"));
        assert_eq!(h.traces["net:down"].iter().filter(|v| v.is_nan()).count(), KEPT / 2);
    }
}
