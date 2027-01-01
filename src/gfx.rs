// GDI+ 繪圖包裝
use crate::win::*; use std::{cell::RefCell, collections::HashMap, sync::atomic::{AtomicBool, AtomicU8, Ordering::Relaxed}};
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct RF { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl RF { pub fn has(&self, x: f32, y: f32) -> bool { x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h } }
#[repr(C)] #[derive(Clone, Copy)] pub struct PF { pub x: f32, pub y: f32 }
type P = usize;
#[link(name = "tb_gdiplus")] extern "system" {
    fn GdiplusStartup(t: *mut usize, i: *const [usize; 3], o: usize) -> i32; fn GdipCreateBitmapFromScan0(w: i32, h: i32, st: i32, f: i32, b: *mut u8, o: *mut P) -> i32; fn GdipGetImageGraphicsContext(i: P, g: *mut P) -> i32; fn GdipDeleteGraphics(g: P) -> i32; fn GdipDisposeImage(i: P) -> i32;
    fn GdipGraphicsClear(g: P, c: u32) -> i32; fn GdipSetSmoothingMode(g: P, m: i32) -> i32; fn GdipSetTextRenderingHint(g: P, m: i32) -> i32;
    fn GdipCreateSolidFill(c: u32, b: *mut P) -> i32; fn GdipDeleteBrush(b: P) -> i32; fn GdipCreateLineBrushFromRectWithAngle(r: *const RF, a: u32, b: u32, an: f32, sc: i32, w: i32, o: *mut P) -> i32;
    fn GdipSetPenDashStyle(p: P, d: i32) -> i32; fn GdipCreatePen1(c: u32, w: f32, u: i32, p: *mut P) -> i32; fn GdipDeletePen(p: P) -> i32; fn GdipSetPenStartCap(p: P, c: i32) -> i32; fn GdipSetPenEndCap(p: P, c: i32) -> i32; fn GdipSetPenLineJoin(p: P, c: i32) -> i32;
    fn GdipDrawImageRectI(g: P, i: P, x: i32, y: i32, w: i32, h: i32) -> i32; fn GdipDrawArc(g: P, p: P, x: f32, y: f32, w: f32, h: f32, a: f32, s: f32) -> i32; fn GdipFillEllipse(g: P, b: P, x: f32, y: f32, w: f32, h: f32) -> i32; fn GdipDrawLine(g: P, p: P, a: f32, b: f32, c: f32, d: f32) -> i32; fn GdipFillPath(g: P, b: P, p: P) -> i32; fn GdipDrawPath(g: P, pen: P, p: P) -> i32;
    fn GdipCreatePath(m: i32, p: *mut P) -> i32; fn GdipDeletePath(p: P) -> i32; fn GdipClonePath(p: P, o: *mut P) -> i32; fn GdipAddPathArc(p: P, x: f32, y: f32, w: f32, h: f32, a: f32, s: f32) -> i32; fn GdipAddPathBezier(p: P, a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32) -> i32; fn GdipAddPathLine(p: P, a: f32, b: f32, c: f32, d: f32) -> i32; fn GdipClosePathFigure(p: P) -> i32;
    fn GdipCreateFontFamilyFromName(n: *const u16, c: P, f: *mut P) -> i32; fn GdipGetGenericFontFamilySansSerif(f: *mut P) -> i32; fn GdipCreateFont(f: P, em: f32, st: i32, u: i32, o: *mut P) -> i32; fn GdipStringFormatGetGenericTypographic(f: *mut P) -> i32;
    fn GdipDrawString(g: P, s: *const u16, n: i32, f: P, r: *const RF, sf: P, b: P) -> i32; fn GdipMeasureString(g: P, s: *const u16, n: i32, f: P, r: *const RF, sf: P, o: *mut RF, c: *mut i32, l: *mut i32) -> i32; #[cfg(feature = "dev")] fn GdipSaveImageToFile(i: P, f: *const u16, c: *const Guid, e: usize) -> i32;
}
// 低飽和色；ACCENT 為開關與選取底色
pub const BLUE: u32 = 0xFF84B0E6; pub const GREEN: u32 = 0xFF88C8A0; pub const PURPLE: u32 = 0xFFB4A4DE; pub const ORANGE: u32 = 0xFFE6B886; pub const TEAL: u32 = 0xFF82C4CA; pub const RED: u32 = 0xFFEE807A; pub const ACCENT: u32 = 0xFF3F74B5; pub const DANGER: u32 = 0xFFC42B1C;
const NEAR: u32 = 120; const FAR: u32 = 105;   // 兩層文字陰影的最深程度
pub const INK: u32 = 0xFFF6F6F8; pub const DIM: u32 = 0xFFE4E4EA; pub const FAINT: u32 = 0xFFDADAE0; pub const WHITE: u32 = 0xFFFFFFFF;
pub const BIG: f32 = 12.0; pub const SMALL: f32 = 6.0;   // 圓角：卡片 12，列與小圖示底 6；視窗外框由系統繪製
pub const fn al(a: u32, c: u32) -> u32 { a << 24 | c & 0xFFFFFF }
pub static EN: AtomicBool = AtomicBool::new(false); pub static LANG: AtomicU8 = AtomicU8::new(0);   // 0 自動、1 中文、2 English
pub fn set_lang(m: u8) { LANG.store(m, Relaxed); EN.store(m == 2 || m == 0 && unsafe { GetUserDefaultUILanguage() } & 0x3FF != 4, Relaxed); }
pub fn tr<'a>(zh: &'a str, en: &'a str) -> &'a str { if EN.load(Relaxed) { en } else { zh } }
pub fn start() { let mut t = 0; let i = [1usize, 0, 0]; unsafe { GdiplusStartup(&mut t, &i, 0); } }

pub struct Path(P); impl Drop for Path { fn drop(&mut self) { unsafe { GdipDeletePath(self.0); } } }
impl Path {
    pub fn new() -> Path { let mut p = 0; unsafe { GdipCreatePath(0, &mut p); } Path(p) }
    pub fn round(x: f32, y: f32, w: f32, h: f32, d: f32) -> Path { let p = Path::new(); unsafe { GdipAddPathArc(p.0, x, y, d, d, 180.0, 90.0); GdipAddPathArc(p.0, x + w - d, y, d, d, 270.0, 90.0); GdipAddPathArc(p.0, x + w - d, y + h - d, d, d, 0.0, 90.0); GdipAddPathArc(p.0, x, y + h - d, d, d, 90.0, 90.0); GdipClosePathFigure(p.0); } p }
    pub fn curve(pts: &[PF]) -> Path { let p = Path::new(); for q in pts.windows(2) { let m = (q[0].x + q[1].x) / 2.0; unsafe { GdipAddPathBezier(p.0, q[0].x, q[0].y, m, q[0].y, m, q[1].y, q[1].x, q[1].y); } } p }   // 平滑但不會超出實際數值
    pub fn area(&self, x1: f32, x0: f32, bottom: f32) -> Path { let mut o = 0; unsafe { GdipClonePath(self.0, &mut o); GdipAddPathLine(o, x1, bottom, x0, bottom); GdipClosePathFigure(o); } Path(o) }
}
pub struct Brush(P); impl Drop for Brush { fn drop(&mut self) { unsafe { GdipDeleteBrush(self.0); } } }
impl Brush { pub fn solid(c: u32) -> Brush { let mut b = 0; unsafe { GdipCreateSolidFill(c, &mut b); } Brush(b) } pub fn grad(x: f32, y: f32, w: f32, h: f32, a: u32, b: u32, ang: f32) -> Brush { let mut o = 0; unsafe { GdipCreateLineBrushFromRectWithAngle(&RF { x, y, w, h }, a, b, ang, 0, 0, &mut o); } Brush(o) } }
pub struct Pen(P); impl Drop for Pen { fn drop(&mut self) { unsafe { GdipDeletePen(self.0); } } }
impl Pen { pub fn dash(self) -> Pen { unsafe { GdipSetPenDashStyle(self.0, 1); } self } pub fn new(c: u32, w: f32) -> Pen { let mut p = 0; unsafe { GdipCreatePen1(c, w, 0, &mut p); } Pen(p) } pub fn caps(self, end: bool) -> Pen { unsafe { GdipSetPenStartCap(self.0, 2); GdipSetPenLineJoin(self.0, 2); if end { GdipSetPenEndCap(self.0, 2); } } self } }

#[derive(Clone, Copy, PartialEq, Eq, Hash)] pub enum Face { Zh, ZhB, En, Semi, Icon }
pub fn face(bold: bool) -> Face { match (EN.load(Relaxed), bold) { (false, false) => Face::Zh, (false, true) => Face::ZhB, (true, false) => Face::En, (true, true) => Face::Semi } }
thread_local! { static FONTS: RefCell<HashMap<(Face, u32), P>> = RefCell::new(HashMap::new()); static FMT: P = { let mut f = 0; unsafe { GdipStringFormatGetGenericTypographic(&mut f); } f }; }
pub fn font(f: Face, px: f32) -> P { FONTS.with(|m| *m.borrow_mut().entry((f, px.to_bits())).or_insert_with(|| unsafe {
    let names: &[&str] = match f { Face::Zh | Face::ZhB => &["Microsoft JhengHei UI"], Face::En => &["Segoe UI Variable Text", "Segoe UI"], Face::Semi => &["Segoe UI Variable Display Semib", "Segoe UI Semibold", "Segoe UI"], Face::Icon => &["Segoe Fluent Icons", "Segoe MDL2 Assets"] };   // 圖示字型：Windows 11 為 Fluent，Windows 10 為 MDL2
    let (mut fam, mut o) = (0, 0); if !names.iter().any(|n| GdipCreateFontFamilyFromName(w(n).as_ptr(), 0, &mut fam) == 0) { GdipGetGenericFontFamilySansSerif(&mut fam); } GdipCreateFont(fam, px, (f == Face::ZhB) as i32, 2, &mut o); o })) }

pub struct G { g: P, img: P } impl Drop for G { fn drop(&mut self) { unsafe { GdipDeleteGraphics(self.g); GdipDisposeImage(self.img); } } }
impl G {
    pub fn on(l: &Layer) -> G { let (mut img, mut g) = (0, 0); unsafe { GdipCreateBitmapFromScan0(l.w, l.h, l.w * 4, 0xE200B, l.bits, &mut img); GdipGetImageGraphicsContext(img, &mut g); GdipSetSmoothingMode(g, 4); GdipSetTextRenderingHint(g, 3); } G { g, img } }
    #[cfg(feature = "dev")] pub fn save(&self, f: &str) { unsafe { GdipSaveImageToFile(self.img, w(f).as_ptr(), &Guid(0x557cf406, 0x1a04, 0x11d3, [0x9a, 0x73, 0, 0, 0xf8, 0x1e, 0xf3, 0x2e]), 0); } }
    pub fn clear(&self, c: u32) { unsafe { GdipGraphicsClear(self.g, c); } }
    pub fn fill(&self, p: &Path, b: &Brush) { unsafe { GdipFillPath(self.g, b.0, p.0); } } pub fn stroke(&self, p: &Path, n: &Pen) { unsafe { GdipDrawPath(self.g, n.0, p.0); } }
    pub fn soft(&self, on: bool) { unsafe { GdipSetTextRenderingHint(self.g, if on { 4 } else { 3 }); } }
    pub fn line(&self, n: &Pen, a: f32, b: f32, c: f32, d: f32) { unsafe { GdipDrawLine(self.g, n.0, a, b, c, d); } } pub fn dot(&self, c: u32, x: f32, y: f32, r: f32) { let b = Brush::solid(c); unsafe { GdipFillEllipse(self.g, b.0, x - r, y - r, 2.0 * r, 2.0 * r); } }
    pub fn image(&self, i: &crate::icons::Icon, x: i32, y: i32) { let mut b = 0; unsafe { GdipCreateBitmapFromScan0(i.px, i.px, i.px * 4, 0xE200B, i.bits.as_ptr() as *mut u8, &mut b); GdipDrawImageRectI(self.g, b, x, y, i.px, i.px); GdipDisposeImage(b); } }
    // 弧度極小時 GDI+ 會誤報錯誤，因此至少畫 2 度
    pub fn arc(&self, n: &Pen, cx: f32, cy: f32, r: f32, from: f32, mut sweep: f32) { if sweep == 0.0 { return; } if sweep.abs() < 2.0 { sweep = 2.0 * sweep.signum(); } unsafe { GdipDrawArc(self.g, n.0, cx - r, cy - r, 2.0 * r, 2.0 * r, from, sweep); } }
    pub fn size(&self, t: &str, f: P) -> (f32, f32) { let u: Vec<u16> = t.encode_utf16().collect(); let (mut o, mut a, mut b) = (RF::default(), 0, 0); unsafe { GdipMeasureString(self.g, u.as_ptr(), u.len() as i32, f, &RF { x: 0.0, y: 0.0, w: 9999.0, h: 999999.0 }, FMT.with(|f| *f), &mut o, &mut a, &mut b); } (o.w, o.h) }
    pub fn text(&self, t: &str, f: P, c: u32, x: f32, y: f32) { let u: Vec<u16> = t.encode_utf16().collect(); let b = Brush::solid(c); unsafe { GdipDrawString(self.g, u.as_ptr(), u.len() as i32, f, &RF { x, y, w: 0.0, h: 0.0 }, FMT.with(|f| *f), b.0); } }
    pub fn text_r(&self, t: &str, f: P, c: u32, r: f32, y: f32) { self.text(t, f, c, r - self.size(t, f).0, y); }
}
// 帶透明度的點陣圖：GDI+ 直接畫在記憶體上，再貼到視窗
pub struct Layer { pub dc: H, bmp: H, old: H, pub w: i32, pub h: i32, bits: *mut u8 }
impl Layer {
    pub fn new(w: i32, h: i32) -> Layer { let (w, h) = (w.max(1), h.max(1)); let i = BmpInfo { cb: 40, w, h: -h, planes: 1, bits: 32, comp: 0, size: 0, x: 0, y: 0, used: 0, imp: 0, pal: 0 }; let mut bits = std::ptr::null_mut(); unsafe { let bmp = CreateDIBSection(0, &i, 0, &mut bits, 0, 0); assert!(bmp != 0, "CreateDIBSection"); let dc = CreateCompatibleDC(0); let old = SelectObject(dc, bmp); Layer { dc, bmp, old, w, h, bits } } }
    pub fn zero(&self) { self.fill(0); }
    pub fn fill(&self, v: u8) { unsafe { GdiFlush(); std::ptr::write_bytes(self.bits, v, (self.w * self.h * 4) as usize); } }
    pub fn pixels(&self) -> Vec<u32> { unsafe { GdiFlush(); std::slice::from_raw_parts(self.bits as *const u32, (self.w * self.h) as usize).to_vec() } }
    // 只貼上來源的一塊範圍
    pub fn part(&self, src: &Layer, from: Rect, x: i32, y: i32, a: f32) { let r = Rect { l: from.l.max(0), t: from.t.max(0), r: from.r.min(src.w), b: from.b.min(src.h) }; if a <= 0.0 || r.w() <= 0 || r.h() <= 0 { return; } let b = Blend { op: 0, flags: 0, alpha: (255.0 * a.min(1.0)) as u8, format: 1 }; unsafe { AlphaBlend(self.dc, x + r.l - from.l, y + r.t - from.t, r.w(), r.h(), src.dc, r.l, r.t, r.w(), r.h(), b); } }
    // 兩張同大小的圖按比例混合；相同的部分不會變淡
    pub fn mix(&self, a: &Layer, b: &Layer, q: f32) { unsafe { GdiFlush(); } let n = (self.w * self.h) as usize; let q = (q.clamp(0.0, 1.0) * 256.0) as u32; let p = 256 - q; let (o, a, b) = unsafe { (std::slice::from_raw_parts_mut(self.bits as *mut u32, n), std::slice::from_raw_parts(a.bits as *const u32, n), std::slice::from_raw_parts(b.bits as *const u32, n)) };
        for ((o, a), b) in o.iter_mut().zip(a).zip(b) { *o = if a == b { *a } else { (((a & 0xFF00FF) * p + (b & 0xFF00FF) * q) >> 8 & 0xFF00FF) | ((a >> 8 & 0xFF00FF) * p + (b >> 8 & 0xFF00FF) * q) & 0xFF00FF00 }; } }
    pub fn put(&self, src: &Layer, x: i32, a: f32) { if a <= 0.0 { return; } let b = Blend { op: 0, flags: 0, alpha: (255.0 * a.min(1.0)) as u8, format: 1 }; unsafe { AlphaBlend(self.dc, x, 0, src.w, src.h, src.dc, 0, 0, src.w, src.h, b); } }
    // 透明樣式：在文字與圖表後面加上柔和的陰影，桌布較亮時也看得清楚
    // 透明樣式的文字陰影：緊貼筆畫、略往下的細陰影，加上一層大範圍的柔和暗暈
    pub fn shadow(&self, s: f32, lite: bool) { let tint = if lite { 0x01010101 } else { 0x01000000 };   // 深色字配白色暗暈
        unsafe { GdiFlush(); } let (w, h) = (self.w, self.h); let px = unsafe { std::slice::from_raw_parts_mut(self.bits as *mut u32, (w * h) as usize) }; let src: Vec<u32> = px.iter().map(|p| (p >> 24) << 8).collect();
        let blur = |r: i32| { let mut a = src.clone(); for (n, m, dn, dm) in [(h, w, w, 1), (w, h, 1, w), (h, w, w, 1), (w, h, 1, w)] { let mut line = vec![0u32; m as usize]; for i in 0..n { let at = |j: i32| (i * dn + j * dm) as usize; let mut sum: u32 = (0..r.min(m)).map(|j| a[at(j)]).sum(); for j in 0..m { if j + r < m { sum += a[at(j + r)]; } if j > r { sum -= a[at(j - r - 1)]; } line[j as usize] = sum / (2 * r + 1) as u32; } for j in 0..m { a[at(j)] = line[j as usize]; } } } a };
        let (near, far) = (blur((0.5 * s).round().max(1.0) as i32), blur((5.0 * s) as i32)); let down = (0.75 * s).round().max(1.0) as i32 * w; let t = |v: u32, gain: u32, top: u32| ((v * gain) >> 11).min(255) * top / 255;
        for (i, p) in px.iter_mut().enumerate() { let n = if i as i32 >= down { near[i - down as usize] } else { 0 }; let (n, f) = (t(n, 10, NEAR), t(far[i], 20, FAR)); let a = n + f * (255 - n) / 255; *p += a * (255 - (*p >> 24)) / 255 * tint; } }
    pub fn show(&self, dc: H) { unsafe { BitBlt(dc, 0, 0, self.w, self.h, self.dc, 0, 0, 0xCC0020); } }
    pub fn to_window(&self, h: H) { unsafe { let d = GetDC(h); self.show(d); ReleaseDC(h, d); } }
}
impl Drop for Layer { fn drop(&mut self) { unsafe { SelectObject(self.dc, self.old); DeleteObject(self.bmp); DeleteDC(self.dc); } } }
// 圓角、細框與毛玻璃：由系統（DWM）模糊背景，這裡只給深色色調
pub fn glass(h: H, tip: bool) -> bool { unsafe { DwmSetWindowAttribute(h, 33, &if tip { 3 } else { 2 }, 4); DwmSetWindowAttribute(h, 34, &0x8C8680, 4); if !setting("EnableTransparency", 1) { return false; } let mut a = Accent { state: 4, flags: 2, color: 0x80201C1A, anim: 0 }; let mut d = Wca { attr: 19, data: &mut a, size: 16 }; SetWindowCompositionAttribute(h, &mut d) != 0 } }
pub fn cloak(h: H, on: bool) { unsafe { DwmSetWindowAttribute(h, 13, &(on as i32), 4); } }
// 個人化設定的開關；關閉「透明效果」時改用不透明底色
pub fn setting(name: &str, default: u32) -> bool { let (mut v, mut n) = (default, 4u32); unsafe { RegGetValueW(0x80000001u32 as i32 as isize, w(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize").as_ptr(), w(name).as_ptr(), 0x10, std::ptr::null_mut(), &mut v as *mut u32 as *mut u8, &mut n); } v != 0 }
// 動畫時間與曲線：依 Windows 設計規範。enter 為進入、leave 為離開、shift 為既有元素移動
pub const FADE: f32 = 83.0; pub const FAST: u32 = 167; pub const NORMAL: u32 = 250;
pub fn enter(t: f32) -> f32 { let s = t.cbrt(); s * s * (3.0 - 2.0 * s) }
pub fn leave(t: f32) -> f32 { let s = 1.0 - (1.0 - t).cbrt(); s * s * (3.0 - 2.0 * s) }
pub fn shift(t: f32) -> f32 { let (mut a, mut b) = (0.0f32, 1.0f32); for _ in 0..14 { let s = (a + b) / 2.0; if 1.65 * s * (1.0 - s) * (1.0 - s) + s * s * s < t { a = s } else { b = s } } let s = a; 1.65 * s * (1.0 - s) * (1.0 - s) + 3.0 * s * s * (1.0 - s) + s * s * s }
// 淡出與淡入各 83 毫秒
pub fn cross(t: f32, ms: u32) -> (f32, f32) { let x = t * ms as f32; ((1.0 - x / FADE).max(0.0), ((x - FADE / 2.0) / FADE).clamp(0.0, 1.0)) }
// 系統關閉「動畫效果」時直接顯示結果
pub fn run(ms: u32, mut f: impl FnMut(f32)) { let mut on = 1i32; unsafe { SystemParametersInfoW(0x1042, 0, &mut on as *mut i32 as *mut _, 0); } if on == 0 { return f(1.0); } let t0 = std::time::Instant::now(); loop { unsafe { DwmFlush(); } let t = (t0.elapsed().as_millis() as f32 / ms as f32).min(1.0); f(t); if t >= 1.0 { break; } } }
// 螢幕上某個範圍的平均亮度（0～255）；只縮成 8×8 的色塊計算，不保留畫面
pub fn bright(r: Rect) -> u32 { let l = Layer::new(8, 8); unsafe { let d = GetDC(0); SetStretchBltMode(l.dc, 4); StretchBlt(l.dc, 0, 0, 8, 8, d, r.l, r.t, r.w(), r.h(), 0xCC0020); ReleaseDC(0, d); GdiFlush(); let px = std::slice::from_raw_parts(l.bits as *const u32, 64); px.iter().map(|p| ((p >> 16 & 255) * 54 + (p >> 8 & 255) * 183 + (p & 255) * 19) >> 8).sum::<u32>() / 64 } }
