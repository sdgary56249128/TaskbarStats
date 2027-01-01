// 取樣與警示；以及面板開啟時才收集的細節
use crate::{batt::{self, Batt}, dynfn, gfx::tr, sys::*, win::*}; use std::{collections::{HashMap, HashSet}, io::BufRead, sync::{atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU32, Ordering::Relaxed}, Arc, Mutex, MutexGuard}, time::Instant};
static ST: Mutex<Option<Stats>> = Mutex::new(None);
pub struct Lock(MutexGuard<'static, Option<Stats>>);
impl std::ops::Deref for Lock { type Target = Stats; fn deref(&self) -> &Stats { self.0.as_ref().unwrap() } } impl std::ops::DerefMut for Lock { fn deref_mut(&mut self) -> &mut Stats { self.0.as_mut().unwrap() } }
pub fn st() -> Lock { let mut g = ST.lock().unwrap(); if g.is_none() { *g = Some(Stats::new()); } Lock(g) }
static NIC_DIRTY: AtomicBool = AtomicBool::new(true); static UPS_BUSY: AtomicBool = AtomicBool::new(false); static BATT_BUSY: AtomicBool = AtomicBool::new(false);
// 警示門檻，0 表示關閉：GPU 溫度、磁碟溫度、磁碟剩餘空間 %、VRAM 用量 %、UPS、裝置電量 %
pub static LIM: [AtomicI32; 6] = [AtomicI32::new(85), AtomicI32::new(70), AtomicI32::new(5), AtomicI32::new(95), AtomicI32::new(1), AtomicI32::new(15)]; fn lim(i: usize) -> i32 { LIM[i].load(Relaxed) }
pub static RANK: AtomicU8 = AtomicU8::new(0);   // 總覽排行：CPU、RAM、VRAM
pub static RANGE: AtomicU8 = AtomicU8::new(0);   // 走勢圖範圍：3 分鐘、1 小時、24 小時

pub struct Stats { pub cpu: Hist, pub gpu: Hist, pub vram: Hist, pub ram: Hist, pub down: Hist, pub up: Hist, pub load: Hist, pub ram_used: f64, pub ram_total: f64, pub card: Gpu, pub nic_name: String, pub nic_speed: String, pub nic_ip: String, pub down_sum: f64, pub up_sum: f64, pub disks: Vec<Disk>, pub ups: Ups, pub temp: Hist, pub batts: Vec<Batt>, long: [Long; 7], batt_tick: u32, vhot: u32, pub alerts: Vec<(String, String)>,
    prev: [i64; 3], net: (u64, u64), net_ok: bool, first: bool, at: Instant, retry: u32, disk_tick: u32, ups_tick: u32, ups_found: bool, temp_tick: u32, hot: u32, was_online: Option<bool>, raised: HashSet<String>, nics: Vec<u64> }
impl Stats {
    fn new() -> Stats { unsafe extern "system" fn cb(_: usize, _: usize, _: i32) { NIC_DIRTY.store(true, Relaxed); } let mut h = 0; unsafe { NotifyUnicastIpAddressChange(0, cb, 0, 0, &mut h); }
        let e = Hist::default; let d = || "—".to_string(); Stats { cpu: e(), gpu: e(), vram: e(), ram: e(), down: e(), up: e(), load: e(), ram_used: 0.0, ram_total: 0.0, card: Gpu::new(), nic_name: String::new(), nic_speed: d(), nic_ip: d(), down_sum: 0.0, up_sum: 0.0, disks: vec![], ups: Ups::default(), temp: e(), batts: vec![], long: Default::default(), batt_tick: 0, vhot: 0, alerts: vec![], prev: [0; 3], net: (0, 0), net_ok: false, first: true, at: Instant::now(), retry: 0, disk_tick: 0, ups_tick: 0, ups_found: false, temp_tick: 0, hot: 0, was_online: None, raised: HashSet::new(), nics: vec![] } }
    pub fn has_gpu(&self) -> bool { self.card.ok }
    pub fn temp_text(&self) -> String { if self.card.temp > 0 { format!("{}°C", self.card.temp) } else { "—".into() } }
    // 走勢：0 CPU、1 GPU、2 VRAM、3 RAM、4 下載、5 上傳、6 GPU 溫度
    pub fn view(&self, k: usize) -> Hist { match RANGE.load(Relaxed) { 0 => [&self.cpu, &self.gpu, &self.vram, &self.ram, &self.down, &self.up, &self.temp][k].clone(), r => self.long[k].view(r == 2) } }
    pub fn rescan(&mut self) { self.disk_tick = 0; self.ups_tick = 0; self.batt_tick = 297; }   // 插拔裝置時立即重新掃描
    pub fn sample(&mut self) {
        let mut c = [0i64; 3]; unsafe { let p = c.as_mut_ptr(); GetSystemTimes(p, p.add(1), p.add(2)); } let tot = (c[1] - self.prev[1] + c[2] - self.prev[2]) as f64; if !self.first && tot > 0.0 { self.cpu.add((100.0 * (1.0 - (c[0] - self.prev[0]) as f64 / tot)).clamp(0.0, 100.0) as f32); } self.prev = c;
        let mut m = MemStat { len: 64, ..Default::default() }; unsafe { GlobalMemoryStatusEx(&mut m); } self.ram_total = m.total as f64 / 1073741824.0; self.ram_used = (m.total - m.avail) as f64 / 1073741824.0; self.ram.add((100.0 * self.ram_used / self.ram_total) as f32);
        if self.card.ok { self.card.read(); if self.card.ok { self.gpu.add(self.card.load as f32); self.vram.add(if self.card.total > 0.0 { (100.0 * self.card.used / self.card.total) as f32 } else { 0.0 }); } } else { self.retry += 1; if self.retry % 15 == 0 { self.card.find(); } }   // 驅動更新或重設後，稍後重新尋找
        if self.card.ok { self.temp.add(self.card.temp as f32); } self.sample_disks(); self.sample_ups(); self.sample_batts(); self.check(); self.sample_net();
        let v = [self.cpu.last(), self.gpu.last(), self.vram.last(), self.ram.last(), self.down.last(), self.up.last(), self.temp.last()]; for (l, x) in self.long.iter_mut().zip(v) { l.add(x); }
    }
    fn sample_disks(&mut self) {
        if self.disk_tick % 30 == 0 { let mut old = std::mem::take(&mut self.disks); self.disks = find_disks().into_iter().map(|d| match old.iter().position(|o| o.num == d.num && o.model == d.model && o.size == d.size) { Some(i) => old.swap_remove(i), None => d }).collect(); std::thread::spawn(scan_space); }   // 每分鐘看一次有沒有插拔硬碟
        self.disk_tick += 1; for d in &mut self.disks { d.io(); }
    }
    fn sample_ups(&mut self) {   // 每 10 秒讀一次；沒有 UPS 時每分鐘找一次
        let k = self.ups_tick; self.ups_tick += 1; if k % (if self.ups_found { 5 } else { 30 }) != 0 || UPS_BUSY.swap(true, Relaxed) { return; } let (mut u, mut found) = (self.ups.clone(), self.ups_found);
        std::thread::spawn(move || { if !found { found = u.find(); } if found { u.read(); found = u.ok; } let mut s = st(); if u.ok && u.load >= 0.0 { s.load.add(u.load as f32); } s.ups = u; s.ups_found = found; UPS_BUSY.store(false, Relaxed); });
    }
    fn sample_batts(&mut self) { self.batt_tick += 1; if self.batt_tick % if batt::ASLEEP.load(Relaxed) { 30 } else { 300 } != 3 || BATT_BUSY.swap(true, Relaxed) { return; } let old = self.batts.clone(); std::thread::spawn(move || { let l = batt::scan(&old); st().batts = l; BATT_BUSY.store(false, Relaxed); }); }   // 每 10 分鐘；無線裝置還沒回應過時每分鐘
    // 同一件事只通知一次，恢復正常後才會再次通知
    fn rule(&mut self, key: String, on: bool, off: bool, t: &str, x: String) { if on { if self.raised.insert(key) { self.alerts.push((t.into(), x)); } } else if off { self.raised.remove(&key); } }
    fn check(&mut self) {
        let t = self.card.temp; self.hot = if self.card.ok && lim(0) > 0 && t >= lim(0) { self.hot + 1 } else { 0 }; let h = self.hot >= 5; self.rule("gpu".into(), h, t < lim(0) - 7 || lim(0) == 0, tr("GPU 溫度過高", "GPU temperature high"), format!("{}{t}{}", tr("目前 ", "Currently "), tr("°C，已持續 10 秒以上。", "°C for more than 10 seconds.")));
        let (v, m) = (self.vram.last() as i32, lim(3)); self.vhot = if self.card.ok && m > 0 && v >= m { self.vhot + 1 } else { 0 }; if self.vhot >= 5 { if self.raised.insert("vram".into()) { let text = format!("{}{:.1} / {:.1} GB{}", tr("目前 ", "Currently "), self.card.used, self.card.total, tr("。", ".")); std::thread::spawn(move || { let x = text + &vram_top(); st().alerts.push((tr("VRAM 即將用盡", "VRAM almost full").into(), x)); }); } } else if v < m - 7 || m == 0 { self.raised.remove("vram"); }
        for b in self.batts.clone() { let m = lim(5); self.rule(format!("b{}", b.name), m > 0 && b.pct <= m && !b.charging, m == 0 || b.charging || b.pct > m + 5, tr("裝置電量偏低", "Device battery low"), format!("{}{}{}", b.name, tr("：", ": "), b.text())); }
        self.temp_tick += 1; if self.temp_tick % 150 == 15 { let v: Vec<i32> = self.disks.iter().filter(|d| !d.hdd || d.r.max() > 0.0 || d.w.max() > 0.0).map(|d| d.num).collect(); std::thread::spawn(move || scan_temps(v)); }   // 每 5 分鐘；不查詢閒置中的傳統硬碟
        let mut dir = [0u16; 300]; unsafe { GetSystemDirectoryW(dir.as_mut_ptr(), 300); } let sysd = dir[0] as u8 as char;
        let (on1, sp) = (lim(1) > 0, lim(2) as f64); for i in 0..self.disks.len() { let d = &self.disks[i]; let n = if d.letters.is_empty() { d.model.clone() } else { d.letters.replace(' ', tr(":、", ":, ")) + ":" }; let id = format!("{}{}", d.num, d.model); let (lim, tp, total, free, sys) = (lim(1) - if d.hdd { 15 } else { 0 }, d.temp.unwrap_or(i32::MIN), d.total, d.total - d.used, d.letters.contains(sysd));
            self.rule(format!("t{id}"), on1 && tp >= lim, !on1 || tp < lim - 5, tr("磁碟溫度過高", "Drive temperature high"), format!("{n}{}{tp}{}", tr(" 目前 ", " is at "), tr("°C。", "°C.")));
            if total > 0.0 { let (g, pct) = (free / 1073741824.0, 100.0 * free / total); self.rule(format!("s{id}"), sp > 0.0 && (pct < sp || sys && g < 20.0), sp == 0.0 || pct > sp + 2.0 && (!sys || g > 25.0), tr("磁碟空間不足", "Low disk space"), format!("{n}{}{g:.1}{}{pct:.0}{}", tr(" 可用空間剩餘 ", " has "), tr(" GB（", " GB free ("), tr("%）。", "%)."))); } }
        if self.ups.ok && lim(4) > 0 { let u = self.ups.clone(); let on = u.online; if self.was_online.is_some_and(|w| w != on) { self.alerts.push((if on { tr("市電已恢復", "Utility power restored") } else { tr("市電中斷，改由 UPS 供電", "Power outage, running on UPS") }.into(), format!("{}{:.0}%{}", tr("電量 ", "Battery "), u.charge, if on { tr("。", ".").to_string() } else { format!("{}{:.0}{}", tr("，預估可供電 ", ", about "), u.minutes, tr(" 分鐘。", " min remaining.")) }))); } self.was_online = Some(on);
            self.rule("load".into(), u.load >= 90.0, u.load < 80.0, tr("UPS 負載過高", "UPS load high"), format!("{}{:.0}{}", tr("目前負載 ", "Load is "), u.load, tr("%，停電時可能無法供電。", "%. It may not hold during an outage."))); self.rule("low".into(), !on && u.charge <= 25.0, on, tr("UPS 電量偏低", "UPS battery low"), format!("{}{:.0}{}", tr("剩餘 ", ""), u.charge, tr("%，請儲存工作並關機。", "% left. Save your work and shut down."))); }
    }
    // 只算有預設閘道的實體網卡，避免 VPN 重複計算
    fn sample_net(&mut self) {
        let mut fresh = false; if NIC_DIRTY.swap(false, Relaxed) { fresh = true; self.nics.clear(); self.nic_name.clear(); self.nic_speed = "—".into(); self.nic_ip = "—".into(); let mut n = 32768u32; let mut b = vec![0u64; 4096]; let mut e = 111;
            for _ in 0..4 { e = unsafe { GetAdaptersAddresses(0, 0x80 | 0x2 | 0x4 | 0x8, 0, b.as_mut_ptr() as *mut u8, &mut n) }; if e != 111 { break; } b.resize(n as usize / 8 + 1, 0); }
            if e == 0 { unsafe { let mut p = b.as_ptr() as *const u8; while !p.is_null() { let q = |o: usize| *(p.add(o) as *const usize); let d = |o: usize| *(p.add(o) as *const u32);
                if d(104) == 1 && [6, 71, 117].contains(&d(100)) && q(208) != 0 { self.nics.push(q(224) as u64); if self.nics.len() == 1 { self.nic_name = from_p(q(72) as *const u16); let s = q(192) as f64; self.nic_speed = if s >= 1e9 { let g = format!("{:.1}", s / 1e9); format!("{} Gbps", g.trim_end_matches(".0")) } else { format!("{:.0} Mbps", s / 1e6) };
                    let mut a = q(24) as *const usize; while !a.is_null() { let sa = *a.add(2) as *const u8; if *(sa as *const u16) == 2 { self.nic_ip = format!("{}.{}.{}.{}", *sa.add(4), *sa.add(5), *sa.add(6), *sa.add(7)); } a = *a.add(1) as *const usize; } } }
                p = q(8) as *const u8; } } } }
        let (mut r, mut s, mut ok) = (0u64, 0u64, true); for l in &self.nics { let mut b = [0u64; 169]; b[0] = *l; if unsafe { GetIfEntry2(b.as_mut_ptr() as *mut u8) } == 0 { r += b[151]; s += b[160]; } else { ok = false; NIC_DIRTY.store(true, Relaxed); } }
        let sec = self.at.elapsed().as_secs_f64(); self.at = Instant::now(); let good = !self.first && ok && !fresh && self.net_ok && sec > 0.2; let (dr, ds) = (r.saturating_sub(self.net.0) as f64, s.saturating_sub(self.net.1) as f64);
        self.down.add(if good { (dr / sec) as f32 } else { 0.0 }); self.up.add(if good { (ds / sec) as f32 } else { 0.0 }); if good { self.down_sum += dr; self.up_sum += ds; } self.net = (r, s); self.net_ok = ok; self.first = false;
    }
}
// 占用 VRAM 最多的三個程式
fn vram_top() -> String { let mut m: HashMap<u32, f64> = HashMap::new(); for (k, v) in Pdh::new(r"\GPU Process Memory(*)\Dedicated Usage").read() { if let Some(id) = k.split('_').nth(1).and_then(|x| x.parse().ok()) { *m.entry(id).or_insert(0.0) += v; } } let p = procs(); let mut n: HashMap<&str, f64> = HashMap::new(); for (id, v) in &m { if let Some(r) = p.get(id) { *n.entry(&r.name).or_insert(0.0) += v; } }
    let mut l: Vec<_> = n.into_iter().filter(|a| a.1 > 1e8).collect(); l.sort_by(|a, b| b.1.total_cmp(&a.1)); l.truncate(3); if l.is_empty() { return String::new(); } tr("占用最多：", " Top: ").to_string() + &l.iter().map(|a| format!("{} {:.1} GB", a.0, a.1 / 1073741824.0)).collect::<Vec<_>>().join(tr("、", ", ")) }
pub fn scan_space() { let m = space(); for d in &mut st().disks { let (l, t, u) = m.get(&d.num).cloned().unwrap_or_default(); d.letters = l; d.total = t; d.used = u; } }
pub fn scan_temps(v: Vec<i32>) { let t: Vec<_> = v.iter().map(|&n| (n, temp(n))).collect(); let mut s = st(); for (n, t) in t { if let Some(d) = s.disks.iter_mut().find(|d| d.num == n) { d.temp = t; } } }
// 速度固定以 MB/s 顯示，不自動換成 KB，數字才能直接比較
fn d2(v: f64) -> String { if v < 9.995 { format!("{v:.2}") } else if v < 99.95 { format!("{v:.1}") } else { format!("{v:.0}") } }
pub fn rate(b: f64) -> String { d2(b / 1048576.0) + " MB/s" }
// 網速單位：MB/s（位元組）或 Mbps（位元，1 MB/s = 8 Mbps）
pub static BITS: AtomicBool = AtomicBool::new(false);
fn d1(v: f64) -> String { if v < 9.95 { format!("{v:.1}") } else { format!("{v:.0}") } }
fn net_val(v: f32) -> f64 { if BITS.load(Relaxed) { v as f64 * 8.0 / 1e6 } else { v as f64 / 1048576.0 } }
pub fn net_rate(v: f32) -> String { d2(net_val(v)) + if BITS.load(Relaxed) { " Mbps" } else { " MB/s" } }
pub fn net_short(v: f32) -> String { d1(net_val(v)) + "M" }

// 瓦數、核心時脈與風扇由 NVIDIA 驅動程式內附的 nvidia-smi 提供；只在 GPU 頁面開啟時執行，離開就結束
struct Smi { p: H, line: Arc<Mutex<String>>, at: Instant }
fn smi_exe() -> String { let mut b = [0u16; 300]; unsafe { GetSystemDirectoryW(b.as_mut_ptr(), 300); } from_w(&b) + "\\nvidia-smi.exe" }
pub static HAS_SMI: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::path::Path::new(&smi_exe()).exists());
impl Smi {
    fn new() -> Smi { let at = Instant::now(); let line = Arc::new(Mutex::new(String::new())); let mut p = 0;
        if *HAS_SMI { if let Some((h, out)) = spawn(&format!("\"{}\" -i 0 --query-gpu=power.draw,clocks.gr,fan.speed --format=csv,noheader,nounits -l 2", smi_exe())) { p = h; let l = line.clone(); std::thread::spawn(move || for x in std::io::BufReader::new(out).lines().map_while(Result::ok) { *l.lock().unwrap() = x; }); for _ in 0..40 { if !line.lock().unwrap().is_empty() { break; } std::thread::sleep(std::time::Duration::from_millis(20)); } } } Smi { p, line, at } }
    fn read(&self, d: &mut Data) { let l = self.line.lock().unwrap(); d.nv = self.p == 0 || !l.is_empty() || self.at.elapsed().as_secs() > 8; let a: Vec<Option<f64>> = l.split(',').map(|x| x.trim().parse().ok()).collect(); if a.len() < 3 { return; } d.watt = a[0].unwrap_or(0.0); d.clock = a[1].unwrap_or(0.0); d.fan = a[2]; }
}
impl Drop for Smi { fn drop(&mut self) { if self.p != 0 { unsafe { TerminateProcess(self.p, 0); CloseHandle(self.p); } } } }
// 在背景執行程式並讀取輸出，不開視窗
fn spawn(cmd: &str) -> Option<(H, std::fs::File)> { use std::os::windows::io::FromRawHandle; unsafe {
    let (mut r, mut o) = (0, 0); if CreatePipe(&mut r, &mut o, &[24usize, 0, 1], 0) == 0 { return None; } SetHandleInformation(r, 1, 0);
    let mut si = [0usize; 13]; si[0] = 104; si[7] = 0x100 << 32; si[11] = o as usize; let mut pi = [0isize; 3]; let ok = CreateProcessW(std::ptr::null(), w(cmd).as_mut_ptr(), 0, 0, 1, 0x08000000, 0, 0, si.as_mut_ptr(), pi.as_mut_ptr()); CloseHandle(o); let f = std::fs::File::from_raw_handle(r as *mut _); if ok == 0 { return None; } CloseHandle(pi[1]); Some((pi[0], f)) } }

#[derive(Clone, Default)] pub struct Proc { pub name: String, pub pid: u32, pub cpu: f64, pub mem: f64, pub vram: f64 }
impl Data { pub fn hide(&mut self, n: &str) { for l in [&mut self.cpu, &mut self.mem, &mut self.vram] { l.retain(|p| p.name != n); } } }
#[derive(Clone, Default)] pub struct Data { pub cpu: Vec<Proc>, pub mem: Vec<Proc>, pub vram: Vec<Proc>, pub cores: Vec<f32>, pub user: f64, pub kernel: f64, pub mhz: f64, pub watt: f64, pub clock: f64, pub mem_clock: f64, pub fan: Option<f64>, pub nv: bool, pub perf: Perf, pub usb: Vec<UsbDev> }
#[derive(Clone, Copy, PartialEq, Debug)] #[repr(u8)] pub enum Page { Home, Cpu, Gpu, Ram, Net, Disk, Ups, Usb }
pub const PAGES: [(Page, &str); 8] = [(Page::Home, ""), (Page::Cpu, "cpu"), (Page::Gpu, "gpu"), (Page::Ram, "ram"), (Page::Net, "net"), (Page::Disk, "disk"), (Page::Ups, "ups"), (Page::Usb, "usb")];
fn reg_cpu(v: &str, f: u32, b: &mut [u8]) -> u32 { let mut n = b.len() as u32; unsafe { RegGetValueW(0x80000002u32 as i32 as isize, w(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0").as_ptr(), w(v).as_ptr(), f, std::ptr::null_mut(), b.as_mut_ptr(), &mut n); } n }
pub static CPU_NAME: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| { let mut b = [0u8; 256]; reg_cpu("ProcessorNameString", 2, &mut b); let u: Vec<u16> = b.chunks(2).map(|c| u16a(c, 0)).collect(); let n = from_w(&u).replace("(R)", "").replace("(TM)", ""); n.split(" CPU").next().unwrap_or("").trim().to_string() });
static BASE_MHZ: std::sync::LazyLock<f64> = std::sync::LazyLock::new(|| { let mut b = [0u8; 4]; reg_cpu("~MHz", 0x10, &mut b); u32::from_le_bytes(b) as f64 });
fn top(v: &HashMap<String, Proc>, f: fn(&Proc) -> f64, max: f64) -> Vec<Proc> { let mut a: Vec<&Proc> = v.values().filter(|p| f(p) > 0.0 && f(p) <= max).collect(); a.sort_by(|x, y| f(y).total_cmp(&f(x))); a.into_iter().take(24).cloned().collect() }
// 收集「面板打開時」才需要的細節
pub struct Collector { prev: Option<HashMap<u32, Raw>>, pc: Vec<[i64; 3]>, at: Instant, mhz: Option<Pdh>, vram: Option<Pdh>, tick: u32, last: Option<Data>, nv: Option<Smi>, pub fresh: bool, page: Page }
impl Collector {
    pub fn new() -> Collector { Collector { prev: None, pc: vec![], at: Instant::now(), mhz: None, vram: None, tick: 0, last: None, nv: None, fresh: false, page: Page::Home } }
    pub fn next(&mut self, page: Page) -> Data {
        let (gpu, vmax, mc, nums) = { let s = st(); (s.has_gpu(), s.card.used * 1073741824.0, s.card.mem_mhz, s.disks.iter().map(|d| d.num).collect::<Vec<_>>()) };
        self.fresh = self.last.is_none(); let last = self.last.take(); let mut d = Data { mem_clock: mc, ..Default::default() }; let dt = self.at.elapsed().as_secs_f64(); let full = last.is_none() || self.prev.is_none() || dt >= if last.as_ref().unwrap().cpu.is_empty() { 0.4 } else { 0.9 };
        let mut vr: Option<HashMap<u32, f64>> = None; if page == Page::Gpu || page == Page::Home && gpu && RANK.load(Relaxed) == 2 || last.as_ref().is_some_and(|l| l.vram.is_empty()) && gpu {   // 開面板後先備好，切頁時不會空白
            let q = self.vram.get_or_insert_with(|| Pdh::new(r"\GPU Process Memory(*)\Dedicated Usage")); let mut m = HashMap::new(); for (k, v) in q.read() { if let Some(id) = k.split('_').nth(1).and_then(|x| x.parse().ok()) { *m.entry(id).or_insert(0.0) += v; } } vr = Some(m); }
        if page == Page::Gpu { self.nv.get_or_insert_with(Smi::new).read(&mut d); } else { self.nv = None; }
        let mut by: HashMap<String, Proc> = HashMap::new(); if full || vr.is_some() { let cur = procs(); let n = cpus() as f64;
            for (id, p) in &cur { let x = by.entry(p.name.clone()).or_insert_with(|| Proc { name: p.name.clone(), pid: *id, ..Default::default() }); x.mem += p.ws as f64; if let Some(o) = self.prev.as_ref().and_then(|m| m.get(id)).filter(|o| o.name == p.name) { x.cpu += (p.cpu - o.cpu).max(0) as f64 / 1e5 / dt / n; } if let Some(v) = vr.as_ref().and_then(|m| m.get(id)) { x.vram += v; } }
            if full { self.prev = Some(cur); self.at = Instant::now(); } }
        if vr.is_some() { d.vram = top(&by, |p| p.vram, vmax); } else if let Some(l) = &last { d.vram = l.vram.clone(); }
        unsafe { GetPerformanceInfo(&mut d.perf, std::mem::size_of::<Perf>() as u32); }
        if !full { let l = last.as_ref().unwrap(); d.cpu = l.cpu.clone(); d.mem = l.mem.clone(); d.cores = l.cores.clone(); d.user = l.user; d.kernel = l.kernel; d.mhz = l.mhz; }
        else { d.cpu = top(&by, |p| p.cpu, f64::MAX); d.mem = top(&by, |p| p.mem, f64::MAX); let c = cores();
            if !c.is_empty() && self.pc.len() == c.len() { let (mut t, mut u, mut k) = (0.0, 0.0, 0.0); for (a, b) in c.iter().zip(&self.pc) { let v = [(a[0] - b[0]) as f64, (a[1] - b[1]) as f64, (a[2] - b[2]) as f64]; let s = v[1] + v[2]; d.cores.push(if s > 0.0 { (100.0 * (1.0 - v[0] / s)) as f32 } else { 0.0 }); t += s; u += v[2]; k += v[1] - v[0]; } if t > 0.0 { d.user = 100.0 * u / t; d.kernel = 100.0 * k / t; } } self.pc = c;
            match &self.mhz { None => self.mhz = Some(Pdh::new(r"\Processor Information(_Total)\% Processor Performance")), Some(q) => if let Some(v) = q.read().first() { d.mhz = *BASE_MHZ * v.1 / 100.0; } } }
        if self.tick % 5 == 0 || page == Page::Usb { d.usb = usb(); } else if let Some(l) = &last { d.usb = l.usb.clone(); }
        if self.tick % 5 == 0 { scan_space(); } self.tick += 1; if page == Page::Disk && (self.tick % 5 == 1 || self.page != page) { scan_temps(nums); } self.page = page; self.last = Some(d.clone()); d
    }
}
// ---- 更新檢查：啟動後向 GitHub 詢問一次最新版號，不傳送任何資料，也不自動下載 ----
pub static FOUND: Mutex<Option<String>> = Mutex::new(None); pub static UPD_DONE: AtomicBool = AtomicBool::new(false); pub static UPD_TRY: AtomicU32 = AtomicU32::new(0);
pub const URL: &str = "https://github.com/sdgary56249128/TaskbarStats/releases/latest";
pub fn parse_ver(s: &str) -> Option<Vec<u32>> { let v: Option<Vec<u32>> = s.split('.').map(|x| x.parse().ok()).collect(); v.filter(|v| v.len() >= 2) }
pub fn check_update(done: impl FnOnce() + Send + 'static) { std::thread::spawn(move || unsafe {
    let close = dynfn!("winhttp.dll", "WinHttpCloseHandle", fn(H) -> i32); let a = dynfn!("winhttp.dll", "WinHttpOpen", fn(*const u16, u32, usize, usize, u32) -> H)(w("TaskbarStats").as_ptr(), 4, 0, 0, 0); let b = dynfn!("winhttp.dll", "WinHttpConnect", fn(H, *const u16, u16, u32) -> H)(a, w("github.com").as_ptr(), 443, 0);
    let c = dynfn!("winhttp.dll", "WinHttpOpenRequest", fn(H, *const u16, *const u16, usize, usize, usize, u32) -> H)(b, w("HEAD").as_ptr(), w(&URL[18..]).as_ptr(), 0, 0, 0, 0x800000); dynfn!("winhttp.dll", "WinHttpSetOption", fn(H, u32, *const u32, u32) -> i32)(c, 63, &2, 4);   // 不跟隨轉址，版號就在轉址位置裡
    let mut s = [0u16; 1024]; let mut n = 2048u32; let ok = dynfn!("winhttp.dll", "WinHttpSendRequest", fn(H, usize, u32, usize, u32, u32, usize) -> i32)(c, 0, 0, 0, 0, 0, 0) != 0 && dynfn!("winhttp.dll", "WinHttpReceiveResponse", fn(H, usize) -> i32)(c, 0) != 0 && dynfn!("winhttp.dll", "WinHttpQueryHeaders", fn(H, u32, usize, *mut u16, *mut u32, usize) -> i32)(c, 33, 0, s.as_mut_ptr(), &mut n, 0) != 0;
    for h in [c, b, a] { if h != 0 { close(h); } } if !ok { return; } let u = from_w(&s); let Some((_, v)) = u.rsplit_once("/tag/v") else { return }; if let Some(p) = parse_ver(v) { UPD_DONE.store(true, Relaxed); if Some(p) > parse_ver(crate::VER) { *FOUND.lock().unwrap() = Some(v.into()); done(); } }
}); }
