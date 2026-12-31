// 產生兩樣東西，因此不需要另外安裝 Visual Studio 或 MinGW：
// 1. 由原始碼中的 extern 宣告產生各系統 DLL 的連結檔
// 2. 執行檔的圖示、版本資訊與資訊清單（直接寫成 COFF 物件檔）
use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=src"); println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()); let root = Command::new(env::var("RUSTC").unwrap()).args(["--print", "sysroot"]).output().unwrap().stdout;
    let lld = PathBuf::from(String::from_utf8(root).unwrap().trim()).join("lib/rustlib").join(env::var("HOST").unwrap()).join("bin/rust-lld.exe");
    for f in fs::read_dir("src").unwrap() {
        let t = fs::read_to_string(f.unwrap().path()).unwrap();
        for part in t.split("#[link(name = \"tb_").skip(1) {
            let dll = part.split('"').next().unwrap(); let end = part.find("\n}").unwrap_or(part.len()).min(part.lines().next().filter(|l| l.trim_end().ends_with('}')).map_or(usize::MAX, |l| l.len()));
            let names: Vec<&str> = part[..end].split("fn ").skip(1).map(|x| x.split('(').next().unwrap()).collect();
            let def = out.join(format!("{dll}.def")); fs::write(&def, format!("LIBRARY {dll}.dll\nEXPORTS\n{}\n", names.join("\n"))).unwrap();
            let ok = Command::new(&lld).args(["-flavor", "link", "/lib", "/machine:x64"]).arg(format!("/def:{}", def.display())).arg(format!("/out:{}", out.join(format!("libtb_{dll}.a")).display())).status().unwrap(); assert!(ok.success(), "{dll}");
        }
    }
    println!("cargo:rustc-link-search=native={}", out.display());
    for f in ["TaskbarStats.ico", "app.manifest"] { println!("cargo:rerun-if-changed={f}"); }
    let main = fs::read_to_string("src/main.rs").unwrap(); let ver = main.split("VER: &str = \"").nth(1).unwrap().split('"').next().unwrap();
    let obj = out.join("resource.o"); fs::write(&obj, resource(ver)).unwrap(); println!("cargo:rustc-link-arg-bins={}", obj.display());
}
fn u2(v: &mut Vec<u8>, x: usize) { v.extend((x as u16).to_le_bytes()); }
fn u4(v: &mut Vec<u8>, x: usize) { v.extend((x as u32).to_le_bytes()); }
fn pad(v: &mut Vec<u8>) { while v.len() % 4 != 0 { v.push(0); } }
// 版本資訊的一個節點：長度、值長度、型別、名稱、值、子節點
fn node(key: &str, val: &[u8], vlen: usize, text: bool, kids: &[Vec<u8>]) -> Vec<u8> {
    let mut v = vec![]; u2(&mut v, 0); u2(&mut v, vlen); u2(&mut v, text as usize); for c in key.encode_utf16().chain([0]) { u2(&mut v, c as usize); } pad(&mut v); v.extend(val); for k in kids { pad(&mut v); v.extend(k); } let n = v.len() as u16; v[..2].copy_from_slice(&n.to_le_bytes()); v
}
fn version(ver: &str) -> Vec<u8> {
    let p: Vec<usize> = ver.split('.').map(|x| x.parse().unwrap()).collect(); let mut f = vec![]; u4(&mut f, 0xFEEF04BD); u4(&mut f, 0x10000); for _ in 0..2 { u4(&mut f, p[0] << 16 | p[1]); u4(&mut f, p[2] << 16 | p[3]); } for x in [0x3F, 0, 0x40004, 1, 0, 0, 0] { u4(&mut f, x); }
    let s: Vec<Vec<u8>> = [("FileDescription", "TaskbarStats"), ("ProductName", "TaskbarStats"), ("OriginalFilename", "TaskbarStats.exe"), ("FileVersion", ver), ("ProductVersion", ver), ("LegalCopyright", "MIT License")].iter().map(|(k, v)| { let mut b = vec![]; for c in v.encode_utf16().chain([0]) { u2(&mut b, c as usize); } node(k, &b, b.len() / 2, true, &[]) }).collect();
    node("VS_VERSION_INFO", &f, 52, false, &[node("StringFileInfo", &[], 0, true, &[node("000004B0", &[], 0, true, &s)]), node("VarFileInfo", &[], 0, true, &[node("Translation", &[0, 0, 0xB0, 4], 4, false, &[])])])
}
fn resource(ver: &str) -> Vec<u8> {
    let ico = fs::read("TaskbarStats.ico").unwrap(); let n = u16::from_le_bytes([ico[4], ico[5]]) as usize; let at = |o: usize| u32::from_le_bytes(ico[o..o + 4].try_into().unwrap()) as usize; let mut icons = vec![]; let mut group = ico[..6].to_vec();
    for i in 0..n { let e = 6 + i * 16; group.extend(&ico[e..e + 12]); u2(&mut group, i + 1); icons.push((i + 1, ico[at(e + 12)..at(e + 12) + at(e + 8)].to_vec())); }
    let types = [(3, icons), (14, vec![(1, group)]), (16, vec![(1, version(ver))]), (24, vec![(1, fs::read("app.manifest").unwrap())])];   // 圖示、圖示群組、版本、資訊清單
    let dir = |v: &mut Vec<u8>, n: usize| { u4(v, 0); u4(v, 0); u4(v, 0); u2(v, 0); u2(v, n); }; let total: usize = types.iter().map(|t| t.1.len()).sum(); let names = 16 + 8 * types.len(); let langs = names + types.len() * 16 + total * 8; let entries = langs + total * 24; let mut data = entries + total * 16;
    let (mut a, mut b, mut c, mut d, mut raw, mut rel, mut k) = (vec![], vec![], vec![], vec![], vec![], vec![], 0); dir(&mut a, types.len());
    for (ty, items) in &types { u4(&mut a, *ty); u4(&mut a, 1 << 31 | (names + b.len())); dir(&mut b, items.len()); for (id, bytes) in items { u4(&mut b, *id); u4(&mut b, 1 << 31 | (langs + c.len())); dir(&mut c, 1); u4(&mut c, 0); u4(&mut c, entries + k * 16); rel.push(entries + k * 16); u4(&mut d, data); u4(&mut d, bytes.len()); u4(&mut d, 0); u4(&mut d, 0); let s = raw.len(); raw.extend(bytes); while raw.len() % 8 != 0 { raw.push(0); } data += raw.len() - s; k += 1; } }
    let sec: Vec<u8> = [a, b, c, d, raw].concat(); let mut o = vec![]; u2(&mut o, 0x8664); u2(&mut o, 1); u4(&mut o, 0); u4(&mut o, 60 + sec.len() + rel.len() * 10); u4(&mut o, 1); u2(&mut o, 0); u2(&mut o, 0);
    o.extend(b".rsrc\0\0\0"); u4(&mut o, 0); u4(&mut o, 0); u4(&mut o, sec.len()); u4(&mut o, 60); u4(&mut o, 60 + sec.len()); u4(&mut o, 0); u2(&mut o, rel.len()); u2(&mut o, 0); u4(&mut o, 0x40300040); o.extend(&sec);
    for r in rel { u4(&mut o, r); u4(&mut o, 0); u2(&mut o, 3); } o.extend(b".rsrc\0\0\0"); u4(&mut o, 0); u2(&mut o, 1); u2(&mut o, 0); o.push(3); o.push(0); u4(&mut o, 4); o
}
