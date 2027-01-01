// 裝置電量（唯讀）：藍牙裝置、Xbox 手把、Logitech 無線滑鼠鍵盤、筆電電池
use crate::{dynfn, gfx::tr, sys::*, win::*}; use std::{sync::atomic::{AtomicBool, Ordering::Relaxed}, time::Instant};
pub static ASLEEP: AtomicBool = AtomicBool::new(false);   // 有接收器但裝置還沒回應過（休眠中），稍後再試
#[derive(Clone)] pub struct Batt { pub name: String, pub pct: i32, pub rough: bool, pub charging: bool, kept: bool, at: Instant }
impl Batt {
    fn new(name: &str, pct: i32, charging: bool) -> Batt { Batt { name: name.trim().into(), pct, rough: false, charging, kept: false, at: Instant::now() } }
    pub fn text(&self) -> String { if self.rough { [tr("低", "Low"), tr("中", "Medium"), tr("高", "High")][(self.pct / 34).clamp(0, 2) as usize].into() } else { format!("{}%", self.pct) } }   // 手把只回報大略等級
}
pub fn scan(old: &[Batt]) -> Vec<Batt> {
    let mut l = vec![]; laptop(&mut l); bluetooth(&mut l); if !l.iter().any(|b| b.name.contains("Xbox")) { xbox(&mut l); } let n = l.len(); logitech(&mut l); for b in &mut l[n..] { b.kept = true; }
    for o in old { if o.kept && o.at.elapsed().as_secs() < 6 * 3600 && !l.iter().any(|b| b.name == o.name) { l.push(o.clone()); } }   // 無線裝置休眠時不會回應，先保留上次的電量
    if l.iter().any(|b| b.kept) { ASLEEP.store(false, Relaxed); } l.sort_by_key(|b| b.pct); l
}
fn laptop(l: &mut Vec<Batt>) { let mut b = [0u32; 3]; if unsafe { GetSystemPowerStatus(b.as_mut_ptr() as *mut u8) } == 0 { return; } let (ac, flag, pct) = (b[0] & 255, b[0] >> 8 & 255, b[0] >> 16 & 255); if flag & 128 == 0 && pct <= 100 { l.push(Batt::new(tr("筆電", "Laptop"), pct as i32, ac == 1)); } }
fn bluetooth(l: &mut Vec<Batt>) { unsafe {
    let level = Key { g: Guid(0x104ea319, 0x6ee2, 0x4701, [0xbd, 0x47, 0x8d, 0xdb, 0xf4, 0x25, 0xbb, 0xe5]), id: 2 }; let link = Key { g: Guid(0x83da6326, 0x97a6, 0x4088, [0x94, 0x53, 0xa1, 0x92, 0x3f, 0x57, 0x3b, 0x29]), id: 15 };
    for en in ["BTHENUM", "BTHLE", "BTHLEDEVICE"] { let s = SetupDiGetClassDevsW(std::ptr::null(), w(en).as_ptr(), 0, 6); if s == -1 { continue; } let mut d = Ifd { cb: 32, g: Guid::default(), fl: 0, r: 0 }; let mut i = 0;
        while SetupDiEnumDeviceInfo(s, i, &mut d) != 0 { i += 1; let byte = |k: &Key| { let mut b = [0u8; 8]; let (mut t, mut n) = (0, 0); if SetupDiGetDevicePropertyW(s, &d, k, &mut t, b.as_mut_ptr(), 8, &mut n, 0) != 0 && n == 1 { Some(b[0]) } else { None } };
            let Some(v) = byte(&level) else { continue }; if byte(&link) == Some(0) || v > 100 { continue; }   // 已斷線的裝置會留著舊電量
            let mut b = [0u8; 512]; let mut n = 0; if SetupDiGetDeviceRegistryPropertyW(s, &d, 12, 0, b.as_mut_ptr(), 512, &mut n) == 0 { continue; } let nm = wide(&b[..n.min(512) as usize]); let nm = nm.split(" Hands-Free").next().unwrap_or(&nm).to_string(); if !l.iter().any(|x| x.name == nm) { l.push(Batt::new(&nm, v as i32, false)); } }
        SetupDiDestroyDeviceInfoList(s); } } }
fn xbox(l: &mut Vec<Batt>) { unsafe { let f = dynfn!("xinput1_4.dll", "XInputGetBatteryInformation", fn(u32, u8, *mut u8) -> u32); for i in 0..4 { let mut b = [0u8; 2]; if f(i, 0, b.as_mut_ptr()) == 0 && (b[0] == 2 || b[0] == 3) { let mut x = Batt::new(&format!("{} {}", tr("Xbox 手把", "Xbox controller"), i + 1), [8, 33, 66, 100][b[1].min(3) as usize], false); x.rough = true; l.push(x); } } } }
// Logitech 接收器：HID++ 2.0 協定，只詢問名稱與電量
struct Hidpp(H); impl Drop for Hidpp { fn drop(&mut self) { unsafe { CloseHandle(self.0); } } }
impl Hidpp {
    fn io(&self, b: &mut [u8; 20], write: bool, ms: u32) -> bool { unsafe { let e = CreateEventW(0, 1, 0, std::ptr::null()); let mut o = [0usize, 0, 0, e as usize]; let mut n = 0; let p = o.as_mut_ptr(); let now = if write { WriteFile(self.0, b.as_ptr(), 20, std::ptr::null_mut(), p) } else { ReadFile(self.0, b.as_mut_ptr(), 20, std::ptr::null_mut(), p) };
        let ok = if now != 0 { true } else if GetLastError() != 997 { false } else if WaitForSingleObject(e, ms) == 0 { true } else { CancelIoEx(self.0, p); GetOverlappedResult(self.0, p, &mut n, 1); CloseHandle(e); return false }; let r = ok && GetOverlappedResult(self.0, p, &mut n, 0) != 0; CloseHandle(e); r } }
    fn ask(&self, dev: u8, feat: u8, func: u8, arg: &[u8], ms: u64) -> Option<[u8; 16]> { let id = func << 4 | 0xB; let mut b = [0u8; 20]; b[..4].copy_from_slice(&[0x11, dev, feat, id]); b[4..4 + arg.len()].copy_from_slice(arg); if !self.io(&mut b, true, 300) { return None; } let t = Instant::now();
        while (t.elapsed().as_millis() as u64) < ms { let mut r = [0u8; 20]; if self.io(&mut r, false, 150) && r[1] == dev { if r[2] == feat && r[3] == id { return r[4..].try_into().ok(); } if r[2] == 0xFF && r[3] == feat { return None; } } } None }
    fn feature(&self, dev: u8, f: u16) -> Option<u8> { self.ask(dev, 0, 0, &f.to_be_bytes(), 1000).map(|r| r[0]).filter(|i| *i != 0) }
    fn read(&self, dev: u8) -> Option<Batt> {
        self.ask(dev, 0, 1, &[0, 0, 0x5A], 1200)?; let (pct, ch) = if let Some(i) = self.feature(dev, 0x1004) { let r = self.ask(dev, i, 1, &[], 1000)?; (r[0], (1..=3).contains(&r[2])) } else { let i = self.feature(dev, 0x1000)?; let r = self.ask(dev, i, 0, &[], 1000)?; (r[0], (1..=4).contains(&r[2])) }; if pct == 0 || pct > 100 { return None; }
        let i = self.feature(dev, 5)?; let n = self.ask(dev, i, 0, &[], 1000)?[0] as usize; let mut s: Vec<u8> = vec![]; while s.len() < n { s.extend(self.ask(dev, i, 1, &[s.len() as u8], 1000)?); } s.truncate(n); let s = String::from_utf8_lossy(&s).to_string(); let t = ["Wireless Mouse ", "Wireless Keyboard ", "Multi-Device "].iter().fold(s.as_str(), |a, p| a.trim_start_matches(p)); Some(Batt::new(t, pct as i32, ch))
    }
}
fn logitech(l: &mut Vec<Batt>) { ASLEEP.store(false, Relaxed); for p in paths(HID) { if !p.to_lowercase().contains("vid_046d") { continue; } { let Some(f) = File::open(&p) else { continue }; let Some((_p, c)) = pre(&f) else { continue }; if u16a(&c, 2) != 0xFF00 || u16a(&c, 0) != 2 || u16a(&c, 4) != 20 { continue; } }
    let h = unsafe { CreateFileW(w(&p).as_ptr(), 0xC0000000, 3, 0, 3, 0x40000000, 0) }; if h == -1 { continue; } let h = Hidpp(h); ASLEEP.store(true, Relaxed); for dev in 1..=6 { if let Some(b) = h.read(dev) { l.push(b); } } } }
