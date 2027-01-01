// 面板各頁面的繪製
use crate::{gfx::*, stats::*, sys::*, win::*}; use std::sync::atomic::Ordering::Relaxed;
pub const W: f32 = 368.0; const P: f32 = 12.0; const CW: f32 = W - 2.0 * P; const I: f32 = 16.0; const GAP: f32 = 12.0;   // 面板寬、外距、卡片寬、卡片內距、卡片間距
pub const BG: u32 = 0xFF18181B; const OVER: u32 = al(40, WHITE); const TRACK: u32 = al(38, WHITE);
#[derive(Clone, PartialEq, Debug)] pub enum Hit { Go(Page), Back, Pin, Range(u8), Rank(u8), End(String), No, Yes, Slot(u8), Shut, Fold }
pub struct Painter<'a> { pub g: &'a G, pub s: f32, pub st: &'a Stats, pub d: &'a Data, pub hits: Vec<(RF, Hit)>, pub hover: Option<&'a Hit>, pub pinned: bool, pub ask: Option<&'a str>, pub askn: usize, pub note: Option<&'a str>, pub h: f32, pub y: f32, pub parts: u16, pub look: u8, pub out: u16, pub near: bool, pub lite: bool, pub cards: std::cell::RefCell<Vec<RF>> }
// 面板的樣子：有底框、只有卡片、透明、膠囊
pub const FRAME: u8 = 0; pub const CARDS: u8 = 1; pub const CLEAR: u8 = 2; pub const PILL: u8 = 3; pub static BARE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub const SHADE: f32 = 5.0;   // 卡片陰影的寬度；要小於卡片間距的一半，空隙才點得到後面
pub const ROUND: f32 = 20.0;   // 無底框時卡片的圓角
pub fn icon_px(s: f32) -> i32 { (16.0 * s).round() as i32 }
// 總覽的元件；釘選時可只選其中幾個
// 切換走勢範圍時的動畫狀態：膠囊位置（負值表示靜止）、走勢圖位移、走勢圖不透明度
thread_local! { pub static FX: std::cell::Cell<(f32, f32, f32)> = const { std::cell::Cell::new((-1.0, 0.0, 1.0)) }; }
thread_local! { pub static RFX: std::cell::Cell<Option<f32>> = const { std::cell::Cell::new(None) }; }   // 切換排行時的膠囊位置；此時各列另外疊上
fn fade(c: u32, a: f32) -> u32 { al(((c >> 24) as f32 * a) as u32, c) }
pub const NAV: u16 = 0x8000; pub const ALL: u16 = NAV | 0x1FF;   // NAV：總覽（有標題，可進入詳細頁）
 pub const PARTS: [(&str, &str); 9] = [("CPU", "CPU"), ("GPU", "GPU"), ("RAM", "RAM"), ("網路", "Network"), ("磁碟", "Drives"), ("UPS", "UPS"), ("USB", "USB"), ("排行", "Top"), ("電量", "Battery")];
pub fn part_ok(st: &Stats, k: u8) -> bool { match k { 1 => st.has_gpu(), 5 => st.ups.ok, 8 => !st.batts.is_empty(), _ => true } }
type Place = (u8, f32, f32, f32);   // 元件、x、y、寬
// 總覽的視窗高度固定，以全部元件計算；元件較少時靠下排列，上方留空，切換元件或進出詳細頁時視窗就不必改變大小
fn plan(st: &Stats, parts: u16) -> (Vec<Place>, f32, f32) { let mut p = lay(st, parts, FOLD.load(Relaxed)); if parts & NAV != 0 { let h = lay(st, ALL, false).2; let d = (h - p.2).max(0.0); for a in &mut p.0 { a.2 += d; } p.2 += d; } p }
// 總覽上方留空的高度
pub fn lead(st: &Stats, parts: u16) -> f32 { if parts & NAV == 0 { 0.0 } else { plan(st, parts).0.first().map_or(0.0, |p| p.2 - 44.0) } }
pub static FOLD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);   // 排行是否摺疊
fn rank_h(fold: bool) -> f32 { if fold { 40.0 } else { 44.0 + 5.0 * ROW } }
fn lay(st: &Stats, parts: u16, fold: bool) -> (Vec<Place>, f32, f32) {   // 各元件的位置，以及面板的寬與高
    let full = parts & NAV != 0; let has = |k: u8| parts >> k & 1 == 1 && (!full || part_ok(st, k)); let tw = (CW - GAP) / 2.0; let narrow = !full && [0, 1, 2, 3, 5, 6, 8].iter().filter(|k| has(**k)).count() == 1 && !has(4) && !has(7); let (mut v, mut y) = (vec![], if full { 44.0 } else { P });
    let row = |v: &mut Vec<Place>, y: &mut f32, ks: &[u8], h: f32| { let l: Vec<u8> = ks.iter().copied().filter(|k| has(*k)).collect(); for (i, k) in l.iter().enumerate() { let (right, lone) = (i % 2 == 1, i % 2 == 0 && i + 1 == l.len()); v.push((*k, if right { P + tw + GAP } else { P }, *y, if lone && !narrow { CW } else { tw })); if right || lone { *y += h + GAP; } } };
    row(&mut v, &mut y, &[0, 1, 2, 3], TILE); if has(4) { v.push((4, P, y, CW)); y += 44.0 + GAP + 22.0 * st.disks.len() as f32; } row(&mut v, &mut y, &[5, 6], 56.0); row(&mut v, &mut y, &[8], 56.0); if has(7) { v.push((7, P, y, CW)); y += rank_h(fold) + GAP; } (v, if narrow { tw + 2.0 * P } else { W }, y - GAP + P)
}
// 各元件的卡片範圍
pub fn places(st: &Stats, parts: u16) -> Vec<(u8, RF)> { plan(st, parts).0.into_iter().map(|(k, x, y, w)| (k, RF { x, y, w, h: match k { 0..=3 => TILE, 4 => 44.0 + 22.0 * st.disks.len() as f32, 7 => rank_h(FOLD.load(Relaxed)), _ => 56.0 } })).collect() }
// 膠囊：單一元件縮成一行；寬度固定，數字變動時不會跳動
pub fn pill(parts: u16) -> RF { RF { x: P, y: P, w: [132.0, 132.0, 132.0, 264.0, 148.0, 132.0, 116.0, 248.0, 212.0][parts.trailing_zeros().min(8) as usize], h: 44.0 } }
pub fn rank_sel(st: &Stats) -> u8 { let k = RANK.load(Relaxed); if k == 2 && !st.has_gpu() { 0 } else { k } }
pub fn rank_y(st: &Stats, parts: u16) -> f32 { plan(st, parts).0.iter().find(|p| p.0 == 7).map_or(0.0, |p| p.2) }
pub fn size(st: &Stats, parts: u16) -> (f32, f32) { let p = plan(st, parts); (p.1, p.2) }
pub fn home_h(st: &Stats) -> f32 { size(st, ALL).1 }   // 詳細頁的高度，固定以全部元件計算
// 總覽要顯示的元件；選到的裝置都不在時顯示全部
pub static SHOWN: std::sync::atomic::AtomicU16 = std::sync::atomic::AtomicU16::new(0x1FF);
pub fn overview() -> u16 { let (s, m) = (st(), SHOWN.load(Relaxed)); if (0..9).any(|k| m >> k & 1 == 1 && part_ok(&s, k)) { m | NAV } else { ALL } }
const TILE: f32 = 128.0; const ROW: f32 = 24.0; const IDLE: f64 = 5243.0;   // 排行列高；低於 0.005 MB/s 視為閒置
fn gb(b: f64) -> String { if b >= 1e12 { format!("{:.2} TB", b / 1099511627776.0) } else if b >= 107374182400.0 { format!("{:.0} GB", b / 1073741824.0) } else if b >= 1048576000.0 { format!("{:.1} GB", b / 1073741824.0) } else { format!("{:.0} MB", b / 1048576.0) } }
fn hot(v: f64, c: u32) -> u32 { if v >= 90.0 { RED } else { c } }
fn peak(min: f32, h: &[&Hist]) -> f32 { h.iter().fold(min, |m, a| m.max(a.max() * 1.1)) }
fn up() -> String { let m = tick() / 60000; let (d, h) = (m / 1440, m / 60 % 24); if d > 0 { format!("{d}{}{h}{}", tr(" 天 ", "d "), tr(" 小時", "h")) } else { format!("{h}{}{}{}", tr(" 小時 ", "h "), m % 60, tr(" 分", "m")) } }
fn n0(v: u32) -> String { let s = v.to_string(); let mut o = String::new(); for (i, c) in s.chars().enumerate() { if i > 0 && (s.len() - i) % 3 == 0 { o.push(','); } o.push(c); } o }
fn order(l: &[Disk]) -> Vec<&Disk> { let mut v: Vec<&Disk> = l.iter().collect(); v.sort_by_key(|a| if a.letters.is_empty() { format!("~{}", a.num) } else { a.letters.clone() }); v }
fn dname(k: &Disk) -> String { if k.letters.is_empty() { format!("#{}", k.num) } else { k.letters.replace(' ', ": ") + ":" } }
fn pct(k: &Disk) -> f64 { if k.total > 0.0 { 100.0 * k.used / k.total } else { 0.0 } }
fn top(v: f32) -> String { format!("{}{v:.0}%", tr("最高 ", "Peak ")) }
fn mhz(v: f64) -> String { if v > 0.0 { format!("{v:.0} MHz") } else { "—".into() } }
impl Painter<'_> {
    fn f(&self, px: f32, b: bool) -> usize { font(face(b), px * self.s) }
    // 透明樣式沒有底色：文字加粗；背景暗時用白字，背景亮時用深色字，其他顏色也跟著加深
    fn tone(&self, c: u32) -> u32 { if self.look != CLEAR { return c; } let (a, k) = (c & 0xFF000000, c & 0xFFFFFF); if [INK, DIM, FAINT].iter().any(|x| x & 0xFFFFFF == k) { a | if self.lite { 0x17171A } else { 0xFFFFFF } } else if self.lite && k != 0xFFFFFF { a | (k >> 16 & 255) * 5 / 8 << 16 | (k >> 8 & 255) * 5 / 8 << 8 | (k & 255) * 5 / 8 } else { c } }
    fn ink(&self, b: bool, c: u32) -> (bool, u32) { (b || self.look == CLEAR, self.tone(c)) }
    fn t(&self, t: &str, px: f32, b: bool, c: u32, x: f32, y: f32) { let (b, c) = self.ink(b, c); self.g.text(t, self.f(px, b), c, x * self.s, y * self.s); }
    fn r(&self, t: &str, px: f32, b: bool, c: u32, r: f32, y: f32) { let (b, c) = self.ink(b, c); self.g.text_r(t, self.f(px, b), c, r * self.s, y * self.s); }
    fn num(&self, t: &str, px: f32, c: u32, x: f32, y: f32) { let c = self.tone(c); self.g.text(t, font(Face::Semi, px * self.s), c, x * self.s, y * self.s); }   // 大數字用 Segoe UI Semibold，較俐落
    fn icon(&self, code: u32, px: f32, c: u32, cx: f32, cy: f32) { let c = self.tone(c); let f = font(Face::Icon, px * self.s); let t = char::from_u32(code).unwrap().to_string(); let z = self.g.size(&t, f); self.g.soft(true); self.g.text(&t, f, c, cx * self.s - z.0 / 2.0, cy * self.s - z.1 / 2.0); self.g.soft(false); }   // 置中於 (cx, cy)
    fn chip(&self, code: u32, c: u32, x: f32, y: f32) { let clear = self.look == CLEAR; if !clear { self.bx(x, y, 22.0, 22.0, SMALL, al(48, c)); } self.icon(code, if clear { 16.0 } else { 14.0 }, if clear { INK } else { c }, x + 11.0, y + 11.5); }
    fn wd(&self, t: &str, px: f32, b: bool) -> f32 { self.g.size(t, self.f(px, b)).0 / self.s }
    fn cut(&self, t: &str, px: f32, max: f32) -> String { if self.wd(t, px, false) <= max { return t.into(); } let mut c: Vec<char> = t.chars().collect(); loop { let x: String = c.iter().collect(); if c.len() <= 1 || self.wd(&format!("{x}…"), px, false) <= max { return x.trim_end().to_string() + "…"; } c.pop(); } }
    fn bx(&self, x: f32, y: f32, w: f32, h: f32, r: f32, c: u32) { let c = if self.lite && self.look == CLEAR && c == TRACK { al(44, 0) } else { c }; if w > 0.0 { let s = self.s; self.g.fill(&Path::round(x * s, y * s, w * s, h * s, (2.0 * r).min(w.min(h)) * s), &Brush::solid(c)); } }
    fn hit(&mut self, x: f32, y: f32, w: f32, h: f32, k: Hit) { self.hits.push((RF { x, y, w, h }, k)); }
    fn over(&self, k: &Hit) -> bool { self.hover == Some(k) }
    fn pane(&self, h: f32, ov: bool, px: f32, pw: f32) { if self.look == CLEAR { return; } let bare = self.look != FRAME; if bare { self.cards.borrow_mut().push(RF { x: px, y: self.y, w: pw, h }); } self.bx(px, self.y, pw, h, if bare { ROUND } else { BIG }, al(if ov { 36 } else if bare { 14 } else { 17 }, WHITE)); if bare { self.lift(px, self.y, pw, h, ROUND); self.edge(px, self.y, pw, h, ROUND); } }   // 卡片：均勻填色；無底框時加上一條細邊
    // 卡片外圍的淡陰影，往外漸淡
    fn lift(&self, x: f32, y: f32, w: f32, h: f32, r: f32) { let s = self.s; let n = (SHADE * s) as i32; for i in 0..n { let (o, t) = (i as f32 + 0.5, 1.0 - i as f32 / n as f32); self.g.stroke(&Path::round(x * s - o, y * s - o, w * s + 2.0 * o, h * s + 2.0 * o, (2.0 * r).min(h) * s + 2.0 * o), &Pen::new(al((46.0 * t * t) as u8 as _, 0xFF000000), 1.0)); } }
    pub fn edge(&self, x: f32, y: f32, w: f32, h: f32, r: f32) { let s = self.s; self.g.stroke(&Path::round(x * s + 0.5, y * s + 0.5, w * s - 1.0, h * s - 1.0, (2.0 * r).min(w).min(h) * s), &Pen::new(al(34, WHITE), 1.0)); }
    fn arrow(&self, ov: bool, x: f32, y: f32) { self.icon(0xE76C, 9.0, if ov { INK } else { DIM }, x, y); }
    fn half(&mut self, x: f32, w: f32, p: Page) { let k = Hit::Go(p); let ov = self.over(&k); self.pane(56.0, ov, x, w); self.hit(x, self.y, w, 56.0, k); self.arrow(ov, x + w - 18.0, self.y + 17.0); }
    fn card(&mut self, h: f32, link: Option<Page>) { let ov = link.is_some_and(|p| self.over(&Hit::Go(p))); self.pane(h, ov, P, CW); if let Some(p) = link { self.hit(P, self.y, CW, h, Hit::Go(p)); self.arrow(ov, P + CW - 18.0, self.y + 18.0); } }
    fn meter(&self, x: f32, y: f32, w: f32, h: f32, v: f64, c: u32) { self.gauge(x, y, w, h, v, hot(v, c)); }
    fn gauge(&self, x: f32, y: f32, w: f32, h: f32, v: f64, c: u32) { let c = self.tone(c); self.bx(x, y, w, h, h / 2.0, TRACK); let v = v.clamp(0.0, 100.0); if v <= 0.0 { return; } let s = self.s; let mw = h.max((w as f64 * v / 100.0) as f32); let q = |n: u32| (c >> n & 255) * 3 / 4 << n; self.g.fill(&Path::round(x * s, y * s, mw * s, h * s, h * s), &Brush::grad(x * s - 1.0, y * s, w * s + 2.0, h * s, 0xFF000000 | q(16) | q(8) | q(0), c, 0.0)); }
    fn line(&self, x: f32, y: f32, w: f32, h: f32, a: &Hist, max: f32, c: u32, fill: bool, dot: bool) { let c = self.tone(c); let fill = fill && self.look != CLEAR;
        let n = a.0.len(); let (_, dx, o) = FX.get(); if n < 2 || max <= 0.0 || o <= 0.0 { return; } let x = x + dx; let s = self.s; let step = w / (MAX - 1) as f32; let pts: Vec<PF> = a.0.iter().enumerate().map(|(i, v)| PF { x: (x + w - (n - 1 - i) as f32 * step) * s, y: (y + h - 1.0 - (v / max).min(1.0) * (h - 2.0)) * s }).collect(); let p = Path::curve(&pts);
        if fill { self.g.fill(&p.area(pts[n - 1].x, pts[0].x, (y + h) * s), &Brush::grad(0.0, y * s - 1.0, 10.0, h * s + 2.0, al((120.0 * o) as u32, c), al((6.0 * o) as u32, c), 90.0)); } self.g.stroke(&p, &Pen::new(fade(c, o), 1.6 * s).caps(false)); if dot { self.g.dot(fade(c, o), pts[n - 1].x, pts[n - 1].y, 2.2 * s); }
    }
    fn base(&self, x: f32, y: f32, w: f32, h: f32) { let s = self.s; let p = Pen::new(if self.look == CLEAR { al(90, self.tone(INK)) } else { al(30, WHITE) }, 1.0); for q in [y + h, y + h / 2.0] { self.g.line(&p, x * s, q * s, (x + w) * s, q * s); } }
    // 總覽方格：圖示、名稱、大數字、補充資訊，底部為走勢圖，四周留白
    fn tile(&mut self, p: Page, x: f32, w: f32, ic: u32, name: &str, right: &str, sub: &str, h: &Hist, c: u32) { let y = self.y; let v = h.last() as f64; self.tile_back(p, x, w, h, 100.0, c, None); self.chip(ic, c, x + I, y + 12.0); self.t(name, 12.0, false, DIM, x + 46.0, y + 15.0);
        self.num(&format!("{v:.0}%"), 28.0, if p == Page::Gpu { INK } else { hot(v, INK) }, x + I - 1.5, y + 36.0); self.r(right, 12.0, false, if p == Page::Gpu && self.st.card.temp >= 85 { RED } else { DIM }, x + w - I, y + 53.0); self.t(&self.cut(sub, 12.0, w - 2.0 * I), 12.0, false, DIM, x + I, y + 73.0); }
    fn tile_back(&mut self, p: Page, x: f32, w: f32, h: &Hist, max: f32, c: u32, h2: Option<(&Hist, u32)>) { let (k, y) = (Hit::Go(p), self.y); let ov = self.over(&k); self.pane(TILE, ov, x, w); self.hit(x, y, w, TILE, k);
        let (gx, gy, gw, gh) = (x + I, y + 94.0, w - 2.0 * I, 22.0); self.line(gx, gy, gw, gh, h, max, c, true, false); if let Some((h, c)) = h2 { self.line(gx, gy, gw, gh, h, max, c, false, false); } self.arrow(ov, x + w - 18.0, y + 23.0); }
    pub fn page(&mut self, p: Page) { match p { Page::Home => self.home(), Page::Cpu => self.cpu(), Page::Gpu => self.gpu(), Page::Ram => self.ram(), Page::Net => self.net(), Page::Disk => self.dsk(), Page::Ups => self.ups(), Page::Usb => self.usb() } }
    // 共用標題列：返回、標題、說明、釘選
    fn head(&mut self, name: &str, sub: &str, back: bool) { let bare = self.look != FRAME; let (d, e) = if bare { self.y = P; self.pane(36.0, false, P, CW); (8.0, 4.0) } else { (if back { 0.0 } else { lead(self.st, self.parts) }, 0.0) };   // 無底框時標題列自成一張卡片
        let mut x = P + 4.0 + e; if back { self.hit(P, 8.0 + d, 150.0, 28.0, Hit::Back); if self.over(&Hit::Back) { self.bx(P + e, 8.0 + d, 34.0 + self.wd(name, 18.0, true), 28.0, if bare { 14.0 } else { SMALL }, OVER); } self.icon(0xE76B, 12.0, INK, x + 8.0, 22.0 + d); x += 22.0; }
        self.t(name, 18.0, true, INK, x, 10.0 + d); let px = P + CW - 2.0 * I - e; self.r(&self.cut(sub, 12.0, px - 14.0 - x - self.wd(name, 18.0, true)), 12.0, false, DIM, px - 6.0, 15.5 + d); self.hit(px, 8.0 + d, 28.0, 28.0, Hit::Pin); let (o, p) = (self.over(&Hit::Pin), self.pinned);
        if p || o { self.bx(px, 8.0 + d, 28.0, 28.0, if bare { 14.0 } else { SMALL }, if p { al(if o { 120 } else { 80 }, BLUE) } else { OVER }); } self.icon(if p { 0xE841 } else { 0xE718 }, 14.0, if p { WHITE } else { DIM }, px + 14.0, 22.0 + d); self.y = self.top(); }
    fn top(&self) -> f32 { if self.look == FRAME { 44.0 } else { P + 36.0 + GAP } }   // 詳細頁標題列以下的起點

    fn home(&mut self) {
        let (st, d) = (self.st, self.d); if self.look == PILL { self.capsule(); return self.badge(); } if self.parts & NAV != 0 && self.look == FRAME { self.head(tr("系統狀態", "System"), &(tr("運作時間 ", "Up ").to_string() + &up()), false); }
        for (k, x, y, w) in plan(st, self.parts).0 { self.y = y; if self.out >> k & 1 == 1 { self.slot(k, x, w); continue; } match k {
            0 => self.tile(Page::Cpu, x, w, 0xEEA1, "CPU", &if d.mhz > 0.0 { format!("{:.1} GHz", d.mhz / 1000.0) } else { String::new() }, &format!("{}{}", cpus(), tr(" 個邏輯核心", " logical cores")), &st.cpu, BLUE),
            1 => self.tile(Page::Gpu, x, w, 0xE7F4, "GPU", &st.temp_text(), &format!("VRAM {:.1} / {:.0} GB", st.card.used, st.card.total), &st.gpu, GREEN),
            2 => self.tile(Page::Ram, x, w, 0xEEA0, "RAM", "", &format!("{:.1} / {:.1} GB", st.ram_used, st.ram_total), &st.ram, PURPLE),
            3 => { self.tile_back(Page::Net, x, w, &st.down, peak(102400.0, &[&st.down, &st.up]), TEAL, Some((&st.up, ORANGE))); self.chip(0xE774, TEAL, x + I, y + 12.0); self.t(tr("網路", "Network"), 12.0, false, DIM, x + 46.0, y + 15.0);
                self.icon(0xE74B, 12.0, TEAL, x + I + 6.0, y + 53.0); self.t(&net_rate(st.down.last()), 14.0, true, INK, x + I + 18.0, y + 43.0); self.icon(0xE74A, 12.0, ORANGE, x + I + 6.0, y + 75.0); self.t(&net_rate(st.up.last()), 14.0, true, INK, x + I + 18.0, y + 65.0); }
            4 => { self.card(44.0 + st.disks.len() as f32 * 22.0, Some(Page::Disk)); self.t(tr("磁碟", "Drives"), 12.0, false, DIM, P + I, y + 11.0); self.r(&format!("{}{}{}{}", tr("讀取 ", "Read "), rate(st.disks.iter().map(|a| a.rbps).sum()), tr("    寫入 ", "    Write "), rate(st.disks.iter().map(|a| a.wbps).sum())), 12.0, false, DIM, P + CW - 32.0, y + 11.0);
                let mut q = y + 35.0; for k in order(&st.disks) { self.t(&dname(k), 14.0, true, INK, P + I, q - 1.5); let u = pct(k); self.meter(P + 48.0, q + 5.5, 120.0, 6.0, u, TEAL); self.r(&format!("{u:.0}%"), 12.0, false, hot(u, DIM), P + 206.0, q); let io = k.rbps + k.wbps; self.r(&if io < IDLE { tr("閒置", "Idle").into() } else { rate(io) }, 12.0, false, if io < IDLE { FAINT } else { INK }, P + CW - I, q); q += 22.0; } }
            5 => { let u = &st.ups; self.half(x, w, Page::Ups); self.icon(0xE945, 12.0, if u.online { GREEN } else if u.ok { ORANGE } else { FAINT }, x + I + 5.0, y + 17.0); self.t("UPS", 12.0, false, DIM, x + I + 16.0, y + 9.0); if !u.ok { self.t("—", 14.0, true, FAINT, x + I, y + 27.0); continue; }
                self.t(&format!("{:.0}%", u.charge), 14.0, true, if u.online { INK } else { ORANGE }, x + I, y + 27.0); self.r(&if u.online { tr("市電供應中", "On utility").to_string() } else { format!("{}{:.0}{}", tr("剩 ", ""), u.minutes, tr(" 分鐘", " min")) }, 12.0, false, if u.online { DIM } else { ORANGE }, x + w - I, y + 30.0); }
            6 => { self.half(x, w, Page::Usb); self.icon(0xE88E, 12.0, TEAL, x + I + 5.0, y + 17.0); self.t("USB", 12.0, false, DIM, x + I + 16.0, y + 9.0); self.t(&d.usb.iter().filter(|a| !a.hub).count().to_string(), 14.0, true, INK, x + I, y + 27.0); self.r(tr("已連接裝置", "connected"), 12.0, false, DIM, x + w - I, y + 30.0); }
            8 => { self.pane(56.0, false, x, w); self.icon(0xE83F, 14.0, GREEN, x + I + 6.0, y + 17.0); self.t(tr("裝置電量", "Device battery"), 12.0, false, DIM, x + I + 18.0, y + 9.0); let (mut q, end) = (x + I, x + w - I); if st.batts.is_empty() { self.t("—", 14.0, true, FAINT, q, y + 27.0); }
                for (i, b) in st.batts.iter().enumerate() { let v = b.text(); let vw = self.wd(&v, 14.0, true); let nm = self.cut(&b.name, 12.0, (end - q - vw - 6.0).min(150.0)); let nw = self.wd(&nm, 12.0, false); if i > 0 && (nm.ends_with('…') || q + nw + vw + 6.0 > end) { break; } self.t(&nm, 12.0, false, DIM, q, y + 30.0); self.t(&v, 14.0, true, if b.pct <= 15 && !b.charging { RED } else if b.charging { GREEN } else { INK }, q + nw + 6.0, y + 27.5); q += nw + vw + 22.0; } }
            _ => self.rank() } } if self.look != FRAME { self.badge(); }
    }
    // 已拖出去的元件：原位留下虛線框，點一下即可歸位
    fn slot(&mut self, k: u8, x: f32, w: f32) { let Some(r) = places(self.st, self.parts).into_iter().find(|p| p.0 == k).map(|p| p.1) else { return }; let (s, h, hit) = (self.s, r.h, Hit::Slot(k)); let ov = self.over(&hit); let c = if self.look == FRAME { BIG } else { ROUND }; if ov { self.bx(x, self.y, w, h, c, al(24, WHITE)); }
        self.g.stroke(&Path::round(x * s + 1.0, self.y * s + 1.0, w * s - 2.0, h * s - 2.0, 2.0 * c * s), &Pen::new(al(120, WHITE), 1.2 * s).dash()); let n = PARTS[k as usize]; let t = if ov { tr("點一下歸位", "Click to return").to_string() } else { format!("{}{}", tr(n.0, n.1), tr(" 已釘選", " pinned")) }; self.t(&t, 12.0, false, DIM, x + (w - self.wd(&t, 12.0, false)) / 2.0, self.y + h / 2.0 - 8.0); self.hit(x, self.y, w, h, hit); }
    // 無底框的釘選視窗：游標移入時，右上角出現關閉鈕
    fn badge(&mut self) { if !self.pinned || !self.near { return; } let r = if self.look == PILL { let p = pill(self.parts); p.x + p.w } else { size(self.st, self.parts).0 - P }; let (cx, cy, s) = (r - 2.0, 2.0 + plan(self.st, self.parts).0.first().map_or(P, |p| p.2), self.s); let ov = self.over(&Hit::Shut); self.g.dot(if ov { DANGER } else { 0xF03A3A42 }, cx * s, cy * s, 11.0 * s); self.icon(0xE711, 9.0, WHITE, cx, cy); self.hits.insert(0, (RF { x: cx - 12.0, y: cy - 12.0, w: 24.0, h: 24.0 }, Hit::Shut)); }
    fn capsule(&mut self) { let (st, d, r) = (self.st, self.d, pill(self.parts)); let k = self.parts.trailing_zeros() as u8; if let Some(p) = PAGES.get(k as usize + 1) { self.hit(r.x, r.y, r.w, r.h, Hit::Go(p.0)); } self.bx(r.x, r.y, r.w, r.h, r.h / 2.0, al(14, WHITE)); self.lift(r.x, r.y, r.w, r.h, r.h / 2.0); self.edge(r.x, r.y, r.w, r.h, r.h / 2.0); let pc = |v: f64| format!("{v:.0}%"); let n = PARTS[k.min(8) as usize]; let mut name = tr(n.0, n.1).to_string(); let mut ink = INK;
        let (ic, c, v) = match k { 0 => (0xEEA1, BLUE, pc(st.cpu.last() as f64)), 1 => (0xE7F4, GREEN, pc(st.gpu.last() as f64)), 2 => (0xEEA0, PURPLE, pc(st.ram.last() as f64)), 3 => { name.clear(); (0xE774, TEAL, format!("↓ {}   ↑ {}", net_rate(st.down.last()), net_rate(st.up.last()))) }
            4 => { let v = order(&st.disks); let a = v.first(); if let Some(a) = a { name = dname(a); } (0xEDA2, TEAL, a.map_or("—".into(), |a| pc(pct(a)))) } 5 => (0xE945, if st.ups.online { GREEN } else { ORANGE }, if st.ups.ok { pc(st.ups.charge as f64) } else { "—".into() }), 6 => (0xE88E, TEAL, d.usb.iter().filter(|a| !a.hub).count().to_string()),
            7 => { let (l, v): (&[Proc], fn(&Proc) -> String) = match rank_sel(st) { 1 => (&d.mem, |a| gb(a.mem)), 2 => (&d.vram, |a| gb(a.vram)), _ => (&d.cpu, |a| format!("{:.1}%", a.cpu)) }; let p = l.first(); if let Some(p) = p { name = p.name.clone(); } (0, INK, p.map_or("—".into(), v)) }
            _ => { let b = st.batts.first(); if let Some(b) = b { name = b.name.clone(); if b.pct <= 15 && !b.charging { ink = RED; } } (0xE83F, GREEN, b.map_or("—".into(), |b| b.text())) } };
        let mid = r.y + r.h / 2.0; if ic == 0 { self.app(&name, r.x + 14.0, mid - 8.0); } else { self.icon(ic, 14.0, c, r.x + 22.0, mid); } let end = r.x + r.w - 18.0; self.r(&v, 14.0, true, ink, end, mid - 9.8); let w = self.wd(&v, 14.0, true); self.t(&self.cut(&name, 12.0, end - w - r.x - 46.0), 12.0, false, DIM, r.x + 38.0, mid - 8.5); }
    fn btn(&mut self, t: &str, x: f32, y: f32, k: Hit, c: u32) { self.bx(x, y, 48.0, 20.0, 10.0, al(if self.over(&k) { 225 } else { 255 }, c)); self.t(t, 12.0, false, WHITE, x + (48.0 - self.wd(t, 12.0, false)) / 2.0, y + if EN.load(Relaxed) { 1.5 } else { 2.6 }); self.hit(x, y - 2.0, 48.0, ROW, k); }
    fn app(&self, name: &str, x: f32, y: f32) { let s = self.s; match crate::icons::get(name, icon_px(s)) { Some(Some(i)) => self.g.image(&i, (x * s).round() as i32, (y * s).round() as i32), Some(None) => self.icon(0xECAA, 14.0, FAINT, x + 8.0, y + 8.0), None => {} } }   // 程式圖標；沒有圖標的顯示通用圖示
    fn list(&mut self, title: &str, ps: &[Proc], rows: usize, txt: fn(&Proc) -> String, val: fn(&Proc) -> f64, c: u32) {   // 排行填滿剩餘高度
        let card = self.h - P - self.y; let rows = if rows == 0 { ((card - 44.0) / ROW).max(1.0) as usize } else { rows }; self.card(card, None); self.t(self.note.unwrap_or(title), 12.0, false, if self.note.is_some() { ORANGE } else { DIM }, P + I, self.y + 11.0); self.rows(ps, rows, txt, val, c, self.y + 37.0); self.y += card;
    }
    fn rows(&mut self, ps: &[Proc], rows: usize, txt: fn(&Proc) -> String, val: fn(&Proc) -> f64, c: u32, mut q: f32) {
        if ps.is_empty() { self.t(tr("讀取中…", "Loading…"), 12.0, false, DIM, P + I, q); }
        let max = ps.first().map_or(1.0, val).max(0.001);   // 用量條以第一名為滿格，方便比較
        for x in ps.iter().take(rows) { let (rx, ry, rw) = (P + 8.0, q - 4.0, CW - 16.0);
            if self.ask == Some(&x.name) { self.bx(rx, ry, rw, ROW - 1.0, SMALL, al(110, DANGER)); self.t(&format!("{}{}{}{}", self.cut(&format!("{}{}{}", tr("結束「", "End "), x.name, tr("」？", "?")), 12.0, 160.0), tr("（", " ("), self.askn, tr(" 個）", ")")), 12.0, false, WHITE, P + I, q); let bx = P + CW - 112.0; self.btn(tr("結束", "End"), bx, q - 2.0, Hit::Yes, DANGER); self.btn(tr("取消", "Cancel"), bx + 52.0, q - 2.0, Hit::No, 0xFF6E6E76); q += ROW; continue; }   // 二次確認
            if can_end(&x.name) { let k = Hit::End(x.name.clone()); if self.over(&k) { self.bx(rx, ry, rw, ROW - 1.0, SMALL, OVER); } self.hit(rx, ry, rw, ROW, k); }
            // 分成四欄：圖標、名稱、用量條、數值，互不重疊
            self.app(&x.name, P + I, q); self.t(&self.cut(&x.name, 12.0, 146.0), 12.0, false, INK, P + I + 24.0, q); self.gauge(P + 196.0, q + 6.0, 72.0, 4.0, 100.0 * val(x) / max, c); self.r(&txt(x), 12.0, false, INK, P + CW - I, q); q += ROW; }
    }
    // 靠右的分段按鈕，y 為外框頂端；at 為動畫中的膠囊位置（負值表示靜止）
    fn seg(&mut self, y: f32, sw: f32, names: &[&str], sel: usize, at: f32, k: fn(u8) -> Hit) { let n = names.len() as f32; let mut q = P + CW - I + 2.0 - n * sw; self.bx(q - 2.0, y, n * sw + 4.0, 24.0, 12.0, al(64, 0)); self.bx(q + sw * if at < 0.0 { sel as f32 } else { at }, y + 2.0, sw, 20.0, 10.0, ACCENT);
        for (i, t) in names.iter().enumerate() { let k = k(i as u8); if i != sel && at < 0.0 && self.over(&k) { self.bx(q, y + 2.0, sw, 20.0, 10.0, OVER); } self.t(t, 12.0, false, if i == sel { WHITE } else { DIM }, q + (sw - self.wd(t, 12.0, false)) / 2.0, y + if EN.load(Relaxed) { 3.6 } else { 4.6 }); self.hit(q, y - 2.0, sw, 28.0, k); q += sw; } }
    // 總覽的排行：可切換 CPU、RAM、VRAM
    fn rank(&mut self) { let (y, h, d) = (self.y, self.h - P - self.y, self.d); self.card(h, None); let names: &[&str] = if self.st.has_gpu() { &["CPU", "RAM", "VRAM"] } else { &["CPU", "RAM"] }; let sel = rank_sel(self.st); let fold = FOLD.load(Relaxed); let t = self.cut(self.note.unwrap_or(tr("使用量排行", "Top apps")), 12.0, CW - 72.0 - 44.0 * names.len() as f32); let tw = self.wd(&t, 12.0, false);
        // 點標題收合；收合後只留第一名，整張都能點開
        if self.over(&Hit::Fold) { self.bx(P + 6.0, y + 7.0, if fold { CW - 12.0 } else { tw + 36.0 }, 26.0, 13.0, OVER); } self.t(&t, 12.0, false, if self.note.is_some() { ORANGE } else { DIM }, P + I, y + 11.0); self.icon(if fold { 0xE70D } else { 0xE70E }, 9.0, DIM, P + I + tw + 13.0, y + 20.0); self.hit(P, y, if fold { CW } else { tw + 48.0 }, 36.0, Hit::Fold);
        if fold { let (l, v, c): (&[Proc], String, u32) = match sel { 1 => (&d.mem, d.mem.first().map_or(String::new(), |a| gb(a.mem)), PURPLE), 2 => (&d.vram, d.vram.first().map_or(String::new(), |a| gb(a.vram)), GREEN), _ => (&d.cpu, d.cpu.first().map_or(String::new(), |a| format!("{:.1}%", a.cpu)), BLUE) }; if let Some(a) = l.first() { self.r(&v, 12.0, true, c, P + CW - I, y + 11.0); let e = P + CW - I - self.wd(&v, 12.0, true) - 8.0; self.r(&format!("{}  {}", names[sel as usize], self.cut(&a.name, 12.0, e - P - I - tw - 64.0)), 12.0, false, INK, e, y + 11.0); } self.y = y + h; return; }
        let at = RFX.get(); self.seg(y + 7.0, 44.0, names, sel as usize, at.unwrap_or(-1.0), Hit::Rank); if at.is_none() { self.rank_rows(y, sel); } self.y = y + h; }
    pub fn rank_rows(&mut self, y: f32, k: u8) { let d = self.d; match k { 1 => self.rows(&d.mem, 5, |a| gb(a.mem), |a| a.mem, PURPLE, y + 38.0), 2 => self.rows(&d.vram, 5, |a| gb(a.vram), |a| a.vram, GREEN, y + 38.0), _ => self.rows(&d.cpu, 5, |a| format!("{:.1}%", a.cpu), |a| a.cpu, BLUE, y + 38.0) } }
    // 大走勢圖；seg 為 true 時提供 3 分鐘／1 小時／24 小時切換
    fn big(&mut self, val: &str, c: u32, right: &str, h: &Hist, max: f32, gh: f32, top: &str, seg: bool) { self.card(gh + 72.0, None); let (x, w, y) = (P + I, CW - 2.0 * I, self.y); self.num(val, 28.0, c, P + I - 1.5, y + 4.0); let r = RANGE.load(Relaxed) as usize;
        if seg { self.seg(y + 9.0, 44.0, &[tr("3 分", "3 m"), tr("1 時", "1 h"), tr("24 時", "24 h")], r, FX.get().0, Hit::Range); self.t(right, 12.0, false, DIM, P + 26.0 + self.numw(val, 28.0), y + 20.0); } else { self.r(right, 12.0, false, DIM, P + CW - I, y + 20.0); }
        self.base(x, y + 46.0, w, gh); self.line(x, y + 46.0, w, gh, h, max, c, true, true); let by = y + gh + 50.0; let note = fade(DIM, FX.get().2); let mid = |p: &Self, t: &str| p.t(t, 12.0, false, note, x + (w - p.wd(t, 12.0, false)) / 2.0, by); if seg && h.0.len() < 2 { mid(self, tr("資料累積中", "Collecting data")); } else { mid(self, top); }
        self.t(if !seg { tr("15 分鐘前", "15 min ago") } else { [tr("3 分鐘前", "3 min ago"), tr("1 小時前", "1 h ago"), tr("24 小時前", "24 h ago")][r] }, 12.0, false, note, x, by); self.r(tr("目前", "Now"), 12.0, false, DIM, x + w, by); self.y += gh + 72.0 + GAP; }
    fn numw(&self, t: &str, px: f32) -> f32 { self.g.size(t, font(Face::Semi, px * self.s)).0 / self.s }
    fn facts(&mut self, kv: &[(&str, String)]) { let h = kv.len().div_ceil(2) as f32 * 40.0 + 16.0; self.card(h, None); for (i, (k, v)) in kv.iter().enumerate() { let (x, q) = (P + I + (i % 2) as f32 * CW / 2.0, self.y + 9.0 + (i / 2) as f32 * 40.0); self.t(k, 12.0, false, DIM, x, q); self.t(&self.cut(v, 14.0, CW / 2.0 - 20.0), 14.0, false, INK, x, q + 16.0); } self.y += h + GAP; }
    fn cpu(&mut self) {
        let (st, d) = (self.st, self.d); self.head("CPU", &CPU_NAME, true); let v = st.cpu.last(); let h = st.view(0); self.big(&format!("{v:.0}%"), hot(v as f64, BLUE), "", &h, 100.0, 66.0, &top(h.max()), true);
        // 核心長條：依核心數自動分排與縮小，每排數量平均
        let n = cpus().max(d.cores.len()); let per = if n <= 16 { n } else if n <= 32 { n.div_ceil(2) } else { 32 }; let rows = n.div_ceil(per); let gap = if per <= 16 { 6.0 } else { 3.0 }; let bh = match rows { 1 => 40.0, 2 => 30.0, _ => 20.0f32 }; let h = 36.0 + rows as f32 * (bh + 6.0) + 8.0; self.card(h, None); let y = self.y; self.t(tr("核心使用率", "Per core"), 12.0, false, DIM, P + I, y + 11.0); if n > 16 { self.r(&n.to_string(), 12.0, false, DIM, P + CW - I, y + 11.0); }
        let bw = (CW - 2.0 * I - (per - 1) as f32 * gap) / per as f32; let r = SMALL.min(bw / 3.0); for i in 0..n { let v = d.cores.get(i).copied().unwrap_or(0.0); let (x, q) = (P + I + (i % per) as f32 * (bw + gap), y + 36.0 + (i / per) as f32 * (bh + 6.0)); self.bx(x, q, bw, bh, r, TRACK); if v > 0.0 { let f = (bh * v / 100.0).max(2.0); self.bx(x, q + bh - f, bw, f, r.min(f / 2.0), hot(v as f64, BLUE)); } } self.y += h + GAP;
        self.facts(&[(tr("使用者", "User"), format!("{:.1}%", d.user)), (tr("系統", "System"), format!("{:.1}%", d.kernel)), (tr("時脈", "Clock"), if d.mhz > 0.0 { format!("{:.2} GHz", d.mhz / 1000.0) } else { "—".into() }), (tr("運作時間", "Uptime"), up()), (tr("處理程序", "Processes"), n0(d.perf.procs)), (tr("執行緒", "Threads"), n0(d.perf.threads))]);
        self.list(tr("CPU 使用率排行", "Top CPU"), &d.cpu, 0, |a| format!("{:.1}%", a.cpu), |a| a.cpu, BLUE);
    }
    fn gpu(&mut self) {
        let (st, d) = (self.st, self.d); let c = &st.card; self.head("GPU", &c.name.replace("NVIDIA GeForce ", ""), true); let (h, hv, ht) = (st.view(1), st.view(2), st.view(6)); let (y, v) = (self.y, format!("{:.0}%", st.gpu.last())); self.big(&v, GREEN, "", &h, 100.0, 66.0, &format!("{}GPU {:.0}% · VRAM {:.0}% · {:.0}°C", tr("最高 ", "Peak "), h.max(), hv.max(), ht.max()), true);
        let q = P + 26.0 + self.numw(&v, 28.0); self.t(&format!("VRAM {:.0}%", st.vram.last()), 12.0, false, TEAL, q, y + 8.0); self.t(&format!("{}{}", tr("溫度 ", "Temp "), st.temp_text()), 12.0, false, ORANGE, q, y + 24.0); self.line(P + I, y + 46.0, CW - 2.0 * I, 66.0, &hv, 100.0, TEAL, false, true); self.line(P + I, y + 46.0, CW - 2.0 * I, 66.0, &ht, 100.0, ORANGE, false, true);
        self.card(52.0, None); let y = self.y; self.t("VRAM", 12.0, false, DIM, P + I, y + 10.0); self.r(&format!("{:.1} / {:.1} GB", c.used, c.total), 12.0, false, INK, P + CW - I, y + 10.0); self.meter(P + I, y + 33.0, CW - 2.0 * I, 6.0, st.vram.last() as f64, GREEN); self.y += 52.0 + GAP;
        let wait = *HAS_SMI && !d.nv; let load = || tr("讀取中", "Loading").to_string();   /* nvidia-smi 剛啟動，還沒有讀數 */
        self.facts(&[(tr("溫度", "Temperature"), st.temp_text()), (tr("耗電", "Power"), if wait { load() } else if d.watt > 0.0 { format!("{:.0} W", d.watt) } else if !*HAS_SMI && c.power > 0.0 { format!("{:.0}% TDP", c.power) } else { "—".into() }), (tr("核心時脈", "Core clock"), if wait { load() } else { mhz(d.clock) }), (tr("VRAM 時脈", "VRAM clock"), if wait && d.mem_clock <= 0.0 { load() } else { mhz(d.mem_clock) }), (tr("風扇", "Fan"), match d.fan { None if wait => load(), None => "—".into(), Some(0.0) => tr("停止", "Stopped").into(), Some(f) => format!("{f:.0}%") }), (tr("可用 VRAM", "VRAM available"), format!("{:.1} GB", c.total - c.used))]);
        self.list(tr("VRAM 使用量排行", "Top VRAM"), &d.vram, 0, |a| gb(a.vram), |a| a.vram, GREEN);
    }
    fn ram(&mut self) {
        let (st, d) = (self.st, self.d); let pg = |v: usize| gb((v * d.perf.page) as f64); let v = st.ram.last(); let h = st.view(3); self.head("RAM", &format!("{}{:.1} GB", tr("總計 ", "Total "), st.ram_total), true); self.big(&format!("{v:.0}%"), hot(v as f64, PURPLE), &format!("{:.1} / {:.1} GB", st.ram_used, st.ram_total), &h, 100.0, 110.0, &top(h.max()), true);
        self.facts(&[(tr("可用", "Available"), format!("{:.1} GB", st.ram_total - st.ram_used)), (tr("快取", "Cached"), pg(d.perf.cache)), (tr("已認可", "Committed"), pg(d.perf.commit)), (tr("認可上限", "Commit limit"), pg(d.perf.limit))]); self.list(tr("RAM 使用量排行", "Top RAM"), &d.mem, 0, |a| gb(a.mem), |a| a.mem, PURPLE);
    }
    fn net(&mut self) {
        let st = self.st; self.head(tr("網路", "Network"), if st.nic_name.is_empty() { tr("未連線", "Not connected") } else { &st.nic_name }, true); let gh = (self.h - P - self.top() - 136.0) / 2.0 - 72.0 - GAP;   // 兩張圖平分剩餘高度
        let (a, b) = (st.view(4), st.view(5)); let best = |v: f32| tr("最高 ", "Peak ").to_string() + &net_rate(v);
        self.big(&format!("↓ {}", net_rate(st.down.last())), TEAL, "", &a, peak(102400.0, &[&a]), gh, &best(a.max()), true); self.big(&format!("↑ {}", net_rate(st.up.last())), ORANGE, "", &b, peak(102400.0, &[&b]), gh, &best(b.max()), true);
        self.facts(&[(tr("累計下載", "Downloaded"), gb(st.down_sum)), (tr("累計上傳", "Uploaded"), gb(st.up_sum)), (tr("連線速度", "Link speed"), st.nic_speed.clone()), (tr("區域 IP 位址", "Local IP"), st.nic_ip.clone()), (tr("下載峰值（3 分鐘）", "Peak download (3 min)"), net_rate(st.down.max())), (tr("上傳峰值（3 分鐘）", "Peak upload (3 min)"), net_rate(st.up.max()))]);
    }
    fn ups(&mut self) {
        let u = &self.st.ups; self.head("UPS", &u.model, true); let y = self.y; if !u.ok { self.card(48.0, None); self.t(tr("未偵測到 UPS", "No UPS detected"), 12.0, false, DIM, P + I, y + 15.0); return; }
        let c = if u.charge <= 25.0 { RED } else if u.online { GREEN } else { ORANGE }; self.card(80.0, None); self.num(&format!("{:.0}%", u.charge), 28.0, c, P + I - 1.5, y + 5.0); self.r(if u.online { tr("市電供應中", "On utility") } else { tr("電池供電中", "On battery") }, 12.0, false, if u.online { DIM } else { ORANGE }, P + CW - I, y + 19.0); self.bx(P + I, y + 54.0, CW - 2.0 * I, 8.0, 4.0, TRACK); self.bx(P + I, y + 54.0, ((CW - 2.0 * I) * u.charge as f32 / 100.0).max(8.0), 8.0, 4.0, c); self.y += 80.0 + GAP;
        let f = |v: f64, k: &str| if v < 0.0 { "—".to_string() } else { format!("{v:.0}{k}") };
        self.facts(&[(tr("預估供電時間", "Est. runtime"), f(u.minutes, tr(" 分鐘", " min"))), (tr("電池狀態", "Battery"), if u.charging { tr("充電中", "Charging") } else if !u.online { tr("放電中", "Discharging") } else if u.charge >= 100.0 { tr("已充滿", "Full") } else { tr("待機", "Standby") }.into()), (tr("輸出功率", "Output"), f(u.watt, " W")), (tr("負載", "Load"), f(u.load, "%")), (tr("輸入電壓", "Input voltage"), f(u.vin, " V")), (tr("輸出電壓", "Output voltage"), f(u.vout, " V"))]);
        self.big(&f(u.load, "%"), hot(u.load, BLUE), tr("負載", "Load"), &self.st.load, 100.0, self.h - P - self.y - 72.0, "", false);
    }
    fn usb(&mut self) {
        let mut l: Vec<&UsbDev> = self.d.usb.iter().collect(); l.sort_by_key(|a| a.hub); self.head("USB", &format!("{}{}", l.iter().filter(|a| !a.hub).count(), tr(" 個裝置", " devices")), true); let full = self.h - P - self.y; self.card(if self.look == FRAME { full } else { full.min(10.0 + 42.0 * l.len().max(1) as f32) }, None); let mut q = self.y + 10.0; if l.is_empty() { self.t(tr("讀取中…", "Loading…"), 12.0, false, DIM, P + I, q); } let s = self.s;
        for (i, a) in l.iter().enumerate() { if q + 40.0 > self.h - P { break; } if i > 0 { self.g.line(&Pen::new(al(22, WHITE), 1.0), (P + I) * s, (q - 5.0) * s, (P + CW - I) * s, (q - 5.0) * s); } let k = if a.hub { tr("集線器", "Hub") } else if a.kind == a.name { "" } else if EN.load(Relaxed) && a.kind == "USB 輸入裝置" { "USB Input Device" } else { &a.kind }; self.t(&self.cut(&a.name, 14.0, 220.0), 14.0, false, INK, P + I, if k.is_empty() { q + 7.5 } else { q }); self.t(&self.cut(k, 12.0, 220.0), 12.0, false, DIM, P + I, q + 18.0); self.r(a.speed, 12.0, false, TEAL, P + CW - I, q + 8.0); q += 42.0; }
    }
    fn dsk(&mut self) {
        let sp = if self.look == FRAME { 8.0 } else { GAP }; let ds = &self.st.disks; self.head(tr("磁碟", "Drives"), &format!("{}{}", ds.len(), tr(" 部磁碟", " drives")), true); let ch = ((self.h - P - self.top() + sp) / ds.len().max(1) as f32 - sp).clamp(74.0, 98.0); let o = (ch - 74.0) / 3.0;
        for k in order(ds) { let y = self.y; if y + ch > self.h - P { break; } self.card(ch, None); let x = P + I; let (r1, r2) = (y + 7.0 + o / 2.0, y + 28.0 + o); let r3 = r2 + 7.0; let r4 = r3 + 16.0 + o; let nm = dname(k); self.t(&nm, 14.0, true, INK, x, r1 - 1.0); let w = self.wd(&nm, 14.0, true); self.t(&self.cut(&k.model, 12.0, 175.0 - w), 12.0, false, DIM, x + w + 8.0, r1 + 1.0);
            self.r(&format!("{}{}", k.bus, k.temp.map_or(String::new(), |t| format!("   {t}°C"))), 12.0, false, if k.temp.is_some_and(|t| t >= 65) { RED } else { DIM }, P + CW - I, r1 + 1.0); let u = pct(k); self.meter(x, r2, 196.0, 5.0, u, TEAL); self.t(&if k.total > 0.0 { format!("{}{} / {}", tr("可用 ", "Free "), gb(k.total - k.used), gb(k.total)) } else { gb(k.size as f64) }, 12.0, false, hot(u, DIM), x, r3);
            self.t(&self.cut(&format!("{}{}{}{}", tr("讀取 ", "Read "), rate(k.rbps), tr("  寫入 ", "  Write "), rate(k.wbps)), 12.0, 202.0), 12.0, false, if k.rbps + k.wbps < IDLE { FAINT } else { INK }, x, r4); let (gx, gw, m, gt) = (P + 228.0, CW - 228.0 - I, peak(1048576.0, &[&k.r, &k.w]), r2 - 2.0); let gb_ = r4 - 2.0 - gt; self.base(gx, gt, gw, gb_); self.line(gx, gt, gw, gb_, &k.r, m, TEAL, true, true); self.line(gx, gt, gw, gb_, &k.w, m, ORANGE, false, true); self.r(&format!("{}{:.0}%", tr("使用率 ", "Active "), k.busy), 12.0, false, hot(k.busy, DIM), P + CW - I, r4); self.y += ch + sp; }
    }
}
// ---- 工具列上的圓環 ----
pub const BAR_H: f32 = 44.0; const DIA: f32 = 37.0; const NET: f32 = 98.0; const RING: u32 = al(60, WHITE); pub const RINGS: [(&str, &str); 5] = [("網速", "Net"), ("CPU", "CPU"), ("GPU", "GPU"), ("VRAM", "VRAM"), ("RAM", "RAM")];
pub fn ring_ok(st: &Stats, k: u8) -> bool { st.has_gpu() || k != 2 && k != 3 }
// 游標下是哪一個圓環
pub fn ring_at(show: &[u8], compact: bool, x: f32) -> u8 { let mut q = 3.0; for k in show { q += if compact { 42.0 } else if *k == 0 { NET } else { 82.0 }; if x < q { return *k; } } *show.last().unwrap_or(&1) }
pub fn ring_mid(show: &[u8], compact: bool, k: u8) -> f32 { let mut q = 3.0; for x in show { let w = if compact { 42.0 } else if *x == 0 { NET } else { 82.0 }; if *x == k { return q + w / 2.0; } q += w; } q }
// 滑鼠停留在圓環上時顯示的數值；min 為目前寬度，數字變動時視窗不會忽大忽小
pub fn tip(st: &Stats, k: u8, s: f32, min: i32, glass: bool) -> Layer { let top = |h: &Hist| format!("{:.0}%", h.max()); let peak = tr("3 分鐘最高", "3 min peak"); let usage = tr("使用率", "Usage"); let free = tr("可用", "Available");
    let l: Vec<(&str, String)> = match k { 0 => vec![(tr("下載", "Download"), net_rate(st.down.last())), (tr("上傳", "Upload"), net_rate(st.up.last())), (tr("連線速度", "Link speed"), st.nic_speed.clone())], 1 => vec![(usage, format!("{:.0}%", st.cpu.last())), (peak, top(&st.cpu))], 2 => vec![(usage, format!("{:.0}%", st.gpu.last())), (peak, top(&st.gpu)), (tr("溫度", "Temperature"), st.temp_text())], 3 => vec![(tr("已使用", "Used"), format!("{:.1} / {:.1} GB", st.card.used, st.card.total)), (free, format!("{:.1} GB", st.card.total - st.card.used))], _ => vec![(tr("已使用", "Used"), format!("{:.1} / {:.1} GB", st.ram_used, st.ram_total)), (free, format!("{:.1} GB", st.ram_total - st.ram_used))] };
    let f = font(face(false), 12.0 * s); let t = Layer::new(1, 1); let g = G::on(&t); let wide = |f2: fn(&(&str, String)) -> String| l.iter().map(|x| g.size(&f2(x), f).0).fold(0.0, f32::max); let wd = (wide(|x| x.0.to_string()) + wide(|x| x.1.clone()) + 42.0 * s).ceil() as i32; drop(g);
    let o = Layer::new(wd.max(min), ((l.len() as f32 * 20.0 + 14.0) * s) as i32); { let g = G::on(&o); g.clear(if glass { al(10, WHITE) } else { BG }); for (i, (a, b)) in l.iter().enumerate() { let y = (8.0 + 20.0 * i as f32) * s; g.text(a, f, DIM, 12.0 * s, y); g.text_r(b, f, INK, o.w as f32 - 12.0 * s, y); } } o }
pub fn bar_w(show: &[u8], compact: bool) -> f32 { if compact { 6.0 + 42.0 * show.len() as f32 } else { 2.0 + show.iter().map(|k| if *k == 0 { NET } else { 82.0 }).sum::<f32>() } }
// 使用者選的項目；空間不足時依序省略網速、RAM、VRAM、GPU
pub fn rings(st: &Stats, mask: u8, compact: bool, room: f32) -> Vec<u8> { let mut v: Vec<u8> = (0..5).filter(|k| mask >> k & 1 == 1 && ring_ok(st, *k)).collect(); if v.is_empty() { v.push(1); } for k in [0, 4, 3, 2] { if v.len() > 1 && bar_w(&v, compact) > room { v.retain(|x| *x != k); } } v }
pub static LIGHT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);   // 淺色工具列：改用深色文字與較深的色彩
pub fn bar(st: &Stats, s: f32, solid: bool, show: &[u8], compact: bool, hover: bool) -> Layer {
    let light = LIGHT.load(Relaxed) && !solid; let (ink, dim, ring) = if light { (0xFF1A1A1E, 0xFF45454C, 0x46000000) } else { (INK, DIM, RING) }; let tone = |c: u32| if light { 0xFF000000 | [16, 8, 0].iter().fold(0, |a, n| a | ((c >> n & 255) * 11 / 20) << n) } else { c };
    let l = Layer::new((bar_w(show, compact) * s) as i32, (BAR_H * s) as i32); { let g = G::on(&l); g.clear(0x01000000); if solid || hover { g.fill(&Path::round(0.0, 0.0, l.w as f32 - 1.0, l.h as f32 - 1.0, 2.0 * SMALL * s), &Brush::solid(if solid { 0xE11C1C1F } else { if light { al(20, 0) } else { al(26, WHITE) } })); }
        let val = |k: u8| match k { 1 => (st.cpu.last(), BLUE), 2 => (st.gpu.last(), GREEN), 3 => (st.vram.last(), TEAL), _ => (st.ram.last(), PURPLE) }; let val = |k: u8| { let (v, c) = val(k); (v, tone(c)) }; let (teal, orange, red) = (tone(TEAL), tone(ORANGE), tone(RED));
        let arc = |cx: f32, from: f32, sweep: f32, c: u32| g.arc(&Pen::new(c, 2.8 * s).caps(true), cx, BAR_H * s / 2.0, (DIA / 2.0 - 1.5) * s, from, sweep); let mid = |t: &str, px: f32, c: u32, cx: f32, top: f32| { let f = font(Face::Semi, px * s); g.text(t, f, c, cx - g.size(t, f).0 / 2.0, BAR_H * s / 2.0 + top * s); };
        if compact { let mut cx = 24.0 * s; for &k in show { if k == 0 { let log = |v: f32| if v < 1024.0 { 0.0 } else { ((v / 1024.0).log10() / 5.0).min(1.0) }; let (up, dn) = (st.up.last(), st.down.last());   // 對數刻度：1 KB/s 到 100 MB/s；上半圈下載、下半圈上傳
                arc(cx, 189.0, 162.0, ring); arc(cx, 171.0, -162.0, ring); arc(cx, 189.0, 162.0 * log(dn), teal); arc(cx, 171.0, -162.0 * log(up), orange); let px = |t: &str| if t.len() > 4 { 8.5 } else { 10.0 }; let (a, b) = (net_short(dn), net_short(up)); mid(&a, px(&a), teal, cx, -13.5); mid(&b, px(&b), orange, cx, -0.5); }
            else { let (v, c) = val(k); let h = v >= 90.0 && k != 2; let c = if h { red } else { c }; arc(cx, 0.0, 360.0, ring); arc(cx, -90.0, 3.6 * v.clamp(0.0, 100.0), c); mid(&format!("{v:.0}"), 14.0, if h { red } else { ink }, cx, -13.0); mid(RINGS[k as usize].1, 7.5, c, cx, 3.5); } cx += 42.0 * s; }
        } else { let (small, big) = (font(face(false), 12.0 * s), font(face(true), 14.0 * s)); let mut x = 8.0 * s; for &k in show { if k == 0 { for (a, h, c, y) in [("↓", &st.down, teal, 5.0), ("↑", &st.up, orange, 22.0)] { g.text(a, small, c, x, y * s); g.text_r(&net_rate(h.last()), small, ink, x + 84.0 * s, y * s); } x += NET * s; continue; }
            let (v, c) = val(k); let h = v >= 90.0 && k != 2; let r = (28.0 - 3.6) / 2.0 * s; g.arc(&Pen::new(ring, 3.6 * s), x + 14.0 * s, 22.0 * s, r, 0.0, 360.0); if v >= 0.5 { g.arc(&Pen::new(if h { red } else { c }, 3.6 * s).caps(true), x + 14.0 * s, 22.0 * s, r, -90.0, (3.6 * v).min(360.0)); } g.text(RINGS[k as usize].1, small, dim, x + 35.0 * s, 5.0 * s); g.text(&format!("{v:.0}%"), big, if h { red } else { ink }, x + 35.0 * s, 19.0 * s); x += 82.0 * s; } } } l
}
