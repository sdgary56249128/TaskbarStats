// 任意圓角的毛玻璃：由系統的 Windows.UI.Composition 模糊背景並裁成圓角，內容放在上層的子視窗
use crate::{gfx::*, win::*}; use std::{cell::RefCell, ffi::c_void, ptr::null_mut, sync::OnceLock};
type U = *mut c_void; pub type Shape = (f32, f32, f32, f32, f32, f32);   // x、y、寬、高、圓角、不透明度
#[repr(C)] #[derive(Clone, Copy)] struct V2(f32, f32);
#[repr(C)] #[derive(Clone, Copy)] struct V3(f32, f32, f32);
#[repr(C)] struct Dq(u32, u32, u32);
struct O(U); unsafe impl Send for O {} unsafe impl Sync for O {}   // 這些物件可跨執行緒使用
impl Drop for O { fn drop(&mut self) { if !self.0.is_null() { unsafe { let v = *(self.0 as *const *const usize); let f: unsafe extern "system" fn(U) -> u32 = std::mem::transmute(*v.add(2)); f(self.0); } } } }
#[link(name = "tb_combase")] unsafe extern "system" { fn RoInitialize(t: u32) -> i32; fn WindowsCreateString(s: *const u16, n: u32, o: *mut U) -> i32; fn WindowsDeleteString(s: U) -> i32; fn RoGetActivationFactory(s: U, g: *const Guid, o: *mut U) -> i32; fn RoActivateInstance(s: U, o: *mut U) -> i32; }
#[link(name = "tb_coremessaging")] unsafe extern "system" { fn CreateDispatcherQueueController(o: Dq, c: *mut U) -> i32; }
// 依編號呼叫介面的函式；失敗就離開，由呼叫端改用一般的毛玻璃
macro_rules! call { ($p:expr, $i:expr, ($($t:ty),*), $($a:expr),*) => {{ let keep = &$p; let p: U = keep.0; let v = *(p as *const *const usize); let f: unsafe extern "system" fn(U $(, $t)*) -> i32 = std::mem::transmute(*v.add($i)); if f(p $(, $a)*) < 0 { return None; } }} }
macro_rules! get { ($p:expr, $i:expr) => {{ let mut o = O(null_mut()); call!($p, $i, (*mut U), &mut o.0); o }}; ($p:expr, $i:expr, ($($t:ty),*), $($a:expr),*) => {{ let mut o = O(null_mut()); call!($p, $i, ($($t,)* *mut U), $($a,)* &mut o.0); o }} }
fn qi(p: &O, g: &Guid) -> Option<O> { unsafe { Some(get!(p, 0, (*const Guid), g as *const Guid)) } }
const COMP: Guid = Guid(3020147280, 32652, 20099, [152, 95, 204, 69, 6, 0, 54, 216]); const COMP3: Guid = Guid(3386740464, 28337, 20028, [166, 88, 103, 93, 156, 100, 212, 171]); const COMP5: Guid = Guid(1223307693, 32717, 16502, [167, 156, 144, 204, 75, 133, 44, 155]); const COMP6: Guid = Guid(2050536125, 52936, 20203, [131, 15, 216, 208, 122, 237, 235, 195]);
const INTEROP: Guid = Guid(0x29E691FA, 0x4567, 0x4DCA, [0xB3, 0x19, 0xD0, 0xF2, 0x07, 0xEB, 0x68, 0x07]); const TARGET: Guid = Guid(2713626810, 55078, 18019, [129, 41, 107, 94, 121, 39, 255, 166]); const VISUAL: Guid = Guid(293478445, 43097, 19593, [135, 59, 194, 170, 86, 103, 136, 227]); const VISUAL2: Guid = Guid(810726929, 22211, 19518, [139, 243, 246, 225, 173, 71, 63, 6]);
const GEOMETRY: Guid = Guid(3917816188, 27159, 16903, [171, 216, 95, 211, 221, 97, 42, 157]); const CLIP: Guid = Guid(483207762, 53191, 19150, [153, 131, 20, 107, 184, 235, 106, 60]); const BRUSH: Guid = Guid(2869786120, 12480, 16617, [181, 104, 182, 10, 107, 209, 251, 70]);
// 模糊後把鮮豔度拉高：自備一個效果描述物件給系統讀取（只有一份，不釋放）
const SAT: f32 = 1.5; const FX: Guid = Guid(0xCB51C0CE, 0x8FE6, 0x4636, [0xB2, 0x02, 0x86, 0x1F, 0xAA, 0x07, 0xD8, 0xF3]); const FXSRC: Guid = Guid(0x2D8F9DDC, 0x4339, 0x4EB9, [0x92, 0x16, 0xF9, 0xDE, 0xB7, 0x56, 0x58, 0xA2]); const FXD2D: Guid = Guid(0x2FC57384, 0xA068, 0x44D7, [0xA3, 0x31, 0x30, 0x98, 0x2F, 0xCF, 0x71, 0x77]);
const UNKNOWN: Guid = Guid(0, 0, 0, [0xC0, 0, 0, 0, 0, 0, 0, 0x46]); const INSPECT: Guid = Guid(0xAF86E2E0, 0xB12D, 0x4C6A, [0x9C, 0x5A, 0xD7, 0xAA, 0x65, 0x10, 0x1E, 0x90]); const AGILE: Guid = Guid(0x94EA2B94, 0xE9CC, 0x49E0, [0xC0, 0xFF, 0xEE, 0x64, 0xCA, 0x8F, 0x5B, 0x90]);
const SATURATION: Guid = Guid(0x5CB2D9CF, 0x327D, 0x459F, [0xA0, 0xCE, 0x40, 0xC0, 0xB2, 0x08, 0x6B, 0xF7]); const PARAM: Guid = Guid(0xB3D9F276, 0xABA3, 0x4724, [0xAC, 0xF3, 0xD0, 0x39, 0x74, 0x64, 0xDB, 0x1C]); const VALUES: Guid = Guid(0x629BDBC8, 0xD932, 0x4FF4, [0x96, 0xB9, 0x8D, 0x96, 0xC5, 0xC1, 0xE8, 0x58]); const VALUE: Guid = Guid(0x4BD682DD, 0x7554, 0x40E9, [0x9A, 0x9B, 0x82, 0x65, 0x4E, 0xDE, 0x7E, 0x62]);
struct Fx { a: [usize; 8], b: [usize; 9], va: *const usize, vb: *const usize, src: O, val: O } unsafe impl Send for Fx {} unsafe impl Sync for Fx {}
static EFFECT: OnceLock<Box<Fx>> = OnceLock::new();
unsafe fn give(o: &O, to: *mut U) -> i32 { unsafe { let v = *(o.0 as *const *const usize); let f: unsafe extern "system" fn(U) -> u32 = std::mem::transmute(*v.add(1)); f(o.0); *to = o.0; 0 } }
unsafe extern "system" fn fx_qi(_: U, g: *const Guid, o: *mut U) -> i32 { unsafe { let is = |k: &Guid| { let g = &*g; (g.0, g.1, g.2, g.3) == (k.0, k.1, k.2, k.3) }; let Some(f) = EFFECT.get() else { return -1 }; *o = if is(&FXD2D) { &f.vb as *const _ as U } else if [UNKNOWN, INSPECT, AGILE, FX, FXSRC].iter().any(is) { &f.va as *const _ as U } else { null_mut() }; if (*o).is_null() { 0x80004002u32 as i32 } else { 0 } } }
unsafe extern "system" fn fx_ref(_: U) -> u32 { 1 }
unsafe extern "system" fn fx_iids(_: U, n: *mut u32, o: *mut U) -> i32 { unsafe { *n = 0; *o = null_mut(); } 0 }
unsafe extern "system" fn fx_null(_: U, o: *mut U) -> i32 { unsafe { *o = null_mut(); } 0 }
unsafe extern "system" fn fx_trust(_: U, o: *mut i32) -> i32 { unsafe { *o = 0; } 0 }
unsafe extern "system" fn fx_name(_: U, _: U) -> i32 { 0 }
unsafe extern "system" fn fx_id(_: U, o: *mut Guid) -> i32 { unsafe { *o = SATURATION; } 0 }
unsafe extern "system" fn fx_map(_: U, _: *const u16, _: *mut u32, _: *mut i32) -> i32 { 0x80070057u32 as i32 }
unsafe extern "system" fn fx_one(_: U, o: *mut u32) -> i32 { unsafe { *o = 1; } 0 }
unsafe extern "system" fn fx_val(_: U, _: u32, o: *mut U) -> i32 { unsafe { EFFECT.get().map_or(-1, |f| give(&f.val, o)) } }
unsafe extern "system" fn fx_src(_: U, _: u32, o: *mut U) -> i32 { unsafe { EFFECT.get().map_or(-1, |f| give(&f.src, o)) } }
struct Hs(U); impl Hs { fn new(s: &str) -> Hs { let n: Vec<u16> = s.encode_utf16().collect(); let mut h = null_mut(); unsafe { WindowsCreateString(n.as_ptr(), n.len() as u32, &mut h); } Hs(h) } } impl Drop for Hs { fn drop(&mut self) { unsafe { WindowsDeleteString(self.0); } } }
fn factory(n: &str, g: &Guid) -> Option<O> { let mut o = O(null_mut()); unsafe { if RoGetActivationFactory(Hs::new(n).0, g, &mut o.0) < 0 { None } else { Some(o) } } }
fn vivid(c1: &O, back: &O) -> Option<O> { unsafe {
    let name = Hs::new("b"); let src = qi(&get!(factory("Windows.UI.Composition.CompositionEffectSourceParameter", &PARAM)?, 6, (U), name.0), &FXSRC)?; let val = qi(&get!(factory("Windows.Foundation.PropertyValue", &VALUES)?, 14, (f32), SAT), &VALUE)?;
    let f = EFFECT.get_or_init(|| { let mut f = Box::new(Fx { a: [fx_qi as *const () as usize, fx_ref as *const () as usize, fx_ref as *const () as usize, fx_iids as *const () as usize, fx_null as *const () as usize, fx_trust as *const () as usize, fx_null as *const () as usize, fx_name as *const () as usize], b: [fx_qi as *const () as usize, fx_ref as *const () as usize, fx_ref as *const () as usize, fx_id as *const () as usize, fx_map as *const () as usize, fx_one as *const () as usize, fx_val as *const () as usize, fx_src as *const () as usize, fx_one as *const () as usize], va: std::ptr::null(), vb: std::ptr::null(), src, val }); f.va = f.a.as_ptr(); f.vb = f.b.as_ptr(); f });
    let b = get!(get!(c1, 11, (U), &f.va as *const _ as U), 6); call!(b, 7, (U, U), name.0, back.0); qi(&b, &BRUSH) } }
struct Comp { c1: O, c5: O, c6: O, interop: O, back: O, tint: O, solid: O }
static COMPOSITOR: OnceLock<Option<Comp>> = OnceLock::new();
fn create() -> Option<Comp> { unsafe {
    RoInitialize(0); let mut q = null_mut(); if CreateDispatcherQueueController(Dq(12, 2, 0), &mut q) < 0 { return None; }   // 佇列與執行緒同壽命，不釋放
    let n: Vec<u16> = "Windows.UI.Composition.Compositor".encode_utf16().collect(); let (mut s, mut c) = (null_mut(), O(null_mut())); WindowsCreateString(n.as_ptr(), n.len() as u32, &mut s); let r = RoActivateInstance(s, &mut c.0); WindowsDeleteString(s); if r < 0 { return None; }
    let c1 = qi(&c, &COMP)?; let color = |argb: u32| -> Option<O> { qi(&get!(c1, 8, (u32), argb.swap_bytes()), &BRUSH) }; let (tint, solid) = (color(0xC01C1A20)?, color(0xFF202024)?); let back = qi(&get!(qi(&c, &COMP3)?, 6), &BRUSH)?; let back = vivid(&c1, &back).unwrap_or(back);
    Some(Comp { c5: qi(&c, &COMP5)?, c6: qi(&c, &COMP6)?, interop: qi(&c, &INTEROP)?, c1, back, tint, solid }) } }
// 第一次開啟面板時才建立；變更由專用執行緒送出，動畫進行中也能更新
fn comp() -> Option<&'static Comp> { COMPOSITOR.get_or_init(|| { let (tx, rx) = std::sync::mpsc::channel(); std::thread::spawn(move || unsafe { let c = create(); let ok = c.is_some(); let _ = tx.send(c); if ok { let mut m: Msg = std::mem::zeroed(); while GetMessageW(&mut m, 0, 0, 0) > 0 { DispatchMessageW(&m); } } }); rx.recv().ok().flatten() }).as_ref() }
struct Card { geo: O, v: O }
pub struct Glass { _target: O, root: O, kids: O, cards: RefCell<Vec<Card>>, solid: bool, face: H }
impl Glass {
    pub fn new(h: H) -> Option<Glass> { unsafe {
        if DwmSetWindowAttribute(h, 17, &1, 4) < 0 { return None; } let c = comp()?; let t = get!(c.interop, 3, (H, i32), h, 0); let root = get!(c.c1, 9); let rv = qi(&root, &VISUAL)?; let target = qi(&t, &TARGET)?; call!(target, 7, (U), rv.0); let kids = get!(root, 6);
        DwmExtendFrameIntoClientArea(h, &[-1; 4]); let face = CreateWindowExW(0x80000, w("TaskbarStatsFace").as_ptr(), std::ptr::null(), 0x50000000, 0, 0, 10, 10, h, 0, GetModuleHandleW(std::ptr::null()), 0); if face == 0 { return None; }
        Some(Glass { _target: target, root: rv, kids, cards: RefCell::new(vec![]), solid: !setting("EnableTransparency", 1), face }) } }
    fn card(&self) -> Option<Card> { unsafe {
        let c = comp()?; let geo = get!(c.c5, 20); let g = qi(&geo, &GEOMETRY)?; let clip = qi(&get!(c.c6, 7, (U), g.0), &CLIP)?; let b = get!(c.c1, 9); let v = qi(&b, &VISUAL)?; call!(v, 15, (U), clip.0); let kids = get!(b, 6);
        for br in [&c.back, &c.tint, &c.solid].into_iter().skip(if self.solid { 2 } else { 0 }).take(if self.solid { 1 } else { 2 }) { let s = get!(c.c1, 22); call!(s, 7, (U), br.0); let sv = qi(&s, &VISUAL)?; call!(qi(&s, &VISUAL2)?, 11, (V2), V2(1.0, 1.0)); call!(kids, 9, (U), sv.0); }
        call!(self.kids, 9, (U), v.0); Some(Card { geo, v }) } }
    // 設定每一塊玻璃的位置、大小與圓角；多出來的隱藏
    pub fn set(&self, l: &[Shape]) -> Option<()> { let mut cards = self.cards.borrow_mut(); while cards.len() < l.len() { cards.push(self.card()?); }
        for (i, c) in cards.iter().enumerate() { let Some(&(x, y, w, h, r, o)) = l.get(i) else { unsafe { call!(c.v, 23, (f32), 0.0); } continue }; let r = r.min(w / 2.0).min(h / 2.0); unsafe { call!(c.v, 21, (V3), V3(x, y, 0.0)); call!(c.v, 36, (V2), V2(w, h)); call!(c.geo, 11, (V2), V2(w, h)); call!(c.geo, 7, (V2), V2(r, r)); call!(c.v, 23, (f32), o.clamp(0.0, 1.0)); } } Some(()) }
    pub fn opacity(&self, a: f32) -> Option<()> { unsafe { call!(self.root, 23, (f32), a); } Some(()) }
    pub fn show(&self, l: &Layer, a: u8) { let b = Blend { op: 0, flags: 0, alpha: (a as u32 * 255 / 100) as u8, format: 1 }; unsafe { UpdateLayeredWindow(self.face, 0, std::ptr::null(), &Pt { x: l.w, y: l.h }, l.dc, &Pt::default(), 0, &b, 2); } }
}
// 內容視窗不處理滑鼠，交給下層的面板
pub unsafe extern "system" fn face_proc(h: H, m: u32, a: usize, b: isize) -> isize { if m == 0x84 { -1 } else { DefWindowProcW(h, m, a, b) } }
