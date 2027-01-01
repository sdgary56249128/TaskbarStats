// Windows API 宣告（只列用到的），不使用任何第三方套件
#![allow(non_snake_case, clippy::too_many_arguments)]
pub type H = isize;
#[repr(C)] #[derive(Clone, Copy, Default, Debug, PartialEq)] pub struct Rect { pub l: i32, pub t: i32, pub r: i32, pub b: i32 }
impl Rect { pub fn w(&self) -> i32 { self.r - self.l } pub fn h(&self) -> i32 { self.b - self.t } pub fn has(&self, x: i32, y: i32) -> bool { x >= self.l && x < self.r && y >= self.t && y < self.b } }
#[repr(C)] #[derive(Clone, Copy, Default, PartialEq)] pub struct Pt { pub x: i32, pub y: i32 }
#[repr(C)] #[derive(Clone, Copy)] pub struct Blend { pub op: u8, pub flags: u8, pub alpha: u8, pub format: u8 }
#[repr(C)] pub struct Msg { pub h: H, pub m: u32, pub w: usize, pub l: isize, pub t: u32, pub p: Pt, pub x: u32 }
#[repr(C)] pub struct WndClass { pub cb: u32, pub style: u32, pub proc_: unsafe extern "system" fn(H, u32, usize, isize) -> isize, pub ce: i32, pub we: i32, pub inst: H, pub icon: H, pub cursor: H, pub bg: H, pub menu: *const u16, pub name: *const u16, pub small: H }
#[repr(C)] pub struct Paint { pub dc: H, pub e: i32, pub rc: Rect, pub r: i32, pub i: i32, pub x: [u8; 32] }
#[repr(C)] pub struct MonInfo { pub cb: u32, pub mon: Rect, pub work: Rect, pub flags: u32 }
#[repr(C)] pub struct Accent { pub state: i32, pub flags: i32, pub color: u32, pub anim: i32 }
#[repr(C)] pub struct Wca { pub attr: i32, pub data: *mut Accent, pub size: i32 }
#[repr(C)] pub struct Track { pub cb: u32, pub flags: u32, pub h: H, pub t: u32 }
#[repr(C)] pub struct BmpInfo { pub cb: u32, pub w: i32, pub h: i32, pub planes: u16, pub bits: u16, pub comp: u32, pub size: u32, pub x: i32, pub y: i32, pub used: u32, pub imp: u32, pub pal: u32 }
#[repr(C)] pub struct Notify { pub cb: u32, pub h: H, pub id: u32, pub flags: u32, pub msg: u32, pub icon: H, pub tip: [u16; 128], pub st: u32, pub mask: u32, pub info: [u16; 256], pub ver: u32, pub title: [u16; 64], pub iflags: u32, pub guid: Guid, pub bicon: H }
#[repr(C)] #[derive(Clone, Copy, Default)] pub struct Guid(pub u32, pub u16, pub u16, pub [u8; 8]);
#[repr(C)] #[derive(Default)] pub struct MemStat { pub len: u32, pub load: u32, pub total: u64, pub avail: u64, pub x: [u64; 5] }
#[repr(C)] #[derive(Default, Clone, Copy)] pub struct Perf { pub cb: u32, pub commit: usize, pub limit: usize, pub peak: usize, pub phys: usize, pub avail: usize, pub cache: usize, pub kt: usize, pub kp: usize, pub kn: usize, pub page: usize, pub handles: u32, pub procs: u32, pub threads: u32 }
pub type MonFn = unsafe extern "system" fn(H, H, *mut Rect, isize) -> i32;
pub type HookFn = unsafe extern "system" fn(H, u32, H, i32, i32, u32, u32);

#[link(name = "tb_user32")] extern "system" {
    pub fn SetProcessDpiAwarenessContext(v: isize) -> i32; pub fn FindWindowExW(p: H, a: H, c: *const u16, t: *const u16) -> H; pub fn GetWindowRect(h: H, r: *mut Rect) -> i32; pub fn GetDpiForWindow(h: H) -> u32;
    pub fn SetWindowPos(h: H, a: H, x: i32, y: i32, w: i32, t: i32, f: u32) -> i32; pub fn ShowWindow(h: H, c: i32) -> i32; pub fn SetForegroundWindow(h: H) -> i32; pub fn GetForegroundWindow() -> H; pub fn GetAsyncKeyState(k: i32) -> i16; pub fn GetKeyState(k: i32) -> i16; pub fn SystemParametersInfoW(a: u32, b: u32, p: *mut core::ffi::c_void, f: u32) -> i32; pub fn GetClassNameW(h: H, s: *mut u16, n: i32) -> i32;
    pub fn UpdateLayeredWindow(h: H, d: H, p: *const Pt, s: *const Pt, sd: H, sp: *const Pt, k: u32, b: *const Blend, f: u32) -> i32; pub fn GetDC(h: H) -> H; pub fn ReleaseDC(h: H, d: H) -> i32;
    pub fn SetWindowCompositionAttribute(h: H, d: *mut Wca) -> i32; pub fn SetWinEventHook(a: u32, b: u32, m: H, f: HookFn, pid: u32, tid: u32, fl: u32) -> H; pub fn UnhookWinEvent(k: H) -> i32; pub fn GetWindowThreadProcessId(h: H, pid: *mut u32) -> u32;
    pub fn MonitorFromPoint(p: Pt, f: u32) -> H; pub fn MonitorFromRect(r: *const Rect, f: u32) -> H; pub fn GetMonitorInfoW(m: H, i: *mut MonInfo) -> i32; pub fn EnumDisplayMonitors(d: H, r: *const Rect, f: MonFn, l: isize) -> i32;
    pub fn SetWindowRgn(h: H, r: H, d: i32) -> i32; pub fn RegisterClassExW(c: *const WndClass) -> u16; pub fn CreateWindowExW(ex: u32, c: *const u16, t: *const u16, st: u32, x: i32, y: i32, w: i32, h: i32, p: H, m: H, i: H, l: isize) -> H; pub fn DestroyWindow(h: H) -> i32; pub fn DefWindowProcW(h: H, m: u32, w: usize, l: isize) -> isize;
    pub fn GetMessageW(m: *mut Msg, h: H, a: u32, b: u32) -> i32; pub fn DispatchMessageW(m: *const Msg) -> isize; pub fn PostMessageW(h: H, m: u32, w: usize, l: isize) -> i32; pub fn PostQuitMessage(c: i32);
    pub fn BeginPaint(h: H, p: *mut Paint) -> H; pub fn EndPaint(h: H, p: *const Paint) -> i32; pub fn ValidateRect(h: H, r: *const Rect) -> i32; pub fn InvalidateRect(h: H, r: *const Rect, e: i32) -> i32; pub fn SetTimer(h: H, id: usize, ms: u32, f: usize) -> usize; pub fn KillTimer(h: H, id: usize) -> i32;
    pub fn PrivateExtractIconsW(f: *const u16, i: i32, w: i32, h: i32, o: *mut H, id: *mut u32, n: u32, fl: u32) -> u32; pub fn DrawIconEx(d: H, x: i32, y: i32, i: H, w: i32, h: i32, s: u32, b: H, f: u32) -> i32; pub fn DestroyIcon(i: H) -> i32;
    pub fn RegisterHotKey(h: H, id: i32, m: u32, k: u32) -> i32; pub fn UnregisterHotKey(h: H, id: i32) -> i32; pub fn GetWindowLongPtrW(h: H, i: i32) -> isize; pub fn SetWindowLongPtrW(h: H, i: i32, v: isize) -> isize; pub fn SetLayeredWindowAttributes(h: H, k: u32, a: u8, f: u32) -> i32; pub fn IsWindow(h: H) -> i32; pub fn GetParent(h: H) -> H; pub fn GetWindow(h: H, c: u32) -> H; pub fn GetCursorPos(p: *mut Pt) -> i32; pub fn SetCapture(h: H) -> H; pub fn ReleaseCapture() -> i32; pub fn LoadCursorW(i: H, n: usize) -> H; pub fn LoadIconW(i: H, n: usize) -> H; pub fn SetCursor(c: H) -> H; pub fn TrackMouseEvent(t: *mut Track) -> i32;
}
#[link(name = "tb_gdi32")] extern "system" {
    pub fn CreateRectRgn(l: i32, t: i32, r: i32, b: i32) -> H; pub fn CombineRgn(d: H, a: H, b: H, m: i32) -> i32; pub fn CreateCompatibleDC(d: H) -> H; pub fn DeleteDC(d: H) -> i32; pub fn SelectObject(d: H, o: H) -> H; pub fn DeleteObject(o: H) -> i32; pub fn SetStretchBltMode(d: H, m: i32) -> i32; pub fn StretchBlt(d: H, x: i32, y: i32, w: i32, h: i32, s: H, sx: i32, sy: i32, sw: i32, sh: i32, op: u32) -> i32; pub fn BitBlt(d: H, x: i32, y: i32, w: i32, h: i32, s: H, sx: i32, sy: i32, rop: u32) -> i32; pub fn GdiFlush() -> i32;
    pub fn CreateDIBSection(d: H, i: *const BmpInfo, u: u32, bits: *mut *mut u8, s: H, o: u32) -> H;
    pub fn D3DKMTEnumAdapters2(e: *mut KEnum) -> i32; pub fn D3DKMTQueryAdapterInfo(q: *mut KQuery) -> i32; pub fn D3DKMTQueryStatistics(p: *mut u8) -> i32; pub fn D3DKMTCloseAdapter(h: *mut u32) -> i32;
}
#[repr(C)] pub struct KEnum { pub n: i32, pub p: *mut u8 }
#[repr(C)] pub struct KQuery { pub h: u32, pub ty: i32, pub p: *mut u8, pub n: i32 }
#[link(name = "tb_msimg32")] extern "system" { pub fn AlphaBlend(d: H, x: i32, y: i32, w: i32, h: i32, s: H, sx: i32, sy: i32, sw: i32, sh: i32, b: Blend) -> i32; }
#[link(name = "tb_dwmapi")] extern "system" { pub fn DwmExtendFrameIntoClientArea(h: H, m: *const [i32; 4]) -> i32; pub fn DwmFlush() -> i32; pub fn DwmSetWindowAttribute(h: H, a: u32, v: *const i32, s: u32) -> i32; }
#[link(name = "tb_shcore")] extern "system" { pub fn GetDpiForMonitor(m: H, t: i32, x: *mut u32, y: *mut u32) -> i32; }
#[link(name = "tb_shell32")] extern "system" { pub fn Shell_NotifyIconW(m: u32, d: *const Notify) -> i32; pub fn ShellExecuteW(h: H, op: *const u16, f: *const u16, p: *const u16, d: *const u16, s: i32) -> H; }
#[link(name = "tb_psapi")] extern "system" { pub fn GetPerformanceInfo(p: *mut Perf, cb: u32) -> i32; }
#[link(name = "tb_ntdll")] extern "system" { pub fn NtQuerySystemInformation(c: i32, b: *mut u8, l: u32, ret: *mut u32) -> i32; }
#[link(name = "tb_kernel32")] extern "system" {
    pub fn GetSystemTimes(i: *mut i64, k: *mut i64, u: *mut i64) -> i32; pub fn GlobalMemoryStatusEx(m: *mut MemStat) -> i32; pub fn SetProcessWorkingSetSize(p: H, a: isize, b: isize) -> i32; pub fn GetTickCount64() -> u64; pub fn GetModuleHandleW(n: *const u16) -> H;
    pub fn CreateFileW(n: *const u16, a: u32, sh: u32, s: usize, d: u32, f: u32, t: H) -> H; pub fn CloseHandle(h: H) -> i32; pub fn DeviceIoControl(h: H, c: u32, i: *const u8, il: u32, o: *mut u8, ol: u32, ret: *mut u32, ov: usize) -> i32;
    pub fn GetSystemPowerStatus(b: *mut u8) -> i32; pub fn CreateEventW(s: usize, m: i32, i: i32, n: *const u16) -> H; pub fn ReadFile(h: H, b: *mut u8, n: u32, r: *mut u32, o: *mut usize) -> i32; pub fn WriteFile(h: H, b: *const u8, n: u32, r: *mut u32, o: *mut usize) -> i32; pub fn WaitForSingleObject(h: H, ms: u32) -> u32; pub fn CancelIoEx(h: H, o: *mut usize) -> i32; pub fn GetOverlappedResult(h: H, o: *mut usize, n: *mut u32, w: i32) -> i32;
    pub fn GetLogicalDrives() -> u32; pub fn GetDriveTypeW(n: *const u16) -> u32; pub fn GetDiskFreeSpaceExW(n: *const u16, a: *mut u64, t: *mut u64, f: *mut u64) -> i32;
    pub fn LoadLibraryExW(n: *const u16, f: H, x: u32) -> H; pub fn GetProcAddress(h: H, n: *const u8) -> usize; pub fn QueryFullProcessImageNameW(h: H, f: u32, b: *mut u16, n: *mut u32) -> i32; pub fn OpenProcess(a: u32, i: i32, pid: u32) -> H; pub fn CreatePipe(r: *mut H, o: *mut H, a: *const [usize; 3], n: u32) -> i32; pub fn SetHandleInformation(h: H, m: u32, f: u32) -> i32; pub fn CreateProcessW(a: *const u16, c: *mut u16, p: usize, t: usize, i: i32, f: u32, e: usize, d: usize, s: *mut usize, o: *mut isize) -> i32; pub fn TerminateProcess(h: H, c: u32) -> i32; pub fn CreateMutexW(s: usize, o: i32, n: *const u16) -> H; pub fn GetLastError() -> u32; pub fn GetUserDefaultUILanguage() -> u16; pub fn GetSystemDirectoryW(b: *mut u16, n: u32) -> u32;
}
#[link(name = "tb_advapi32")] extern "system" {
    pub fn RegGetValueW(k: H, s: *const u16, v: *const u16, f: u32, t: *mut u32, d: *mut u8, n: *mut u32) -> i32; pub fn RegSetKeyValueW(k: H, s: *const u16, v: *const u16, t: u32, d: *const u8, n: u32) -> i32; pub fn RegDeleteKeyValueW(k: H, s: *const u16, v: *const u16) -> i32;
}
#[link(name = "tb_iphlpapi")] extern "system" {
    pub fn GetAdaptersAddresses(f: u32, fl: u32, r: usize, b: *mut u8, n: *mut u32) -> u32; pub fn GetIfEntry2(r: *mut u8) -> u32; pub fn NotifyUnicastIpAddressChange(f: u16, cb: unsafe extern "system" fn(usize, usize, i32), ctx: usize, init: u8, h: *mut H) -> u32;
}
#[link(name = "tb_ole32")] extern "system" { pub fn CoInitializeEx(r: usize, f: u32) -> i32; pub fn CoCreateInstance(c: *const Guid, o: usize, x: u32, i: *const Guid, p: *mut usize) -> i32; }
#[link(name = "tb_oleaut32")] extern "system" { pub fn SysAllocString(s: *const u16) -> usize; pub fn VariantClear(v: *mut Variant) -> i32; }
#[repr(C)] #[derive(Clone, Copy)] pub struct Variant { pub vt: u16, pub r: [u16; 3], pub v: usize, pub x: usize }

pub fn w(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
pub fn from_w(b: &[u16]) -> String { let n = b.iter().position(|&c| c == 0).unwrap_or(b.len()); String::from_utf16_lossy(&b[..n]) }
pub unsafe fn from_p(p: *const u16) -> String { if p.is_null() { return String::new(); } let mut n = 0; while *p.add(n) != 0 { n += 1; } String::from_utf16_lossy(std::slice::from_raw_parts(p, n)) }
pub fn tick() -> u64 { unsafe { GetTickCount64() } }
pub fn cursor() -> Pt { let mut p = Pt::default(); unsafe { GetCursorPos(&mut p) }; p }
pub fn rect(h: H) -> Rect { let mut r = Rect::default(); unsafe { GetWindowRect(h, &mut r) }; r }
pub fn find(p: H, c: &str) -> H { unsafe { FindWindowExW(p, 0, w(c).as_ptr(), std::ptr::null()) } }
pub fn open(f: &str) { unsafe { ShellExecuteW(0, std::ptr::null(), w(f).as_ptr(), std::ptr::null(), std::ptr::null(), 1); } }
// 把閒置時用不到的記憶體還給系統
pub fn trim() { unsafe { SetProcessWorkingSetSize(-1, -1, -1); } }
#[derive(Clone, Copy)] pub struct Screen { pub mon: Rect, pub work: Rect, pub main: bool }
fn info(m: H) -> Screen { let mut i = MonInfo { cb: 40, mon: Rect::default(), work: Rect::default(), flags: 0 }; unsafe { GetMonitorInfoW(m, &mut i) }; Screen { mon: i.mon, work: i.work, main: i.flags & 1 != 0 } }
pub fn screen_of(r: Rect) -> Screen { info(unsafe { MonitorFromRect(&r, 2) }) }
pub fn screens() -> Vec<Screen> { unsafe extern "system" fn f(m: H, _: H, _: *mut Rect, l: isize) -> i32 { (*(l as *mut Vec<Screen>)).push(info(m)); 1 } let mut v: Vec<Screen> = vec![]; unsafe { EnumDisplayMonitors(0, std::ptr::null(), f, &mut v as *mut _ as isize) }; v }

// 用到才載入的程式庫，避免平時佔記憶體
#[macro_export] macro_rules! dynfn { ($dll:literal, $name:literal, fn($($t:ty),*) -> $r:ty) => {{
    static P: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0); let mut p = P.load(std::sync::atomic::Ordering::Relaxed);
    if p == 0 { p = $crate::win::GetProcAddress($crate::win::LoadLibraryExW($crate::win::w($dll).as_ptr(), 0, 0x800), concat!($name, "\0").as_ptr()); assert!(p != 0, $name); P.store(p, std::sync::atomic::Ordering::Relaxed); }
    std::mem::transmute::<usize, unsafe extern "system" fn($($t),*) -> $r>(p) }}; }
