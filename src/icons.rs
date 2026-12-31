// 排行用的程式圖標：在背景執行緒讀取，每個程式只讀一次
use crate::{gfx::Layer, stats::Data, win::*}; use std::{collections::HashMap, sync::{Arc, Mutex}};
pub struct Icon { pub px: i32, pub bits: Vec<u32> }
type Map = HashMap<(String, i32), Option<Arc<Icon>>>;
static MAP: Mutex<Option<Map>> = Mutex::new(None);
// 外層 None 表示還沒讀，內層 None 表示沒有圖標
pub fn get(name: &str, px: i32) -> Option<Option<Arc<Icon>>> { MAP.lock().unwrap().as_ref()?.get(&(name.to_string(), px)).cloned() }
fn path(pid: u32) -> Option<String> { unsafe { let h = OpenProcess(0x1000, 0, pid); if h == 0 { return None; } let mut b = [0u16; 1024]; let mut n = 1024; let ok = QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n); CloseHandle(h); if ok != 0 { Some(from_w(&b)) } else { None } } }
fn load(pid: u32, px: i32) -> Option<Arc<Icon>> {
    let p = path(pid)?; let (mut h, mut id) = (0, 0); if unsafe { PrivateExtractIconsW(w(&p).as_ptr(), 0, px, px, &mut h, &mut id, 1, 0) } == 0 || h == 0 { return None; }
    // 分別畫在黑底與白底，由兩者的差算出透明度，新舊格式的圖標都適用
    let shot = |bg: u8| { let l = Layer::new(px, px); l.fill(bg); unsafe { DrawIconEx(l.dc, 0, 0, h, px, px, 0, 0, 3); } l.pixels() }; let (b, w) = (shot(0), shot(255)); unsafe { DestroyIcon(h); }
    let bits: Vec<u32> = b.iter().zip(&w).map(|(b, w)| { let a = (0..3).map(|i| 255 - ((w >> (i * 8) & 255) as i32 - (b >> (i * 8) & 255) as i32).clamp(0, 255)).max().unwrap() as u32; a << 24 | (0..3).fold(0, |o, i| o | (b >> (i * 8) & 255).min(a) << (i * 8)) }).collect();
    if bits.iter().all(|c| c >> 24 == 0) { None } else { Some(Arc::new(Icon { px, bits })) }
}
// 讀取目前排行上還沒有的圖標；有新增時回傳 true
pub fn fill(d: &Data, px: i32) -> bool {
    let mut new = false; for p in d.cpu.iter().chain(&d.vram).chain(&d.mem) { if get(&p.name, px).is_some() { continue; } let i = load(p.pid, px); let mut g = MAP.lock().unwrap(); let m = g.get_or_insert_with(HashMap::new); if m.len() > 300 { m.clear(); } m.insert((p.name.clone(), px), i); new = true; } new
}
