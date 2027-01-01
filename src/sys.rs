// 系統資訊讀取：磁碟、處理程序、UPS、USB、GPU。全部不需要管理員權限
use crate::{dynfn, win::*}; use std::{collections::{HashMap, HashSet}, time::Instant};
pub fn u16a(b: &[u8], o: usize) -> u16 { u16::from_le_bytes(b[o..o + 2].try_into().unwrap()) }
pub fn i32a(b: &[u8], o: usize) -> i32 { i32::from_le_bytes(b[o..o + 4].try_into().unwrap()) }
pub fn i64a(b: &[u8], o: usize) -> i64 { i64::from_le_bytes(b[o..o + 8].try_into().unwrap()) }
fn put(b: &mut [u8], o: usize, v: u32) { b[o..o + 4].copy_from_slice(&v.to_le_bytes()); }
pub fn wide(b: &[u8]) -> String { from_w(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()) }
pub struct File(H); impl Drop for File { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }
// 只用「不需權限」的方式開啟（access = 0），只能查資訊，不能讀寫內容
impl File {
    pub fn open(n: &str) -> Option<File> { let h = unsafe { CreateFileW(w(n).as_ptr(), 0, 3, 0, 3, 0, 0) }; if h == -1 { None } else { Some(File(h)) } }
    fn ask(&self, code: u32, inp: &[u8], out: usize) -> Option<Vec<u8>> { let mut o = vec![0u8; out]; let mut r = 0; if unsafe { DeviceIoControl(self.0, code, if inp.is_empty() { std::ptr::null() } else { inp.as_ptr() }, inp.len() as u32, o.as_mut_ptr(), out as u32, &mut r, 0) } != 0 { Some(o) } else { None } }
}
fn ask(n: &str, code: u32, inp: &[u8], out: usize) -> Option<Vec<u8>> { File::open(n)?.ask(code, inp, out) }

pub const MAX: usize = 90;
#[derive(Default, Clone)] pub struct Hist(pub Vec<f32>);
impl Hist { pub fn add(&mut self, f: f32) { if self.0.len() >= MAX { self.0.remove(0); } self.0.push(f); } pub fn last(&self) -> f32 { self.0.last().copied().unwrap_or(0.0) } pub fn max(&self) -> f32 { self.0.iter().copied().fold(0.0, f32::max) } }

// 長時間走勢：每 40 秒存一筆平均值，保留 24 小時（約 9 KB）
#[derive(Default)] pub struct Long { v: Vec<f32>, sum: f32, n: u32 }
impl Long {
    pub fn add(&mut self, f: f32) { self.sum += f; self.n += 1; if self.n == 20 { if self.v.len() >= 24 * MAX { self.v.remove(0); } self.v.push(self.sum / 20.0); self.sum = 0.0; self.n = 0; } }
    pub fn view(&self, day: bool) -> Hist { if !day { return Hist(self.v[self.v.len().saturating_sub(MAX)..].to_vec()); } let mut o: Vec<f32> = self.v.rchunks(24).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect(); o.reverse(); Hist(o) }
}

#[derive(Default, Clone)] pub struct Disk { pub num: i32, pub model: String, pub bus: &'static str, pub letters: String, pub total: f64, pub used: f64, pub size: i64, pub rbps: f64, pub wbps: f64, pub busy: f64, pub temp: Option<i32>, pub hdd: bool, pub r: Hist, pub w: Hist, p: [i64; 4], seen: bool }
fn dev(n: i32) -> String { format!(r"\\.\PhysicalDrive{n}") }
pub fn find_disks() -> Vec<Disk> {
    let s = |b: &[u8], at: usize| { let o = i32a(b, at); if o <= 0 || o as usize >= b.len() { return String::new(); } let o = o as usize; let e = b[o..].iter().position(|&c| c == 0).map_or(b.len(), |n| o + n); String::from_utf8_lossy(&b[o..e]).trim().to_string() };
    (0..24).filter_map(|n| { let f = File::open(&dev(n))?; let b = f.ask(0x2D1400, &[0; 12], 1024)?; let (ven, mut model) = (s(&b, 12), s(&b, 16)); if !["", "ATA", "NVMe"].contains(&&*ven) { model = format!("{ven} {model}"); }
        let mut k = [0u8; 12]; k[0] = 7; Some(Disk { num: n, model, bus: match b[28] { 17 => "NVMe", 11 => "SATA", 7 => "USB", 12 | 13 => "SD", _ => "" }, size: f.ask(0x700A0, &[], 256).map_or(0, |g| i64a(&g, 24)), hdd: f.ask(0x2D1400, &k, 12).is_some_and(|b| b[8] != 0), ..Default::default() }) }).collect()
}
impl Disk {
    pub fn io(&mut self) {
        let Some(b) = ask(&dev(self.num), 0x70020, &[], 88) else { self.rbps = 0.0; self.wbps = 0.0; self.busy = 0.0; self.seen = false; self.r.add(0.0); self.w.add(0.0); return };
        let c = [i64a(&b, 0), i64a(&b, 8), i64a(&b, 32), i64a(&b, 56)]; let dt = (c[3] - self.p[3]) as f64 / 1e7;
        if self.seen && dt > 0.05 { self.rbps = ((c[0] - self.p[0]) as f64 / dt).max(0.0); self.wbps = ((c[1] - self.p[1]) as f64 / dt).max(0.0); self.busy = (100.0 * (1.0 - (c[2] - self.p[2]) as f64 / 1e7 / dt)).clamp(0.0, 100.0); self.r.add(self.rbps as f32); self.w.add(self.wbps as f32); }
        self.p = c; self.seen = true;
    }
}
// 各實體磁碟的代號、總容量、已使用
pub fn space() -> HashMap<i32, (String, f64, f64)> {
    let mut m: HashMap<i32, (String, f64, f64)> = HashMap::new(); let mask = unsafe { GetLogicalDrives() };
    for i in 0..26 { if mask >> i & 1 == 0 { continue; } let c = (b'A' + i) as char; let root = w(&format!("{c}:\\")); if ![2, 3].contains(&unsafe { GetDriveTypeW(root.as_ptr()) }) { continue; }
        let Some(b) = ask(&format!(r"\\.\{c}:"), 0x2D1080, &[], 12) else { continue }; let (mut a, mut t, mut f) = (0, 0, 0); if unsafe { GetDiskFreeSpaceExW(root.as_ptr(), &mut a, &mut t, &mut f) } == 0 { continue; }
        let e = m.entry(i32a(&b, 4)).or_default(); if !e.0.is_empty() { e.0.push(' '); } e.0.push(c); e.1 += t as f64; e.2 += (t - f) as f64; }
    m
}
pub fn temp(n: i32) -> Option<i32> { let mut q = [0u8; 12]; q[0] = 52; let b = ask(&dev(n), 0x2D1400, &q, 512)?; let t = u16a(&b, 26) as i16 as i32; if u16a(&b, 12) as i16 > 0 && t > 0 && t < 120 { Some(t) } else { None } }

// 系統必要或安全軟體的處理程序不提供結束功能
const KEEP: [&str; 28] = ["System", "Registry", "Memory Compression", "Secure System", "smss", "csrss", "wininit", "winlogon", "services", "lsass", "LsaIso", "svchost", "dwm", "fontdrvhost", "explorer", "sihost", "ctfmon", "conhost", "WmiPrvSE", "spoolsv", "audiodg", "vmmem", "MsMpEng", "avp", "avpui", "NVDisplay.Container", "nvcontainer", "TaskbarStats"];
pub fn can_end(n: &str) -> bool { !KEEP.iter().any(|k| k.eq_ignore_ascii_case(n)) }
fn query(cls: i32, exact: usize) -> Option<Vec<u64>> {
    let mut cap = if exact > 0 { exact } else { 1 << 20 };
    for _ in 0..5 { let mut b = vec![0u64; cap / 8 + 1]; let mut r = 0; let st = unsafe { NtQuerySystemInformation(cls, b.as_mut_ptr() as *mut u8, cap as u32, &mut r) }; if st == 0 { return Some(b); } if exact > 0 || st != 0xC0000004u32 as i32 { return None; } cap = cap.max(r as usize) + (1 << 17); } None
}
pub struct Raw { pub name: String, pub cpu: i64, pub ws: i64 }
pub fn procs() -> HashMap<u32, Raw> {
    let mut d = HashMap::new(); let Some(b) = query(5, 0) else { return d }; let mut p = b.as_ptr() as *const u8;
    unsafe { loop { let rd = |o: usize| *(p.add(o) as *const i64); let pid = rd(80) as u32;
        if pid != 0 { let len = *(p.add(56) as *const u16) as usize / 2; let np = *(p.add(64) as *const *const u16); let mut n = if np.is_null() { "System".to_string() } else { String::from_utf16_lossy(std::slice::from_raw_parts(np, len)) };
            if n.len() > 4 && n.is_char_boundary(n.len() - 4) && n[n.len() - 4..].eq_ignore_ascii_case(".exe") { n.truncate(n.len() - 4); } d.insert(pid, Raw { name: n, cpu: rd(40) + rd(48), ws: rd(8) }); }
        let nx = *(p as *const u32); if nx == 0 { break; } p = p.add(nx as usize); } }
    d
}
pub fn cpus() -> usize { std::thread::available_parallelism().map_or(1, |n| n.get()) }
pub fn cores() -> Vec<[i64; 3]> { let n = cpus(); query(8, n * 48).map_or(vec![], |b| (0..n).map(|i| [b[i * 6] as i64, b[i * 6 + 1] as i64, b[i * 6 + 2] as i64]).collect()) }   // idle, kernel(含 idle), user
pub struct Pdh { q: H, c: H }
impl Pdh {
    pub fn new(path: &str) -> Pdh { let (mut q, mut c) = (0, 0); unsafe { if dynfn!("pdh.dll", "PdhOpenQueryW", fn(usize, usize, *mut H) -> i32)(0, 0, &mut q) == 0 { dynfn!("pdh.dll", "PdhAddEnglishCounterW", fn(H, *const u16, usize, *mut H) -> i32)(q, w(path).as_ptr(), 0, &mut c); } } let p = Pdh { q, c }; p.collect(); p }
    fn collect(&self) -> bool { self.c != 0 && unsafe { dynfn!("pdh.dll", "PdhCollectQueryData", fn(H) -> i32)(self.q) == 0 } }
    pub fn read(&self) -> Vec<(String, f64)> { if !self.collect() { return vec![]; } unsafe { let f = dynfn!("pdh.dll", "PdhGetFormattedCounterArrayW", fn(H, u32, *mut u32, *mut u32, *mut u64) -> i32); let (mut size, mut n) = (0, 0); f(self.c, 0x8200, &mut size, &mut n, std::ptr::null_mut()); if size == 0 { return vec![]; } let mut b = vec![0u64; size as usize / 8 + 1]; if f(self.c, 0x8200, &mut size, &mut n, b.as_mut_ptr()) != 0 { return vec![]; }
        (0..n as usize).filter(|i| b[i * 3 + 1] as u32 <= 1).map(|i| (from_p(b[i * 3] as *const u16), f64::from_bits(b[i * 3 + 2]))).collect() } }
}
impl Drop for Pdh { fn drop(&mut self) { if self.q != 0 { unsafe { dynfn!("pdh.dll", "PdhCloseQuery", fn(H) -> i32)(self.q); } } } }

// ---- UPS：透過標準 HID Power Device 介面讀取（唯讀） ----
#[repr(C)] pub struct Key { pub g: Guid, pub id: u32 }
#[repr(C)] pub struct Ifd { pub cb: u32, pub g: Guid, pub fl: u32, pub r: usize }
#[link(name = "tb_setupapi")] extern "system" {
    pub fn SetupDiGetClassDevsW(g: *const Guid, e: *const u16, h: H, f: u32) -> H; pub fn SetupDiEnumDeviceInterfaces(s: H, d: usize, g: *const Guid, i: u32, o: *mut Ifd) -> i32; pub fn SetupDiGetDeviceInterfaceDetailW(s: H, i: *const Ifd, b: *mut u32, n: u32, need: *mut u32, z: usize) -> i32; pub fn SetupDiDestroyDeviceInfoList(s: H) -> i32;
    pub fn SetupDiEnumDeviceInfo(s: H, i: u32, d: *mut Ifd) -> i32; pub fn SetupDiGetDeviceRegistryPropertyW(s: H, d: *const Ifd, p: u32, t: usize, b: *mut u8, n: u32, need: *mut u32) -> i32; pub fn SetupDiGetDevicePropertyW(s: H, d: *const Ifd, k: *const Key, t: *mut u32, b: *mut u8, n: u32, need: *mut u32, f: u32) -> i32;
}
#[link(name = "tb_hid")] extern "system" {
    fn HidD_GetPreparsedData(h: H, p: *mut H) -> u8; fn HidD_FreePreparsedData(p: H) -> u8; fn HidD_GetFeature(h: H, b: *mut u8, n: u32) -> u8; fn HidD_GetProductString(h: H, b: *mut u8, n: u32) -> u8; fn HidP_GetCaps(p: H, c: *mut u8) -> i32;
    fn HidP_GetValueCaps(t: i32, c: *mut u8, n: *mut u16, p: H) -> i32; fn HidP_GetButtonCaps(t: i32, c: *mut u8, n: *mut u16, p: H) -> i32; fn HidP_GetUsageValue(t: i32, pg: u16, l: u16, u: u16, v: *mut u32, p: H, r: *const u8, n: u32) -> i32; fn HidP_GetUsages(t: i32, pg: u16, l: u16, u: *mut u16, n: *mut u32, p: H, r: *const u8, len: u32) -> i32;
}
pub const HID: Guid = Guid(0x4d1e55b2, 0xf16f, 0x11cf, [0x88, 0xcb, 0, 0x11, 0x11, 0, 0, 0x30]);
pub fn paths(g: Guid) -> Vec<String> { let mut l = vec![]; unsafe { let s = SetupDiGetClassDevsW(&g, std::ptr::null(), 0, 0x12); if s == -1 { return l; } let mut d = Ifd { cb: 32, g: Guid::default(), fl: 0, r: 0 }; let mut i = 0;
    while SetupDiEnumDeviceInterfaces(s, 0, &g, i, &mut d) != 0 { i += 1; let mut n = 0; SetupDiGetDeviceInterfaceDetailW(s, &d, std::ptr::null_mut(), 0, &mut n, 0); if n == 0 { continue; } let mut b = vec![0u32; n as usize / 4 + 2]; b[0] = 8; if SetupDiGetDeviceInterfaceDetailW(s, &d, b.as_mut_ptr(), n, &mut n, 0) != 0 { l.push(from_p((b.as_ptr() as *const u16).add(2))); } } SetupDiDestroyDeviceInfoList(s); } l }
#[derive(Clone, Default)] pub struct Ups { path: Option<String>, pub model: String, pub ok: bool, pub online: bool, pub charging: bool, pub charge: f64, pub minutes: f64, pub load: f64, pub watt: f64, pub vin: f64, pub vout: f64 }
pub struct Pre(H); impl Drop for Pre { fn drop(&mut self) { unsafe { HidD_FreePreparsedData(self.0); } } }
pub fn pre(f: &File) -> Option<(Pre, [u8; 64])> { let mut p = 0; let mut c = [0u8; 64]; unsafe { if HidD_GetPreparsedData(f.0, &mut p) == 0 { return None; } HidP_GetCaps(p, c.as_mut_ptr()); } Some((Pre(p), c)) }
impl Ups {
    // 找 HID 用途為 UPS (0x84/0x04) 的裝置
    pub fn find(&mut self) -> bool { self.path = None; self.ok = false; for p in paths(HID) { let Some(f) = File::open(&p) else { continue }; let Some((_p, c)) = pre(&f) else { continue }; if u16a(&c, 2) != 0x84 || u16a(&c, 0) != 4 { continue; } let mut b = [0u8; 254]; if unsafe { HidD_GetProductString(f.0, b.as_mut_ptr(), 254) } != 0 { self.model = wide(&b).trim().to_string(); } self.path = Some(p); return true; } false }
    pub fn read(&mut self) { self.ok = false; let Some(f) = self.path.as_ref().and_then(|p| File::open(p)) else { self.path = None; return }; let Some((pp, c)) = pre(&f) else { return };
        let len = u16a(&c, 8) as usize; let (mut nb, mut nv) = (u16a(&c, 58), u16a(&c, 60)); for v in [&mut self.charge, &mut self.minutes, &mut self.load, &mut self.watt, &mut self.vin, &mut self.vout] { *v = -1.0; }
        let mut rep: HashMap<u8, Option<Vec<u8>>> = HashMap::new(); let mut get = |id: u8| rep.entry(id).or_insert_with(|| { let mut r = vec![0u8; len.max(1)]; r[0] = id; if unsafe { HidD_GetFeature(f.0, r.as_mut_ptr(), len as u32) } != 0 { Some(r) } else { None } }).clone();
        let mut v = vec![0u8; 72 * nv.max(1) as usize]; unsafe { HidP_GetValueCaps(2, v.as_mut_ptr(), &mut nv, pp.0); }
        for o in (0..nv as usize).map(|i| i * 72) { let (pg, link, lu, u) = (u16a(&v, o), u16a(&v, o + 6), u16a(&v, o + 8), u16a(&v, o + 56)); let key = (pg as u32) << 16 | u as u32; if ![0x850066, 0x850068, 0x840035, 0x840034, 0x840030].contains(&key) { continue; }
            let Some(r) = get(v[o + 2]) else { continue }; let mut x = 0; if unsafe { HidP_GetUsageValue(2, pg, link, u, &mut x, pp.0, r.as_ptr(), len as u32) } != 0x110000 { continue; } let x = x as f64;
            match key { 0x850066 => self.charge = x, 0x850068 => self.minutes = x / 60.0, 0x840035 => self.load = x, 0x840034 => self.watt = x, _ => if lu == 0x1A { self.vin = x } else if lu == 0x1C { self.vout = x } } }
        let mut b = vec![0u8; 72 * nb.max(1) as usize]; unsafe { HidP_GetButtonCaps(2, b.as_mut_ptr(), &mut nb, pp.0); } let mut seen = HashSet::new();
        for i in 0..nb as usize { let o = i * 72; let (pg, link) = (u16a(&b, o), u16a(&b, o + 6)); let Some(r) = get(b[o + 2]) else { continue }; if !seen.insert((b[o + 2], link, pg)) { continue; } let mut us = [0u16; 32]; let mut n = 32; if unsafe { HidP_GetUsages(2, pg, link, us.as_mut_ptr(), &mut n, pp.0, r.as_ptr(), len as u32) } != 0x110000 { continue; }
            if pg == 0x85 { let on = &us[..n as usize]; if i == 0 || on.contains(&0xD0) || on.contains(&0x45) { self.online = on.contains(&0xD0); self.charging = on.contains(&0x44); } } }
        self.ok = self.charge >= 0.0; }
}
// ---- USB：逐一詢問每個集線器的連接埠 ----
#[derive(Clone)] pub struct UsbDev { pub name: String, pub kind: String, pub speed: &'static str, pub hub: bool }
pub fn usb() -> Vec<UsbDev> {
    let mut map: HashMap<String, (String, String)> = HashMap::new(); unsafe { let s = SetupDiGetClassDevsW(std::ptr::null(), w("USB").as_ptr(), 0, 6); let mut d = Ifd { cb: 32, g: Guid::default(), fl: 0, r: 0 }; let key = Key { g: Guid(0x540b947e, 0x8b40, 0x45bc, [0xa8, 0xa2, 0x6a, 0x0b, 0x89, 0x4c, 0xbd, 0xa2]), id: 4 }; let mut i = 0;
        while SetupDiEnumDeviceInfo(s, i, &mut d) != 0 { i += 1; let reg = |p| { let mut b = [0u8; 1024]; let mut n = 0; if SetupDiGetDeviceRegistryPropertyW(s, &d, p, 0, b.as_mut_ptr(), 1024, &mut n) != 0 { wide(&b[..n.min(1024) as usize]) } else { String::new() } }; let drv = reg(9); if drv.is_empty() { continue; }
            let mut b = [0u8; 512]; let (mut t, mut n) = (0, 0); let bus = if SetupDiGetDevicePropertyW(s, &d, &key, &mut t, b.as_mut_ptr(), 512, &mut n, 0) != 0 { wide(&b[..n as usize]).trim().to_string() } else { String::new() }; let mut fr = reg(12); if fr.is_empty() { fr = reg(0); } map.insert(drv.to_lowercase(), (bus, fr)); }
        SetupDiDestroyDeviceInfoList(s); }
    let mut l = vec![]; for p in paths(Guid(0xf18a0e88, 0xc30c, 0x11d0, [0x88, 0x15, 0, 0xa0, 0xc9, 0x06, 0xbe, 0xd8])) { let Some(f) = File::open(&p) else { continue }; let Some(ni) = f.ask(0x220408, &[0; 76], 76) else { continue };
        for q in 1..=ni[6] as u32 { let mut c = vec![0u8; 365]; put(&mut c, 0, q); let Some(c) = f.ask(0x220448, &c, 365) else { continue }; if i32a(&c, 31) != 1 { continue; } let mut v2 = [0u8; 16]; put(&mut v2, 0, q); put(&mut v2, 4, 16); put(&mut v2, 8, 7); let fl = f.ask(0x22045C, &v2, 16).map_or(0, |b| i32a(&b, 12));
            let mut dk = vec![0u8; 600]; put(&mut dk, 0, q); let drv = f.ask(0x220420, &dk, 600).map_or(String::new(), |b| wide(&b[8..])); let (bus, kind) = map.get(&drv.to_lowercase()).cloned().unwrap_or_default();
            l.push(UsbDev { hub: c[24] != 0, name: if !bus.is_empty() { bus } else if !kind.is_empty() { kind.clone() } else { format!("USB {:04X}:{:04X}", u16a(&c, 12), u16a(&c, 14)) }, kind, speed: if fl & 4 != 0 { "10 Gbps" } else if fl & 1 != 0 || c[23] == 3 { "5 Gbps" } else if c[23] == 2 { "480 Mbps" } else if c[23] == 1 { "12 Mbps" } else { "1.5 Mbps" } }); } }
    l
}
// ---- GPU：透過 Windows 核心介面（與工作管理員相同來源）讀取，不分廠牌 ----
pub struct Gpu { buf: Vec<u64>, h: u32, lu: (i32, i32), last: Vec<i64>, at: Option<Instant>, segs: u32, dedicated: i64, shared: i64, pub name: String, pub ok: bool, pub used: f64, pub total: f64, pub load: f64, pub temp: i32, pub power: f64, pub mem_mhz: f64 }
impl Gpu {
    pub fn new() -> Gpu { let mut g = Gpu { buf: vec![0; 260], h: 0, lu: (0, 0), last: vec![], at: None, segs: 0, dedicated: 0, shared: 0, name: String::new(), ok: false, used: 0.0, total: 0.0, load: 0.0, temp: 0, power: 0.0, mem_mhz: 0.0 }; g.find(); g }
    fn b(&self) -> &[u8] { unsafe { std::slice::from_raw_parts(self.buf.as_ptr() as *const u8, 2080) } }
    fn info(&mut self, h: u32, ty: i32, n: i32) -> bool { self.buf.fill(0); unsafe { D3DKMTQueryAdapterInfo(&mut KQuery { h, ty, p: self.buf.as_mut_ptr() as *mut u8, n }) == 0 } }
    fn stat(&mut self, ty: i32, id: u32) -> bool { self.buf.fill(0); let p = self.buf.as_mut_ptr() as *mut u8; unsafe { let q = p as *mut i32; *q = ty; *q.add(1) = self.lu.0; *q.add(2) = self.lu.1; *q.add(200) = id as i32; D3DKMTQueryStatistics(p) == 0 } }   // 結果位移 24、項目編號位移 800
    pub fn find(&mut self) {   // 選專用記憶體最大的顯示卡；沒有獨立顯示卡時使用內建顯示
        self.ok = false; if self.h != 0 { unsafe { D3DKMTCloseAdapter(&mut self.h); } self.h = 0; } let mut l = vec![0i32; 5 * 32]; let mut e = KEnum { n: 32, p: l.as_mut_ptr() as *mut u8 }; if unsafe { D3DKMTEnumAdapters2(&mut e) } != 0 { return; } let mut best = -1;
        for a in l.chunks(5).take(e.n as usize) { let mut h = a[0] as u32; let nm = if self.info(h, 8, 2080) { wide(&self.b()[..520]) } else { String::new() }; let (mut d, mut sh) = (0, 0); if self.info(h, 3, 24) { d = i64a(self.b(), 0); sh = i64a(self.b(), 16); }
            if nm.is_empty() || nm.starts_with("Microsoft Basic") || d <= best { unsafe { D3DKMTCloseAdapter(&mut h); } continue; } if self.h != 0 { unsafe { D3DKMTCloseAdapter(&mut self.h); } } self.h = h; best = d; self.name = nm; self.dedicated = d; self.shared = sh; self.lu = (a[1], a[2]); }
        if self.h == 0 || !self.stat(0, 0) { return; } self.segs = i32a(self.b(), 24) as u32; self.last = vec![0; i32a(self.b(), 28).max(0) as usize]; self.at = None; self.ok = true; self.read();
    }
    pub fn read(&mut self) {
        if !self.ok { return; } let now = Instant::now(); let dt = self.at.map(|a| (now - a).as_secs_f64() * 1e7); let (mut top, mut good) = (0f64, 0);
        for i in 0..self.last.len() { if !self.stat(5, i as u32) { continue; } good += 1; let v = i64a(self.b(), 24); if let Some(dt) = dt { top = top.max((v - self.last[i]) as f64 * 100.0 / dt); } self.last[i] = v; }   // 各引擎中最忙的一個
        self.at = Some(now); self.load = top.min(100.0); if good == 0 { self.ok = false; return; } let own = self.dedicated >= 512 << 20; let mut used = 0; for i in 0..self.segs { if self.stat(3, i) && (i32a(self.b(), 64) == 0) == own { used += i64a(self.b(), 40); } }
        self.total = (if own { self.dedicated } else { self.shared }) as f64 / 1073741824.0; self.used = self.total.min(used as f64 / 1073741824.0);
        if self.info(self.h, 62, 64) { self.mem_mhz = i64a(self.b(), 8) as f64 / 1e6; self.power = i32a(self.b(), 52) as u32 as f64 / 10.0; self.temp = (i32a(self.b(), 56) as u32 as f64 / 10.0).round() as i32; }
    }
}
// ---- 工具列程式圖示的右緣：UI Automation 原生介面 ----
pub struct Uia { auto_: usize, cond: usize, cache: usize }
unsafe fn vt(o: usize, i: usize) -> usize { *(*(o as *const *const usize)).add(i) }
macro_rules! com { ($o:expr, $i:expr, ($($t:ty),*), $($a:expr),*) => { std::mem::transmute::<usize, unsafe extern "system" fn(usize $(, $t)*) -> i32>(vt($o, $i))($o $(, $a)*) } }
unsafe fn release(o: usize) { if o != 0 { com!(o, 2, (),); } }
impl Uia {
    pub fn new() -> Option<Uia> { unsafe { CoInitializeEx(0, 0); let (mut a, mut cond, mut cache) = (0, 0, 0); CoCreateInstance(&Guid(0xff48dba4, 0x60ef, 0x4201, [0xaa, 0x87, 0x54, 0x10, 0x3e, 0xef, 0x59, 0x4e]), 0, 1, &Guid(0x30cbe57d, 0xd9d0, 0x452a, [0xab, 0x13, 0x7a, 0xc5, 0xac, 0x48, 0x25, 0xee]), &mut a); if a == 0 { return None; }
        let v = Variant { vt: 8, r: [0; 3], v: SysAllocString(w("Taskbar.TaskListButtonAutomationPeer").as_ptr()), x: 0 }; com!(a, 23, (i32, Variant, *mut usize), 30012, v, &mut cond); com!(a, 20, (*mut usize), &mut cache); if cond == 0 || cache == 0 { return None; } com!(cache, 3, (i32), 30001); com!(cache, 11, (i32), 0); Some(Uia { auto_: a, cond, cache }) } }
    pub fn right(&self, h: H) -> f64 { let mut right = 0f64; unsafe { let (mut root, mut l, mut n) = (0usize, 0usize, 0i32); com!(self.auto_, 6, (H, *mut usize), h, &mut root); if root == 0 { return 0.0; } com!(root, 8, (i32, usize, usize, *mut usize), 4, self.cond, self.cache, &mut l);
        if l != 0 { com!(l, 3, (*mut i32), &mut n); for i in 0..n { let mut e = 0usize; com!(l, 4, (i32, *mut usize), i, &mut e); if e == 0 { continue; } let mut v = Variant { vt: 0, r: [0; 3], v: 0, x: 0 }; com!(e, 12, (i32, *mut Variant), 30001, &mut v); if v.vt == 0x2005 && v.v != 0 && *((v.v + 24) as *const u32) == 4 { let d = *((v.v + 16) as *const *const f64); if *d.add(2) > 0.0 { right = right.max(*d + *d.add(2)); } } VariantClear(&mut v); release(e); } release(l); } release(root); } right }
}
