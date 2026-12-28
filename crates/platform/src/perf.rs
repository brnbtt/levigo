//! What Task Manager shows on its Performance page. A `Sampler` holds the counters of Windows open and is asked once a second for as
//! long as the program runs; one look takes about a millisecond. What cannot be read is `None`, never a guess.
use crate::stats::{ask, busy, drive, fixed};
use crate::util::text;
use std::collections::{BTreeMap, HashMap};
use std::ffi::c_void;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Networking::WinSock::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::Performance::*;
use windows::Win32::System::Power::{CallNtPowerInformation, ProcessorInformation};
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cpu {
    pub name: String,
    /// 0–1, all together and each logical processor.
    pub load: f32,
    pub each: Vec<f32>,
    pub mhz: Option<u32>,
    pub base_mhz: Option<u32>,
    pub sockets: u32,
    pub cores: u32,
    /// Bytes.
    pub cache: [u64; 3],
    pub virtualization: Option<bool>,
    pub processes: u32,
    pub threads: u32,
    pub handles: u32,
    /// Seconds.
    pub uptime: u64,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory {
    pub used: u64,
    pub total: u64,
    pub committed: u64,
    pub commit_limit: u64,
    pub cached: u64,
    pub paged: u64,
    pub nonpaged: u64,
    pub modules: Option<Modules>,
    /// Installed, but not for Windows to use.
    pub reserved: Option<u64>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Modules {
    /// Transfers per microsecond.
    pub speed: Option<u32>,
    pub used: u32,
    pub slots: u32,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drive {
    pub number: u32,
    pub letters: String,
    pub model: String,
    /// `SSD (NVMe)`.
    pub kind: String,
    pub busy: f32,
    /// Bytes per second.
    pub read: f64,
    pub write: f64,
    /// Milliseconds for one request, if there were any.
    pub response: Option<f32>,
    pub capacity: Option<u64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Link {
    pub name: String,
    pub adapter: String,
    pub wireless: bool,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
    /// Bits per second.
    pub speed: Option<u64>,
    pub v4: Option<String>,
    pub v6: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gpu {
    pub name: String,
    pub load: Option<f32>,
    /// `3D`, `Copy`, `Video Decode`…
    pub engines: Vec<(String, f32)>,
    pub dedicated: u64,
    pub dedicated_used: Option<u64>,
    pub shared: u64,
    pub shared_used: Option<u64>,
    /// Degrees Celsius.
    pub temperature: Option<f32>,
    pub driver: Option<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Detail {
    pub cpu: Cpu,
    pub memory: Memory,
    pub drives: Vec<Drive>,
    pub net: Option<Link>,
    pub gpus: Vec<Gpu>,
}

/// One reading of a drive.
#[derive(Clone, Copy, Default)]
struct Work {
    idle: i64,
    clock: i64,
    read: i64,
    written: i64,
    time: i64,
    count: u64,
}

pub struct Sampler {
    /// What does not change.
    cpu: Cpu,
    modules: Option<Modules>,
    reserved: Option<u64>,
    gpus: Vec<Card>,
    /// Tells when there are other graphics cards or drivers.
    factory: Option<IDXGIFactory1>,
    drives: Vec<Drive>,
    speed: Option<Counter>,
    work_of_cards: Option<Counter>,
    /// The last answer, and whether the next look may leave it at that.
    engines: Option<Engines>,
    rested: bool,
    looked: Instant,
    /// Of which interface, since when, and what they are.
    addresses: Option<(u32, Instant, Addresses)>,
    each: Vec<(i64, i64)>,
    work: HashMap<u32, Work>,
    traffic: Option<(u32, u64, u64, Instant)>,
}

impl Default for Sampler {
    fn default() -> Self {
        Self::new()
    }
}
impl Sampler {
    pub fn new() -> Sampler {
        let mut s = Sampler {
            cpu: processor(),
            modules: firmware().and_then(|b| modules(&b)),
            reserved: None,
            gpus: vec![],
            factory: None,
            drives: vec![],
            speed: Counter::open(SPEED),
            work_of_cards: None,
            engines: None,
            rested: false,
            looked: Instant::now(),
            addresses: None,
            each: processor_times(),
            work: HashMap::new(),
            traffic: None,
        };
        let mut kb = 0;
        if unsafe { GetPhysicallyInstalledSystemMemory(&mut kb) }.is_ok() {
            s.reserved = (kb * 1024).checked_sub(memory_status().ullTotalPhys);
        }
        s.graphics_again();
        s.drives_again(lettered());
        s.traffic = interface().map(|r| (r.InterfaceIndex, r.InOctets, r.OutOctets, Instant::now()));
        s
    }

    fn graphics_again(&mut self) {
        self.factory = unsafe { CreateDXGIFactory1() }.ok();
        self.gpus = adapters().into_iter().map(Card::new).collect();
        (self.work_of_cards, self.engines, self.rested) = (Counter::open(ENGINES), None, true);
    }
    fn drives_again(&mut self, all: BTreeMap<u32, String>) {
        self.drives = drives(all);
        self.work = self.drives.iter().filter_map(|d| Some((d.number, work(d.number)?))).collect();
    }
    /// Things are plugged in and out.
    fn look_around(&mut self) {
        if self.looked.elapsed() < Duration::from_secs(5) {
            return;
        }
        self.looked = Instant::now();
        // Right after signing in Windows does not know the cards yet, or not what they do, and what was opened then never learns of it.
        let blind = self.gpus.is_empty() || self.engines.as_ref().is_none_or(|e| e.is_empty());
        if blind || self.factory.as_ref().is_none_or(|f| !unsafe { f.IsCurrent() }.as_bool()) {
            self.graphics_again();
        }
        let now = lettered();
        if !now.iter().map(|(n, l)| (*n, l.as_str())).eq(self.drives.iter().map(|d| (d.number, d.letters.as_str()))) {
            self.drives_again(now);
        }
    }
    /// Forget what was counted so far: after a pause the next look would tell the average of all of it.
    pub fn restart(&mut self) {
        for c in [&self.speed, &self.work_of_cards].into_iter().flatten() {
            c.look();
        }
        (self.engines, self.rested) = (None, true);
        self.each = processor_times();
        self.work = self.drives.iter().filter_map(|d| Some((d.number, work(d.number)?))).collect();
        self.traffic = interface().map(|r| (r.InterfaceIndex, r.InOctets, r.OutOctets, Instant::now()));
    }

    /// `close`: somebody is looking. Otherwise the engines of the graphics cards are asked every other time, and tell the average of both.
    pub fn sample(&mut self, close: bool) -> Detail {
        self.look_around();
        let speed = self.speed.as_ref().and_then(|c| one(c.look()));
        if close || self.rested {
            self.engines = self.work_of_cards.as_ref().and_then(|c| engines(c.look()));
        }
        self.rested = !self.rested;
        Detail { cpu: self.processor(speed), memory: self.memory(), drives: self.disks(), net: self.net(), gpus: self.gpus.iter().map(|g| g.sample(self.engines.as_ref())).collect() }
    }

    fn processor(&mut self, speed: Option<f64>) -> Cpu {
        let now = processor_times();
        let each: Vec<f32> = if now.len() == self.each.len() { self.each.iter().zip(&now).map(|(a, b)| busy(*a, *b)).collect() } else { vec![0.0; now.len()] };
        self.each = now;
        let mut p = PERFORMANCE_INFORMATION::default();
        let _ = unsafe { GetPerformanceInfo(&mut p, size_of::<PERFORMANCE_INFORMATION>() as u32) };
        Cpu {
            load: each.iter().sum::<f32>() / each.len().max(1) as f32,
            each,
            mhz: self.cpu.base_mhz.zip(speed).map(|(base, v)| (base as f64 * v / 100.0).round() as u32),
            processes: p.ProcessCount,
            threads: p.ThreadCount,
            handles: p.HandleCount,
            uptime: unsafe { GetTickCount64() } / 1000,
            ..self.cpu.clone()
        }
    }

    fn memory(&self) -> Memory {
        let m = memory_status();
        let mut p = PERFORMANCE_INFORMATION::default();
        let _ = unsafe { GetPerformanceInfo(&mut p, size_of::<PERFORMANCE_INFORMATION>() as u32) };
        let pages = |n: usize| (n * p.PageSize) as u64;
        Memory {
            used: m.ullTotalPhys - m.ullAvailPhys,
            total: m.ullTotalPhys,
            committed: pages(p.CommitTotal),
            commit_limit: pages(p.CommitLimit),
            cached: pages(p.SystemCache),
            paged: pages(p.KernelPaged),
            nonpaged: pages(p.KernelNonpaged),
            modules: self.modules,
            reserved: self.reserved,
        }
    }

    fn disks(&mut self) -> Vec<Drive> {
        let mut out = self.drives.clone();
        for d in &mut out {
            let Some(now) = work(d.number) else { continue };
            if let Some(was) = self.work.insert(d.number, now) {
                rates(d, was, now);
            }
        }
        out
    }

    fn net(&mut self) -> Option<Link> {
        let r = interface()?;
        let now = Instant::now();
        let was = self.traffic.replace((r.InterfaceIndex, r.InOctets, r.OutOctets, now)).filter(|w| w.0 == r.InterfaceIndex);
        let per = |a: u64, b: u64, at: Instant| b.saturating_sub(a) as f64 / (now - at).as_secs_f64().max(0.001);
        // They hardly ever change, and take longer than everything else.
        if self.addresses.as_ref().is_none_or(|a| a.0 != r.InterfaceIndex || a.1.elapsed().as_secs() >= 20) {
            self.addresses = Some((r.InterfaceIndex, Instant::now(), addresses(r.InterfaceIndex)));
        }
        let (v4, v6) = self.addresses.as_ref().map(|a| a.2.clone()).unwrap_or_default();
        Some(Link {
            name: text(&r.Alias),
            adapter: text(&r.Description),
            // IF_TYPE_IEEE80211
            wireless: r.Type == 71,
            down: was.map_or(0.0, |w| per(w.1, r.InOctets, w.3)),
            up: was.map_or(0.0, |w| per(w.2, r.OutOctets, w.3)),
            speed: Some(r.ReceiveLinkSpeed).filter(|s| *s > 0 && *s != u64::MAX),
            v4,
            v6,
        })
    }
}

/// A graphics card, and of each part of its memory whether it is that of the computer.
struct Card {
    luid: LUID,
    gpu: Gpu,
    shared: Vec<bool>,
}
impl Card {
    fn new((luid, gpu): (LUID, Gpu)) -> Card {
        let parts = statistics(luid, D3DKMT_QUERYSTATISTICS_ADAPTER, 0).map_or(0, |r| unsafe { r.AdapterInformation.NbSegments.min(64) });
        let shared = (0..parts).map(|p| statistics(luid, D3DKMT_QUERYSTATISTICS_SEGMENT, p).is_some_and(|r| unsafe { r.SegmentInformation.Aperture } != 0)).collect();
        Card { luid, gpu, shared }
    }
    fn sample(&self, engines: Option<&Engines>) -> Gpu {
        let mut g = self.gpu.clone();
        if let Some(e) = engines {
            (g.load, g.engines) = work_of(e, number(self.luid));
        }
        if !self.shared.is_empty() {
            let (mut own, mut shared) = (0, 0);
            for (p, s) in self.shared.iter().enumerate() {
                let used = statistics(self.luid, D3DKMT_QUERYSTATISTICS_SEGMENT, p as u32).map_or(0, |r| unsafe { r.SegmentInformation.BytesResident });
                *if *s { &mut shared } else { &mut own } += used;
            }
            (g.dedicated_used, g.shared_used) = (Some(own), Some(shared));
        }
        g.temperature = temperature(self.luid);
        g
    }
}
/// What the part of Windows that hands out memory of graphics cards has counted: at once, unlike the counters of Windows. For the engines it is
/// the other way round, as the driver is asked for clocks and voltages with each of them.
fn statistics(luid: LUID, what: D3DKMT_QUERYSTATISTICS_TYPE, of: u32) -> Option<D3DKMT_QUERYSTATISTICS_RESULT> {
    let mut q = D3DKMT_QUERYSTATISTICS { Type: what, AdapterLuid: luid, ..Default::default() };
    // In the same place for every type.
    q.Anonymous.QueryNode.NodeId = of;
    unsafe { D3DKMTQueryStatistics(&q) }.is_ok().then_some(q.QueryResult)
}
fn memory_status() -> MEMORYSTATUSEX {
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    let _ = unsafe { GlobalMemoryStatusEx(&mut m) };
    m
}

// The processor.

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct ProcessorTimes {
    idle: i64,
    /// With the idle time in it.
    kernel: i64,
    user: i64,
    dpc: i64,
    interrupt: i64,
    interrupts: u32,
}
#[link(name = "ntdll", kind = "raw-dylib")]
extern "system" {
    fn NtQuerySystemInformation(class: u32, out: *mut c_void, len: u32, got: *mut u32) -> i32;
}
/// Idle time and clock of each logical processor.
fn processor_times() -> Vec<(i64, i64)> {
    const PROCESSOR_PERFORMANCE: u32 = 8;
    let mut b = [ProcessorTimes::default(); 256];
    let mut got = 0;
    let r = unsafe { NtQuerySystemInformation(PROCESSOR_PERFORMANCE, b.as_mut_ptr() as _, size_of_val(&b) as u32, &mut got) };
    if r < 0 {
        return vec![];
    }
    b[..(got as usize / size_of::<ProcessorTimes>()).min(b.len())].iter().map(|t| (t.idle, t.kernel + t.user)).collect()
}
#[allow(non_upper_case_globals)]
fn processor() -> Cpu {
    const KEY: &str = r"HARDWARE\DESCRIPTION\System\CentralProcessor\0";
    let mut c = Cpu {
        name: crate::util::reg_text(HKEY_LOCAL_MACHINE, KEY, "ProcessorNameString").unwrap_or_default().trim().to_string(),
        base_mhz: base_mhz().or_else(|| crate::util::reg_u32(HKEY_LOCAL_MACHINE, KEY, "~MHz")),
        virtualization: virtualization(),
        ..Default::default()
    };
    unsafe {
        let mut len = 0;
        let _ = GetLogicalProcessorInformation(None, &mut len);
        let mut v = vec![SYSTEM_LOGICAL_PROCESSOR_INFORMATION::default(); len as usize / size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>()];
        if !v.is_empty() && GetLogicalProcessorInformation(Some(v.as_mut_ptr()), &mut len).is_ok() {
            for i in &v {
                match i.Relationship {
                    RelationProcessorCore => c.cores += 1,
                    RelationProcessorPackage => c.sockets += 1,
                    RelationCache => {
                        let k = i.Anonymous.Cache;
                        if let Some(sum) = c.cache.get_mut((k.Level as usize).wrapping_sub(1)) {
                            *sum += k.Size as u64;
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    c
}
fn base_mhz() -> Option<u32> {
    // PROCESSOR_POWER_INFORMATION: number, MaxMhz, CurrentMhz, MhzLimit and two more.
    let mut b = [[0u32; 6]; 256];
    let r = unsafe { CallNtPowerInformation(ProcessorInformation, None, 0, Some(b.as_mut_ptr() as _), size_of_val(&b) as u32) };
    (r.is_ok() && b[0][1] > 0).then_some(b[0][1])
}
fn virtualization() -> Option<bool> {
    // Under a hypervisor of its own, Windows no longer sees the switch in the firmware, but it must be on.
    #[cfg(target_arch = "x86_64")]
    if std::arch::x86_64::__cpuid(1).ecx >> 31 == 1 {
        return Some(true);
    }
    Some(unsafe { IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED) }.as_bool())
}

// The memory.

fn firmware() -> Option<Vec<u8>> {
    unsafe {
        let from = FIRMWARE_TABLE_PROVIDER(u32::from_be_bytes(*b"RSMB"));
        let n = GetSystemFirmwareTable(from, 0, None);
        let mut b = vec![0; n as usize];
        (n > 0 && GetSystemFirmwareTable(from, 0, Some(&mut b)) == n).then_some(b)
    }
}
/// The memory modules in the tables of the firmware (SMBIOS, type 17).
fn modules(raw: &[u8]) -> Option<Modules> {
    let mut b = raw.get(8..)?;
    let mut m = Modules::default();
    while b.len() >= 4 {
        let len = b[1] as usize;
        if len < 4 || len > b.len() {
            break;
        }
        let word = |at: usize| (at + 2 <= len).then(|| u16::from_le_bytes([b[at], b[at + 1]]));
        if b[0] == 17 {
            m.slots += 1;
            if word(0x0C).is_some_and(|size| size != 0) {
                m.used += 1;
                // What it runs at, or else what it could.
                let speed = [word(0x20), word(0x15)].into_iter().flatten().find(|s| !matches!(s, 0 | 0xFFFF));
                m.speed = m.speed.max(speed.map(u32::from));
            }
        }
        // Texts follow, up to two zeros in a row.
        let Some(end) = b[len..].windows(2).position(|w| w == [0, 0]) else { break };
        b = &b[len + end + 2..];
    }
    (m.slots > 0).then_some(m)
}

// Drives.

/// The drives and the letters of each. This asks nothing of the drives themselves.
fn lettered() -> BTreeMap<u32, String> {
    let mut all: BTreeMap<u32, String> = BTreeMap::new();
    for l in fixed() {
        if let Some(n) = drive(l) {
            let s = all.entry(n).or_default();
            if !s.is_empty() {
                s.push(' ');
            }
            s.push(l);
            s.push(':');
        }
    }
    all
}
fn drives(all: BTreeMap<u32, String>) -> Vec<Drive> {
    all.into_iter()
        .map(|(number, letters)| {
            let (model, kind) = described(number);
            let capacity = ask::<DISK_GEOMETRY_EX>(&format!(r"\\.\PhysicalDrive{number}"), IOCTL_DISK_GET_DRIVE_GEOMETRY_EX).map(|g| g.DiskSize as u64);
            Drive { number, letters, model, kind, capacity, ..Default::default() }
        })
        .collect()
}
fn property(number: u32, id: STORAGE_PROPERTY_ID, out: &mut [u8]) -> Option<usize> {
    unsafe {
        let h = CreateFileW(&HSTRING::from(format!(r"\\.\PhysicalDrive{number}")), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
        let q = STORAGE_PROPERTY_QUERY { PropertyId: id, QueryType: PropertyStandardQuery, ..Default::default() };
        let mut n = 0;
        let done =
            DeviceIoControl(h, IOCTL_STORAGE_QUERY_PROPERTY, Some(&q as *const _ as _), size_of::<STORAGE_PROPERTY_QUERY>() as u32, Some(out.as_mut_ptr() as _), out.len() as u32, Some(&mut n), None);
        let _ = CloseHandle(h);
        done.ok().map(|_| n as usize)
    }
}
/// The model of a drive, and what sort it is.
#[allow(non_upper_case_globals)]
fn described(number: u32) -> (String, String) {
    let mut b = [0u8; 1024];
    let Some(n) = property(number, StorageDeviceProperty, &mut b) else { return Default::default() };
    let u = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
    let name = |at: u32| {
        let at = at as usize;
        let s = b[..n].get(at..).filter(|_| at > 0).unwrap_or_default();
        String::from_utf8_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())]).trim().to_string()
    };
    let bus = match STORAGE_BUS_TYPE(u(28) as i32) {
        BusTypeNvme => "NVMe",
        BusTypeSata | BusTypeAta => "SATA",
        BusTypeUsb => "USB",
        _ => "",
    };
    let mut p = [0u8; 16];
    let sort = match property(number, StorageDeviceSeekPenaltyProperty, &mut p) {
        Some(9..) if p[8] == 0 => "SSD",
        Some(9..) => "HDD",
        _ => "",
    };
    let kind = match (sort, bus) {
        ("", b) => b.to_string(),
        (s, "") => s.to_string(),
        (s, b) => format!("{s} ({b})"),
    };
    (name(u(16)), kind)
}
fn work(number: u32) -> Option<Work> {
    ask::<DISK_PERFORMANCE>(&format!(r"\\.\PhysicalDrive{number}"), IOCTL_DISK_PERFORMANCE).map(|p| Work {
        idle: p.IdleTime,
        clock: p.QueryTime,
        read: p.BytesRead,
        written: p.BytesWritten,
        time: p.ReadTime + p.WriteTime,
        count: p.ReadCount as u64 + p.WriteCount as u64,
    })
}
/// What a drive did between two readings. Its clock counts in steps of 100 ns.
fn rates(d: &mut Drive, was: Work, now: Work) {
    let secs = (now.clock - was.clock) as f64 / 1e7;
    if secs <= 0.0 {
        return;
    }
    d.busy = busy((was.idle, was.clock), (now.idle, now.clock));
    d.read = (now.read - was.read).max(0) as f64 / secs;
    d.write = (now.written - was.written).max(0) as f64 / secs;
    let n = now.count.saturating_sub(was.count);
    d.response = (n > 0).then(|| (now.time - was.time).max(0) as f32 / n as f32 / 1e4);
}

// The network.

/// The interface that leads to the internet.
fn interface() -> Option<MIB_IF_ROW2> {
    unsafe {
        let mut i = 0u32;
        if GetBestInterface(u32::from_le_bytes([1, 1, 1, 1]), &mut i) != 0 {
            return None;
        }
        let mut row = MIB_IF_ROW2 { InterfaceIndex: i, ..Default::default() };
        GetIfEntry2(&mut row).is_ok().then_some(row)
    }
}
type Addresses = (Option<String>, Option<String>);
fn addresses(index: u32) -> Addresses {
    let (mut v4, mut v6) = (None, None);
    unsafe {
        let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        let mut len = 32 * 1024;
        // Of whole numbers, so that the list in it is aligned.
        let mut b = vec![0u64; len as usize / 8];
        let mut r = GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, Some(b.as_mut_ptr() as _), &mut len);
        if r == ERROR_BUFFER_OVERFLOW.0 {
            b = vec![0; len as usize / 8 + 1];
            r = GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, Some(b.as_mut_ptr() as _), &mut len);
        }
        if r != 0 {
            return (None, None);
        }
        let mut a = b.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while let Some(x) = a.as_ref() {
            if x.Anonymous1.Anonymous.IfIndex == index || x.Ipv6IfIndex == index {
                let mut u = x.FirstUnicastAddress;
                while let Some(y) = u.as_ref() {
                    match y.Address.lpSockaddr.as_ref().map(|s| s.sa_family) {
                        Some(AF_INET) => {
                            let s = &*(y.Address.lpSockaddr as *const SOCKADDR_IN);
                            v4 = v4.or(Some(std::net::Ipv4Addr::from(s.sin_addr.S_un.S_addr.to_ne_bytes()).to_string()));
                        }
                        Some(AF_INET6) => {
                            let s = &*(y.Address.lpSockaddr as *const SOCKADDR_IN6);
                            v6 = v6.or(Some(std::net::Ipv6Addr::from(s.sin6_addr.u.Byte).to_string()));
                        }
                        _ => {}
                    }
                    u = y.Next;
                }
            }
            a = x.Next;
        }
    }
    (v4, v6)
}

// Graphics.

fn number(l: LUID) -> u64 {
    (l.HighPart as u32 as u64) << 32 | l.LowPart as u64
}
/// The graphics cards by their place in the computer, as in Task Manager: the built-in one comes first.
fn adapters() -> Vec<(LUID, Gpu)> {
    let mut out = vec![];
    unsafe {
        let Ok(f) = CreateDXGIFactory1::<IDXGIFactory1>() else { return out };
        let mut i = 0;
        while let Ok(a) = f.EnumAdapters1(i) {
            i += 1;
            let Ok(d) = a.GetDesc1() else { continue };
            if d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
                continue;
            }
            let driver = a.CheckInterfaceSupport(&IDXGIDevice::IID).ok().map(|v| format!("{}.{}.{}.{}", v >> 48 & 0xFFFF, v >> 32 & 0xFFFF, v >> 16 & 0xFFFF, v & 0xFFFF));
            out.push((d.AdapterLuid, Gpu { name: text(&d.Description), dedicated: d.DedicatedVideoMemory as u64, shared: d.SharedSystemMemory as u64, driver, ..Default::default() }));
        }
    }
    out.sort_by_key(|a| (query::<[u32; 3]>(a.0, 6).unwrap_or([u32::MAX; 3]), number(a.0)));
    out
}

#[repr(C)]
struct OpenFromLuid {
    luid: LUID,
    adapter: u32,
}
#[repr(C)]
struct QueryAdapter {
    adapter: u32,
    what: u32,
    data: *mut c_void,
    len: u32,
}
#[repr(C)]
#[derive(Default)]
struct AdapterPerformance {
    physical: u32,
    memory_frequency: u64,
    max_memory_frequency: u64,
    max_memory_frequency_oc: u64,
    memory_bandwidth: u64,
    pcie_bandwidth: u64,
    fan: u32,
    power: u32,
    /// Tenths of a degree.
    temperature: u32,
    power_state: u8,
}
#[link(name = "gdi32", kind = "raw-dylib")]
extern "system" {
    fn D3DKMTOpenAdapterFromLuid(a: *mut OpenFromLuid) -> i32;
    fn D3DKMTQueryAdapterInfo(a: *mut QueryAdapter) -> i32;
    fn D3DKMTCloseAdapter(a: *const u32) -> i32;
}
/// What the driver tells Windows, whoever made the card. Many built-in ones say nothing.
fn temperature(luid: LUID) -> Option<f32> {
    const PERFORMANCE: u32 = 62;
    query::<AdapterPerformance>(luid, PERFORMANCE).filter(|p| p.temperature > 0).map(|p| p.temperature as f32 / 10.0)
}
/// `T` must be what Windows fills in for `what`.
fn query<T: Default>(luid: LUID, what: u32) -> Option<T> {
    unsafe {
        let mut o = OpenFromLuid { luid, adapter: 0 };
        if D3DKMTOpenAdapterFromLuid(&mut o) < 0 {
            return None;
        }
        let mut out = T::default();
        let r = D3DKMTQueryAdapterInfo(&mut QueryAdapter { adapter: o.adapter, what, data: &mut out as *mut _ as _, len: size_of::<T>() as u32 });
        D3DKMTCloseAdapter(&o.adapter);
        (r >= 0).then_some(out)
    }
}

/// `pid_4_luid_0x00000000_0x0000F1A2_phys_0_eng_3_engtype_Copy`: the card, the engine and what it does.
fn engine(name: &str) -> Option<(u64, u32, &str)> {
    let (_, rest) = name.split_once("_eng_")?;
    let (n, what) = rest.split_once("_engtype_")?;
    Some((card(name)?, n.parse().ok()?, what))
}
fn card(name: &str) -> Option<u64> {
    let mut l = name.split_once("luid_0x")?.1.split("_0x");
    let (high, low) = (l.next()?, l.next()?.split('_').next()?);
    Some(u64::from_str_radix(high, 16).ok()? << 32 | u64::from_str_radix(low, 16).ok()?)
}
/// The names Task Manager uses: `VideoDecode` is `Video Decode`.
fn spaced(name: &str) -> String {
    let mut out = String::new();
    let mut before = ' ';
    for c in name.chars() {
        if c.is_uppercase() && before.is_lowercase() {
            out.push(' ');
        }
        out.push(c);
        before = c;
    }
    out
}
type Engines = BTreeMap<(u64, u32), (String, f64)>;
/// How busy a card is: like its busiest engine. Engines of one kind count as the busiest of them.
fn work_of(all: &Engines, id: u64) -> (Option<f32>, Vec<(String, f32)>) {
    let mut kinds: Vec<(String, f32)> = vec![];
    for ((_, _), (what, v)) in all.iter().filter(|e| e.0 .0 == id) {
        let v = (*v / 100.0).clamp(0.0, 1.0) as f32;
        match kinds.iter_mut().find(|k| k.0 == *what) {
            Some(k) => k.1 = k.1.max(v),
            None if what.is_empty() => {}
            None => kinds.push((what.clone(), v)),
        }
    }
    let load = kinds.iter().map(|k| k.1).reduce(f32::max);
    // The four that say something come first.
    let place = |k: &str| ["3D", "Copy", "Video Encode", "Video Decode"].iter().position(|x| *x == k).unwrap_or(9);
    kinds.sort_by(|a, b| place(&a.0).cmp(&place(&b.0)).then(a.0.cmp(&b.0)));
    (load, kinds)
}

// The counters of Windows.

struct Counter {
    query: PDH_HQUERY,
    counter: PDH_HCOUNTER,
}
/// Percent of the base speed of the processor.
const SPEED: PCWSTR = w!(r"\Processor Information(_Total)\% Processor Performance");
/// One for each engine of each program: the most expensive thing here, about half a millisecond.
const ENGINES: PCWSTR = w!(r"\GPU Engine(*)\Utilization Percentage");
impl Counter {
    fn open(path: PCWSTR) -> Option<Counter> {
        unsafe {
            let mut c = Counter { query: Default::default(), counter: Default::default() };
            if PdhOpenQueryW(None, 0, &mut c.query) != 0 || PdhAddEnglishCounterW(c.query, path, 0, &mut c.counter) != 0 {
                return None;
            }
            // Most of them need two looks.
            PdhCollectQueryData(c.query);
            Some(c)
        }
    }
    fn look(&self) -> PDH_HCOUNTER {
        unsafe { PdhCollectQueryData(self.query) };
        self.counter
    }
}
impl Drop for Counter {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}
fn engines(c: PDH_HCOUNTER) -> Option<Engines> {
    let mut sum = Engines::new();
    for (name, v) in all(c)? {
        if let Some((card, n, what)) = engine(&name) {
            sum.entry((card, n)).or_insert_with(|| (spaced(what), 0.0)).1 += v;
        }
    }
    Some(sum)
}
/// PDH_FMT_NOCAP100
const NOCAP100: u32 = 0x8000;
fn one(c: PDH_HCOUNTER) -> Option<f64> {
    unsafe {
        let mut v = PDH_FMT_COUNTERVALUE::default();
        // More than 100 is what a processor above its base speed has.
        (PdhGetFormattedCounterValue(c, PDH_FMT(PDH_FMT_DOUBLE.0 | NOCAP100), None, &mut v) == 0 && v.CStatus == 0).then_some(v.Anonymous.doubleValue)
    }
}
fn all(c: PDH_HCOUNTER) -> Option<Vec<(String, f64)>> {
    unsafe {
        let (mut len, mut n) = (0, 0);
        if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut len, &mut n, None) != PDH_MORE_DATA {
            return None;
        }
        // The names lie behind the list, in the same place.
        let mut b = vec![0u64; len as usize / 8 + 1];
        let list = b.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
        if PdhGetFormattedCounterArrayW(c, PDH_FMT_DOUBLE, &mut len, &mut n, Some(list)) != 0 {
            return None;
        }
        let items = std::slice::from_raw_parts(list, n as usize);
        Some(items.iter().filter(|i| i.FmtValue.CStatus <= 1).map(|i| (i.szName.to_string().unwrap_or_default(), i.FmtValue.Anonymous.doubleValue)).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn engines_are_told_apart_by_card() {
        let name = "pid_1234_luid_0x00000001_0x0000F1A2_phys_0_eng_3_engtype_VideoDecode";
        assert_eq!(engine(name), Some((0x1_0000_F1A2, 3, "VideoDecode")));
        assert_eq!(card("luid_0x00000000_0x0000F1A2_phys_0"), Some(0xF1A2));
        assert_eq!((engine("pid_1_luid_0x0_phys_0"), card("nothing")), (None, None));
        assert_eq!((spaced("VideoDecode"), spaced("3D"), spaced("Compute_0")), ("Video Decode".into(), "3D".into(), "Compute_0".into()));
    }
    #[test]
    fn a_card_is_as_busy_as_its_busiest_engine() {
        let mut e = Engines::new();
        for (card, n, what, v) in [(1, 0, "3D", 40.0), (1, 1, "Copy", 5.0), (1, 2, "Copy", 60.0), (2, 0, "3D", 140.0), (1, 5, "Video Decode", 1.0)] {
            e.insert((card, n), (what.into(), v));
        }
        let (load, kinds) = work_of(&e, 1);
        assert_eq!(load, Some(0.6), "not the sum");
        assert_eq!(kinds.iter().map(|k| k.0.as_str()).collect::<Vec<_>>(), ["3D", "Copy", "Video Decode"]);
        assert_eq!(work_of(&e, 2).0, Some(1.0));
        assert_eq!(work_of(&e, 3), (None, vec![]), "nothing is known about this one");
    }
    #[test]
    fn a_drive_that_rested_has_no_response_time() {
        let was = Work { idle: 0, clock: 0, read: 100, written: 0, time: 0, count: 10 };
        let mut d = Drive::default();
        rates(&mut d, was, Work { idle: 5_000_000, clock: 10_000_000, read: 1100, written: 500, time: 40_000, count: 12 });
        assert_eq!((d.busy, d.read, d.write, d.response), (0.5, 1000.0, 500.0, Some(2.0)));
        let mut d = Drive::default();
        rates(&mut d, was, Work { idle: 10_000_000, clock: 10_000_000, ..was });
        assert_eq!((d.busy, d.response), (0.0, None));
    }
    #[test]
    fn memory_modules_in_the_firmware() {
        let module = |size: u16, speed: u16, runs: u16| {
            let mut b = vec![0u8; 0x22];
            (b[0], b[1]) = (17, 0x22);
            b[0x0C..0x0E].copy_from_slice(&size.to_le_bytes());
            b[0x15..0x17].copy_from_slice(&speed.to_le_bytes());
            b[0x20..0x22].copy_from_slice(&runs.to_le_bytes());
            b.extend(b"DIMM 1\0\0");
            b
        };
        let mut raw = vec![0u8; 8];
        raw.extend([1, 4, 0, 0, 0, 0]);
        for m in [module(16384, 6000, 5600), module(0, 0, 0), module(16384, 6000, 0)] {
            raw.extend(m);
        }
        assert_eq!(modules(&raw), Some(Modules { speed: Some(6000), used: 2, slots: 3 }));
        for n in 0..raw.len() {
            // However it is cut off.
            modules(&raw[..n]);
        }
        assert_eq!(modules(&[0; 9]), None);
    }
}
