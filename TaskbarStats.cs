// TaskbarStats - 工具列效能小工具。只讀取系統資訊，除了啟動時向 GitHub 檢查一次更新（可關閉）之外不連網，不需要管理員權限。
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Drawing.Text;
using System.IO;
using System.Linq;
using System.Net.NetworkInformation;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;
using Microsoft.Win32;

[assembly: System.Reflection.AssemblyTitle("TaskbarStats")]
[assembly: System.Reflection.AssemblyProduct("TaskbarStats")]
[assembly: System.Reflection.AssemblyDescription("Taskbar performance monitor")]
[assembly: System.Reflection.AssemblyVersion(Program.Ver)]

static class N {
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] public struct PT { public int X, Y; public PT(int x, int y) { X = x; Y = y; } }
    [StructLayout(LayoutKind.Sequential)] public struct SZ { public int W, H; public SZ(int w, int h) { W = w; H = h; } }
    [StructLayout(LayoutKind.Sequential, Pack = 1)] public struct BLEND { public byte Op, Flags, Alpha, Format; }
    [StructLayout(LayoutKind.Sequential)] public class MEM {
        public uint len = 64; public uint load; public ulong total, avail, tp, ap, tv, av, ex;
    }
    [DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr v);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr a, string c, string t);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr a, int x, int y, int w, int t, uint f);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] public static extern bool UpdateLayeredWindow(IntPtr h, IntPtr d, IntPtr p, ref SZ s, IntPtr sd, ref PT sp, int k, ref BLEND b, int f);
    [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr h);
    [DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr h, IntPtr d);
    [DllImport("gdi32.dll")] public static extern IntPtr CreateCompatibleDC(IntPtr d);
    [DllImport("gdi32.dll")] public static extern bool DeleteDC(IntPtr d);
    [DllImport("gdi32.dll")] public static extern IntPtr SelectObject(IntPtr d, IntPtr o);
    [DllImport("gdi32.dll")] public static extern bool BitBlt(IntPtr d, int x, int y, int w, int h, IntPtr s, int sx, int sy, int rop);
    [StructLayout(LayoutKind.Sequential)] public struct ACCENT { public int State, Flags; public uint Color; public int Anim; }
    [StructLayout(LayoutKind.Sequential)] public struct WCA { public int Attr; public IntPtr Data; public int Size; }
    [DllImport("user32.dll")] public static extern int SetWindowCompositionAttribute(IntPtr h, ref WCA d);
    [DllImport("gdi32.dll")] public static extern bool DeleteObject(IntPtr o);
    public delegate void HOOK(IntPtr k, uint e, IntPtr h, int o, int c, uint t, uint ms);
    [DllImport("user32.dll")] public static extern IntPtr SetWinEventHook(uint a, uint b, IntPtr m, HOOK f, uint pid, uint tid, uint fl);
    [DllImport("user32.dll")] public static extern bool UnhookWinEvent(IntPtr k);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("dwmapi.dll")] public static extern int DwmFlush();
    [DllImport("user32.dll")] public static extern IntPtr MonitorFromPoint(PT p, uint f);
    [DllImport("shcore.dll")] public static extern int GetDpiForMonitor(IntPtr m, int t, out uint x, out uint y);
    [DllImport("msimg32.dll")] public static extern bool AlphaBlend(IntPtr d, int x, int y, int w, int h, IntPtr s, int sx, int sy, int sw, int sh, BLEND b);
    [DllImport("dwmapi.dll")] public static extern int DwmSetWindowAttribute(IntPtr h, int a, ref int v, int s);
    [DllImport("kernel32.dll")] public static extern bool GetSystemTimes(out long idle, out long kernel, out long user);
    [DllImport("kernel32.dll")] public static extern bool GlobalMemoryStatusEx([In, Out] MEM m);

    [DllImport("kernel32.dll")] public static extern bool SetProcessWorkingSetSize(IntPtr p, IntPtr a, IntPtr b);
    // 把閒置時用不到的記憶體還給系統
    public static void Trim() { GC.Collect(); GC.WaitForPendingFinalizers(); GC.Collect(); SetProcessWorkingSetSize(new IntPtr(-1), new IntPtr(-1), new IntPtr(-1)); }
}

class Hist {
    public const int Max = 90;
    public readonly List<float> V = new List<float>();
    public void Add(float f) { V.Add(f); if (V.Count > Max) V.RemoveAt(0); }
    public float Last { get { return V.Count == 0 ? 0 : V[V.Count - 1]; } }
}

class Disk {
    public int Num; public string Model = "", Bus = "", Letters = ""; public double Total, Used, Size, RBps, WBps, Busy; public int Temp = int.MinValue; public bool Hdd;
    public Hist R = new Hist(), W = new Hist(); public long pr, pw, pi, pq; public bool Seen;
}
class Proc { public string Name; public double Cpu, Mem, Io, Vram; }

// 只用「不需權限」的方式開啟磁碟（access = 0），只能查資訊，不能讀寫內容
static class Sys {
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateFile(string n, uint a, uint sh, IntPtr s, uint d, uint f, IntPtr t);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32.dll")] static extern bool DeviceIoControl(IntPtr h, uint c, byte[] i, int il, byte[] o, int ol, out int ret, IntPtr ov);
    [DllImport("ntdll.dll")] static extern int NtQuerySystemInformation(int c, IntPtr b, int l, out int ret);
    [DllImport("kernel32.dll")] public static extern ulong GetTickCount64();
    [StructLayout(LayoutKind.Sequential)] public struct PERF { public int cb; public IntPtr Commit, Limit, Peak, Phys, Avail, Cache, KTotal, KPaged, KNon, Page; public int Handles, Procs, Threads; }
    [DllImport("psapi.dll")] public static extern bool GetPerformanceInfo(out PERF p, int cb);
    [DllImport("pdh.dll", CharSet = CharSet.Unicode)] static extern int PdhOpenQuery(string s, IntPtr u, out IntPtr q);
    [DllImport("pdh.dll", CharSet = CharSet.Unicode)] static extern int PdhAddEnglishCounter(IntPtr q, string p, IntPtr u, out IntPtr c);
    [DllImport("pdh.dll")] static extern int PdhCollectQueryData(IntPtr q);
    [DllImport("pdh.dll")] static extern int PdhCloseQuery(IntPtr q);
    [DllImport("pdh.dll", CharSet = CharSet.Unicode)] static extern int PdhGetFormattedCounterArray(IntPtr c, uint f, ref int size, out int n, IntPtr b);

    static byte[] Ask(string dev, uint code, byte[] inp, int outLen) {
        var h = CreateFile(dev, 0, 3, IntPtr.Zero, 3, 0, IntPtr.Zero); if (h == new IntPtr(-1)) return null;
        try { var o = new byte[outLen]; int r; return DeviceIoControl(h, code, inp, inp == null ? 0 : inp.Length, o, outLen, out r, IntPtr.Zero) ? o : null; } finally { CloseHandle(h); }
    }
    static string Str(byte[] b, int offAt) {
        int o = BitConverter.ToInt32(b, offAt); if (o <= 0 || o >= b.Length) return ""; int e = o; while (e < b.Length && b[e] != 0) e++;
        return Encoding.ASCII.GetString(b, o, e - o).Trim();
    }
    // 系統必要或安全軟體的處理程序不提供結束功能
    static readonly HashSet<string> Keep = new HashSet<string>(StringComparer.OrdinalIgnoreCase) { "System", "Registry", "Memory Compression", "Secure System", "smss", "csrss", "wininit", "winlogon", "services", "lsass", "LsaIso", "svchost", "dwm", "fontdrvhost", "explorer", "sihost", "ctfmon", "conhost", "WmiPrvSE", "spoolsv", "audiodg", "vmmem", "MsMpEng", "avp", "avpui", "NVDisplay.Container", "nvcontainer", "TaskbarStats" };
    public static bool CanEnd(string n) { return !Keep.Contains(n); }
    public static int Count(string n) { var a = Process.GetProcessesByName(n); foreach (var p in a) p.Dispose(); return a.Length; }
    public static List<Disk> FindDisks() {
        var l = new List<Disk>();
        for (int n = 0; n < 24; n++) {
            var b = Ask(@"\\.\PhysicalDrive" + n, 0x2D1400, new byte[12], 1024); if (b == null) continue;
            var d = new Disk { Num = n }; var ven = Str(b, 12); d.Model = Str(b, 16); if (ven != "" && ven != "ATA" && ven != "NVMe") d.Model = ven + " " + d.Model;
            int bus = b[28]; d.Bus = bus == 17 ? "NVMe" : bus == 11 ? "SATA" : bus == 7 ? "USB" : bus == 12 || bus == 13 ? "SD" : "";
            var g = Ask(@"\\.\PhysicalDrive" + n, 0x700A0, null, 256); if (g != null) d.Size = BitConverter.ToInt64(g, 24); var sk = new byte[12]; sk[0] = 7; var sb = Ask(@"\\.\PhysicalDrive" + n, 0x2D1400, sk, 12); d.Hdd = sb != null && sb[8] != 0;
            l.Add(d);
        }
        return l;
    }
    public static void Io(Disk d) {
        var b = Ask(@"\\.\PhysicalDrive" + d.Num, 0x70020, null, 88);
        if (b == null) { d.RBps = d.WBps = d.Busy = 0; d.Seen = false; d.R.Add(0); d.W.Add(0); return; }
        long r = BitConverter.ToInt64(b, 0), w = BitConverter.ToInt64(b, 8), i = BitConverter.ToInt64(b, 32), q = BitConverter.ToInt64(b, 56);
        double dt = (q - d.pq) / 1e7;
        if (d.Seen && dt > 0.05) { d.RBps = Math.Max(0, (r - d.pr) / dt); d.WBps = Math.Max(0, (w - d.pw) / dt); d.Busy = Math.Max(0, Math.Min(100, 100 * (1 - (i - d.pi) / 1e7 / dt))); d.R.Add((float)d.RBps); d.W.Add((float)d.WBps); }
        d.pr = r; d.pw = w; d.pi = i; d.pq = q; d.Seen = true;
    }
    public static void Space(List<Disk> ds) {
        var let = new Dictionary<int, string>(); var tot = new Dictionary<int, double>(); var use = new Dictionary<int, double>();
        foreach (var v in DriveInfo.GetDrives()) try {
            if (v.DriveType != DriveType.Fixed && v.DriveType != DriveType.Removable) continue;
            var b = Ask(@"\\.\" + v.Name.Substring(0, 2), 0x2D1080, null, 12); if (b == null || !v.IsReady) continue; int n = BitConverter.ToInt32(b, 4);
            string l; double t, u; let.TryGetValue(n, out l); tot.TryGetValue(n, out t); use.TryGetValue(n, out u);
            let[n] = (l == null ? "" : l + " ") + v.Name.Substring(0, 1); tot[n] = t + v.TotalSize; use[n] = u + v.TotalSize - v.TotalFreeSpace;
        } catch { }
        foreach (var d in ds) { string l; let.TryGetValue(d.Num, out l); d.Letters = l ?? ""; double t, u; tot.TryGetValue(d.Num, out t); use.TryGetValue(d.Num, out u); d.Total = t; d.Used = u; }
    }
    public static void Temps(List<Disk> ds) {
        foreach (var d in ds) { var q = new byte[12]; q[0] = 52; var b = Ask(@"\\.\PhysicalDrive" + d.Num, 0x2D1400, q, 512); int t = b == null ? 0 : BitConverter.ToInt16(b, 26); d.Temp = b != null && BitConverter.ToInt16(b, 12) > 0 && t > 0 && t < 120 ? t : int.MinValue; }
    }

    static IntPtr buf = Marshal.AllocHGlobal(1 << 20); static int cap = 1 << 20;
    static bool Query(int cls, int exact) {
        int r; for (int i = 0; i < 5; i++) {
            int st = NtQuerySystemInformation(cls, buf, exact > 0 ? exact : cap, out r); if (st == 0) return true; if (exact > 0 || st != unchecked((int)0xC0000004)) return false;
            Marshal.FreeHGlobal(buf); buf = IntPtr.Zero; cap = Math.Max(cap, r) + (1 << 17); buf = Marshal.AllocHGlobal(cap);
        }
        return false;
    }
    public class Raw { public string Name; public long Cpu, Io, Ws; }
    public static Dictionary<int, Raw> Procs() {
        var d = new Dictionary<int, Raw>(); if (!Query(5, 0)) return d; var p = buf;
        while (true) {
            int pid = (int)Marshal.ReadInt64(p, 80);
            if (pid != 0) { int len = (ushort)Marshal.ReadInt16(p, 56); var np = Marshal.ReadIntPtr(p, 64); string n = np == IntPtr.Zero ? "System" : Marshal.PtrToStringUni(np, len / 2);
                if (n.EndsWith(".exe", StringComparison.OrdinalIgnoreCase)) n = n.Substring(0, n.Length - 4);
                d[pid] = new Raw { Name = n, Cpu = Marshal.ReadInt64(p, 40) + Marshal.ReadInt64(p, 48), Ws = Marshal.ReadInt64(p, 8), Io = Marshal.ReadInt64(p, 232) + Marshal.ReadInt64(p, 240) }; }
            int nx = Marshal.ReadInt32(p, 0); if (nx == 0) break; p = IntPtr.Add(p, nx);
        }
        return d;
    }
    public static long[][] Cores() {   // 每核心：idle, kernel(含 idle), user
        if (!Query(8, Environment.ProcessorCount * 48)) return new long[0][]; int n = Environment.ProcessorCount; var o = new long[n][];
        for (int i = 0; i < n; i++) o[i] = new[] { Marshal.ReadInt64(buf, i * 48), Marshal.ReadInt64(buf, i * 48 + 8), Marshal.ReadInt64(buf, i * 48 + 16) }; return o;
    }
    public class Pdh : IDisposable {
        IntPtr q, c; public Pdh(string path) { if (PdhOpenQuery(null, IntPtr.Zero, out q) == 0) { PdhAddEnglishCounter(q, path, IntPtr.Zero, out c); PdhCollectQueryData(q); } }
        public Dictionary<string, double> Read() {
            var d = new Dictionary<string, double>(); if (c == IntPtr.Zero || PdhCollectQueryData(q) != 0) return d; int size = 0, n;
            PdhGetFormattedCounterArray(c, 0x8200, ref size, out n, IntPtr.Zero); if (size <= 0) return d; var b = Marshal.AllocHGlobal(size);
            try { if (PdhGetFormattedCounterArray(c, 0x8200, ref size, out n, b) == 0) for (int i = 0; i < n; i++) { if (Marshal.ReadInt32(b, i * 24 + 8) > 1) continue; d[Marshal.PtrToStringUni(Marshal.ReadIntPtr(b, i * 24))] = BitConverter.Int64BitsToDouble(Marshal.ReadInt64(b, i * 24 + 16)); } } finally { Marshal.FreeHGlobal(b); }
            return d;
        }
        public void Dispose() { if (q != IntPtr.Zero) PdhCloseQuery(q); q = c = IntPtr.Zero; }
    }
}

// UPS：透過標準 HID Power Device 介面讀取（唯讀）
class Ups {
    [StructLayout(LayoutKind.Sequential)] struct IFD { public int cb; public Guid g; public int fl; public IntPtr r; }
    [DllImport("setupapi.dll", CharSet = CharSet.Unicode)] internal static extern IntPtr SetupDiGetClassDevs(ref Guid g, string e, IntPtr h, int f);
    [DllImport("setupapi.dll")] static extern bool SetupDiEnumDeviceInterfaces(IntPtr s, IntPtr d, ref Guid g, int i, ref IFD o);
    [DllImport("setupapi.dll", CharSet = CharSet.Unicode)] static extern bool SetupDiGetDeviceInterfaceDetail(IntPtr s, ref IFD i, IntPtr b, int n, out int need, IntPtr z);
    [DllImport("setupapi.dll")] internal static extern bool SetupDiDestroyDeviceInfoList(IntPtr s);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] internal static extern IntPtr CreateFile(string n, uint a, uint sh, IntPtr s, uint d, uint f, IntPtr t);
    [DllImport("kernel32.dll")] internal static extern bool CloseHandle(IntPtr h);
    [DllImport("hid.dll")] static extern bool HidD_GetPreparsedData(IntPtr h, out IntPtr p);
    [DllImport("hid.dll")] static extern bool HidD_FreePreparsedData(IntPtr p);
    [DllImport("hid.dll")] static extern bool HidD_GetFeature(IntPtr h, byte[] b, int n);
    [DllImport("hid.dll")] static extern bool HidD_GetProductString(IntPtr h, byte[] b, int n);
    [DllImport("hid.dll")] static extern int HidP_GetCaps(IntPtr p, byte[] c);
    [DllImport("hid.dll")] static extern int HidP_GetValueCaps(int t, byte[] c, ref ushort n, IntPtr p);
    [DllImport("hid.dll")] static extern int HidP_GetButtonCaps(int t, byte[] c, ref ushort n, IntPtr p);
    [DllImport("hid.dll")] static extern int HidP_GetUsageValue(int t, ushort pg, ushort l, ushort u, out uint v, IntPtr p, byte[] r, int n);
    [DllImport("hid.dll")] static extern int HidP_GetUsages(int t, ushort pg, ushort l, ushort[] u, ref uint n, IntPtr p, byte[] r, int len);
    const int OK = 0x110000;
    // 列出某類裝置介面的路徑
    internal static List<string> Paths(Guid g) {
        var l = new List<string>(); var s = SetupDiGetClassDevs(ref g, null, IntPtr.Zero, 0x12); if (s == new IntPtr(-1)) return l; var d = new IFD { cb = Marshal.SizeOf(typeof(IFD)) };
        for (int i = 0; SetupDiEnumDeviceInterfaces(s, IntPtr.Zero, ref g, i, ref d); i++) { int n; SetupDiGetDeviceInterfaceDetail(s, ref d, IntPtr.Zero, 0, out n, IntPtr.Zero); if (n <= 0) continue; var b = Marshal.AllocHGlobal(n); Marshal.WriteInt32(b, 8); int z; if (SetupDiGetDeviceInterfaceDetail(s, ref d, b, n, out z, IntPtr.Zero)) l.Add(Marshal.PtrToStringUni(IntPtr.Add(b, 4))); Marshal.FreeHGlobal(b); }
        SetupDiDestroyDeviceInfoList(s); return l;
    }
    string path; public string Model = ""; public bool Ok, Online, Charging, Low; public double Charge = -1, Minutes = -1, Load = -1, Watt = -1, In = -1, Out = -1; public string Dump = "";
    // 找 HID 用途為 UPS (0x84/0x04) 的裝置
    public bool Find() {
        foreach (var p in Paths(new Guid("4d1e55b2-f16f-11cf-88cb-001111000030"))) {
            var h = CreateFile(p, 0, 3, IntPtr.Zero, 3, 0, IntPtr.Zero); if (h == new IntPtr(-1)) continue; IntPtr pp;
            try { if (!HidD_GetPreparsedData(h, out pp)) continue; var c = new byte[64]; HidP_GetCaps(pp, c); HidD_FreePreparsedData(pp); if (BitConverter.ToUInt16(c, 2) != 0x84 || BitConverter.ToUInt16(c, 0) != 4) continue;
                var b = new byte[254]; if (HidD_GetProductString(h, b, 254)) Model = Encoding.Unicode.GetString(b).Split('\0')[0].Trim(); path = p; return true; } finally { CloseHandle(h); }
        }
        path = null; return false;
    }
    public void Read(bool dump) {
        Ok = false; if (path == null) return; var h = CreateFile(path, 0, 3, IntPtr.Zero, 3, 0, IntPtr.Zero); if (h == new IntPtr(-1)) { path = null; return; } IntPtr pp = IntPtr.Zero;
        try {
            if (!HidD_GetPreparsedData(h, out pp)) return; var c = new byte[64]; HidP_GetCaps(pp, c); int len = BitConverter.ToUInt16(c, 8); ushort nb = BitConverter.ToUInt16(c, 58), nv = BitConverter.ToUInt16(c, 60);
            var rep = new Dictionary<byte, byte[]>(); Func<byte, byte[]> get = id => { byte[] r; if (!rep.TryGetValue(id, out r)) { r = new byte[len]; r[0] = id; if (!HidD_GetFeature(h, r, len)) r = null; rep[id] = r; } return r; };
            var v = new byte[72 * Math.Max(1, (int)nv)]; HidP_GetValueCaps(2, v, ref nv, pp);
            for (int i = 0; i < nv; i++) { int o = i * 72; ushort pg = BitConverter.ToUInt16(v, o), link = BitConverter.ToUInt16(v, o + 6), lu = BitConverter.ToUInt16(v, o + 8), u = BitConverter.ToUInt16(v, o + 56);
                int key = pg << 16 | u; if (!dump && key != 0x850066 && key != 0x850068 && key != 0x840035 && key != 0x840034 && key != 0x840030 && key != 0x840043) continue;
                var r = get(v[o + 2]); uint x; if (r == null || HidP_GetUsageValue(2, pg, link, u, out x, pp, r, len) != OK) continue; int ex = BitConverter.ToInt32(v, o + 32) & 15; if (ex > 7) ex -= 16;
                if (dump) Dump += string.Format("id{0} {1:x}/{2:x} in {3:x} = {4} exp {5} unit {6:x}\n", v[o + 2], pg, u, lu, x, ex, BitConverter.ToInt32(v, o + 36));
                if (key == 0x850066) Charge = x; else if (key == 0x850068) Minutes = x / 60.0; else if (key == 0x840035) Load = x; else if (key == 0x840034) Watt = x; else if (key == 0x840030) { if (lu == 0x1A) In = x; else if (lu == 0x1C) Out = x; } }
            var bc = new byte[72 * Math.Max(1, (int)nb)]; HidP_GetButtonCaps(2, bc, ref nb, pp); var seen = new HashSet<int>();
            for (int i = 0; i < nb; i++) { int o = i * 72; ushort pg = BitConverter.ToUInt16(bc, o), link = BitConverter.ToUInt16(bc, o + 6); var r = get(bc[o + 2]); if (r == null || !seen.Add(bc[o + 2] << 24 | link << 8 | pg)) continue; var us = new ushort[32]; uint n = 32; if (HidP_GetUsages(2, pg, link, us, ref n, pp, r, len) != OK) continue;
                if (dump) Dump += "btn id" + bc[o + 2] + " " + pg.ToString("x") + " on: " + string.Join(",", us.Take((int)n).Select(q => q.ToString("x"))) + "\n";
                if (pg == 0x85) { var on = us.Take((int)n).ToList(); if (i == 0 || on.Contains(0xD0) || on.Contains(0x45)) { Online = on.Contains(0xD0); Charging = on.Contains(0x44); Low = on.Contains(0x42); } } }
            Ok = Charge >= 0;
        } finally { if (pp != IntPtr.Zero) HidD_FreePreparsedData(pp); CloseHandle(h); }
    }
}
class UsbDev { public string Name, Kind, Speed; public int Port; public bool Hub; }
// USB：逐一詢問每個集線器的連接埠
static class Usb {
    [StructLayout(LayoutKind.Sequential)] struct DID { public int cb; public Guid g; public int inst; public IntPtr r; }
    [StructLayout(LayoutKind.Sequential)] struct KEY { public Guid g; public int id; }
    [DllImport("setupapi.dll")] static extern bool SetupDiEnumDeviceInfo(IntPtr s, int i, ref DID d);
    [DllImport("setupapi.dll", CharSet = CharSet.Unicode, EntryPoint = "SetupDiGetClassDevsW")] static extern IntPtr All(IntPtr g, string e, IntPtr h, int f);
    [DllImport("setupapi.dll", CharSet = CharSet.Unicode)] static extern bool SetupDiGetDeviceRegistryProperty(IntPtr s, ref DID d, int p, IntPtr t, byte[] b, int n, out int need);
    [DllImport("setupapi.dll", CharSet = CharSet.Unicode, EntryPoint = "SetupDiGetDevicePropertyW")] static extern bool Prop(IntPtr s, ref DID d, ref KEY k, out int t, byte[] b, int n, out int need, int f);
    [DllImport("kernel32.dll")] static extern bool DeviceIoControl(IntPtr h, uint c, byte[] i, int il, byte[] o, int ol, out int ret, IntPtr ov);
    static string Reg(IntPtr s, ref DID d, int p) { var b = new byte[1024]; int n; return SetupDiGetDeviceRegistryProperty(s, ref d, p, IntPtr.Zero, b, 1024, out n) ? Encoding.Unicode.GetString(b, 0, Math.Min(n, 1024)).Split('\0')[0] : ""; }
    static string[] NameOf(string drv, Dictionary<string, string[]> m) { string[] a; return m.TryGetValue(drv.ToLowerInvariant(), out a) ? a : new[] { "", "" }; }
    public static List<UsbDev> List(out int ports) {
        var map = new Dictionary<string, string[]>(); var s = All(IntPtr.Zero, "USB", IntPtr.Zero, 6); var d = new DID { cb = Marshal.SizeOf(typeof(DID)) }; var k = new KEY { g = new Guid("540b947e-8b40-45bc-a8a2-6a0b894cbda2"), id = 4 };
        for (int i = 0; SetupDiEnumDeviceInfo(s, i, ref d); i++) { var drv = Reg(s, ref d, 9); if (drv == "") continue; var b = new byte[512]; int t, n; string bus = Prop(s, ref d, ref k, out t, b, 512, out n, 0) ? Encoding.Unicode.GetString(b, 0, n).TrimEnd('\0').Trim() : ""; string fr = Reg(s, ref d, 12); if (fr == "") fr = Reg(s, ref d, 0); map[drv.ToLowerInvariant()] = new[] { bus, fr }; }
        Ups.SetupDiDestroyDeviceInfoList(s); var l = new List<UsbDev>(); ports = 0;
        foreach (var p in Ups.Paths(new Guid("f18a0e88-c30c-11d0-8815-00a0c906bed8"))) {
            var h = Ups.CreateFile(p, 0, 3, IntPtr.Zero, 3, 0, IntPtr.Zero); if (h == new IntPtr(-1)) continue;
            try { int r; var ni = new byte[76]; if (!DeviceIoControl(h, 0x220408, ni, 76, ni, 76, out r, IntPtr.Zero)) continue; int np = ni[6]; ports += np;
                for (int q = 1; q <= np; q++) {
                    var c = new byte[35 + 30 * 11]; BitConverter.GetBytes(q).CopyTo(c, 0); if (!DeviceIoControl(h, 0x220448, c, c.Length, c, c.Length, out r, IntPtr.Zero) || BitConverter.ToInt32(c, 31) != 1) continue;
                    int sp = c[23]; bool hub = c[24] != 0; var v2 = new byte[16]; BitConverter.GetBytes(q).CopyTo(v2, 0); BitConverter.GetBytes(16).CopyTo(v2, 4); BitConverter.GetBytes(7).CopyTo(v2, 8); int fl = DeviceIoControl(h, 0x22045C, v2, 16, v2, 16, out r, IntPtr.Zero) ? BitConverter.ToInt32(v2, 12) : 0;
                    var dk = new byte[600]; BitConverter.GetBytes(q).CopyTo(dk, 0); string drv = DeviceIoControl(h, 0x220420, dk, 600, dk, 600, out r, IntPtr.Zero) ? Encoding.Unicode.GetString(dk, 8, 592).Split('\0')[0] : ""; var nm = NameOf(drv, map);
                    l.Add(new UsbDev { Port = q, Hub = hub, Name = nm[0] != "" ? nm[0] : nm[1] != "" ? nm[1] : string.Format("USB {0:X4}:{1:X4}", BitConverter.ToUInt16(c, 12), BitConverter.ToUInt16(c, 14)), Kind = nm[1], Speed = (fl & 4) != 0 ? "10 Gbps" : (fl & 1) != 0 || sp == 3 ? "5 Gbps" : sp == 2 ? "480 Mbps" : sp == 1 ? "12 Mbps" : "1.5 Mbps" });
                } } finally { Ups.CloseHandle(h); }
        }
        return l;
    }
}

// 顯示卡：透過 Windows 核心介面（與工作管理員相同來源）讀取，不分廠牌，也不需載入驅動程式庫
class GpuInfo {
    [StructLayout(LayoutKind.Sequential)] struct Enum { public int N; public IntPtr P; }
    [StructLayout(LayoutKind.Sequential)] struct Query { public uint H; public int Type; public IntPtr P; public int N; }
    [DllImport("gdi32.dll")] static extern int D3DKMTEnumAdapters2(ref Enum e);
    [DllImport("gdi32.dll")] static extern int D3DKMTQueryAdapterInfo(ref Query q);
    [DllImport("gdi32.dll")] static extern int D3DKMTQueryStatistics(IntPtr p);
    [DllImport("gdi32.dll")] static extern int D3DKMTCloseAdapter(ref uint h);
    const int Size = 0x328; readonly IntPtr buf = Marshal.AllocHGlobal(2080); readonly byte[] zero = new byte[2080]; uint h; int luLow, luHigh; long[] last; long lastAt; uint segs;
    public string Name = ""; public bool Ok; public double Used, Total, Load; public int Temp; public double Power, MemMhz; long dedicated, shared;
    bool Info(uint a, int type, int n) { Marshal.Copy(zero, 0, buf, n); var q = new Query { H = a, Type = type, P = buf, N = n }; return D3DKMTQueryAdapterInfo(ref q) == 0; }
    // 查詢結構：類型、LUID、行程、結果（位移 24）、項目編號（位移 800）
    bool Stat(int type, uint id) { Marshal.Copy(zero, 0, buf, Size); Marshal.WriteInt32(buf, 0, type); Marshal.WriteInt32(buf, 4, luLow); Marshal.WriteInt32(buf, 8, luHigh); Marshal.WriteInt32(buf, 800, (int)id); return D3DKMTQueryStatistics(buf) == 0; }
    public void Find() {   // 選專用記憶體最大的顯示卡；沒有獨立顯示卡時使用內建顯示
        Ok = false; if (h != 0) { D3DKMTCloseAdapter(ref h); h = 0; } var e = new Enum { N = 32, P = Marshal.AllocHGlobal(20 * 32) };
        try {
            if (D3DKMTEnumAdapters2(ref e) != 0) return; long best = -1;
            for (int i = 0; i < e.N; i++) {
                uint a = (uint)Marshal.ReadInt32(e.P, 20 * i); string nm = Info(a, 8, 2080) ? Marshal.PtrToStringUni(buf) : ""; long d = 0, sh = 0; if (Info(a, 3, 24)) { d = Marshal.ReadInt64(buf); sh = Marshal.ReadInt64(buf, 16); }
                if (string.IsNullOrEmpty(nm) || nm.StartsWith("Microsoft Basic") || d <= best) { D3DKMTCloseAdapter(ref a); continue; }
                if (h != 0) D3DKMTCloseAdapter(ref h); h = a; best = d; Name = nm; dedicated = d; shared = sh; luLow = Marshal.ReadInt32(e.P, 20 * i + 4); luHigh = Marshal.ReadInt32(e.P, 20 * i + 8);
            }
            if (h == 0 || !Stat(0, 0)) return; segs = (uint)Marshal.ReadInt32(buf, 24); last = new long[Marshal.ReadInt32(buf, 28)]; lastAt = 0; Ok = true; Read();
        } catch { } finally { Marshal.FreeHGlobal(e.P); }
    }
    public void Read() {
        if (!Ok) return; long now = Stopwatch.GetTimestamp(); double dt = (now - lastAt) * 1e7 / Stopwatch.Frequency, top = 0; int good = 0;
        for (uint i = 0; i < last.Length; i++) { if (!Stat(5, i)) continue; good++; long v = Marshal.ReadInt64(buf, 24); if (lastAt != 0) top = Math.Max(top, (v - last[i]) * 100 / dt); last[i] = v; }   // 各引擎中最忙的一個
        lastAt = now; Load = Math.Min(100, top); if (good == 0) { Ok = false; return; }
        bool own = dedicated >= 512L << 20; long used = 0; for (uint i = 0; i < segs; i++) if (Stat(3, i) && (Marshal.ReadInt32(buf, 24 + 40) == 0) == own) used += Marshal.ReadInt64(buf, 24 + 16);
        Total = (own ? dedicated : shared) / 1073741824.0; Used = Math.Min(Total, used / 1073741824.0);
        if (Info(h, 62, 64)) { MemMhz = Marshal.ReadInt64(buf, 8) / 1e6; Power = (uint)Marshal.ReadInt32(buf, 52) / 10.0; Temp = (int)Math.Round((uint)Marshal.ReadInt32(buf, 56) / 10.0); }
    }
}
// 瓦數、核心時脈與風扇由 NVIDIA 驅動程式內附的 nvidia-smi 提供；只在 GPU 頁面開啟時執行，離開就結束，不佔用本程式記憶體
class Smi : IDisposable {
    static readonly string Exe = Path.Combine(Environment.SystemDirectory, "nvidia-smi.exe"); public static readonly bool Has = File.Exists(Exe);
    Process p; volatile string line;
    public Smi() {
        if (!Has) return;
        try {
            p = new Process { StartInfo = new ProcessStartInfo(Exe, "-i 0 --query-gpu=power.draw,clocks.gr,fan.speed --format=csv,noheader,nounits -l 2") { UseShellExecute = false, CreateNoWindow = true, RedirectStandardOutput = true } };
            p.OutputDataReceived += delegate(object o, DataReceivedEventArgs e) { if (e.Data != null) line = e.Data; }; p.Start(); p.BeginOutputReadLine(); for (int i = 0; i < 40 && line == null; i++) Thread.Sleep(20);
        } catch { p = null; }
    }
    public void Read(Panel2.Data d) {
        var l = line; if (l == null) return; var a = l.Split(','); double w, c, f; var inv = System.Globalization.CultureInfo.InvariantCulture; var any = System.Globalization.NumberStyles.Any; if (a.Length < 3) return;
        if (double.TryParse(a[0], any, inv, out w)) d.Watt = w; if (double.TryParse(a[1], any, inv, out c)) d.Clock = (uint)c; if (d.HasFan = double.TryParse(a[2], any, inv, out f)) d.Fan = (uint)f;
    }
    public void Dispose() { if (p == null) return; try { p.CancelOutputRead(); if (!p.HasExited) p.Kill(); } catch { } p.Dispose(); p = null; }
}

class Stats {
    public Hist Cpu = new Hist(), Gpu = new Hist(), Vram = new Hist(), Ram = new Hist(), Down = new Hist(), Up = new Hist();
    public double RamUsed, RamTotal, VramUsed, VramTotal; public int Temp; public bool HasGpu; public readonly GpuInfo Card = new GpuInfo();
    long pi, pk, pu, pr, ps; bool first = true; string nic = ""; readonly Stopwatch sw = Stopwatch.StartNew(); int retry;

    void InitGpu() { Card.Find(); HasGpu = Card.Ok; GpuName = Card.Name; }
    public string TempText { get { return Temp > 0 ? Temp + "°C" : "—"; } }
    public string GpuName = "", NicName = "", NicSpeed = "—", NicIp = "—"; public double DownSum, UpSum; public List<Disk> Disks = new List<Disk>(); int diskTick;
    void SampleDisks() {
        if (diskTick++ % 30 == 0) {   // 每分鐘看一次有沒有插拔硬碟
            var l = Sys.FindDisks(); var old = Disks;
            Disks = l.Select(d => old.FirstOrDefault(o => o.Num == d.Num && o.Model == d.Model && o.Size == d.Size) ?? d).ToList();
            var now = Disks; ThreadPool.QueueUserWorkItem(delegate { try { Sys.Space(now); } catch { } });
        }
        foreach (var d in Disks) Sys.Io(d);
    }
    public void Rescan() { diskTick = 0; upsTick = 0; }   // 插拔裝置時立即重新掃描
    public readonly Ups Ups = new Ups(); public Hist Load = new Hist(); public Action<string, string, string> Alert; int upsTick, upsBusy, tempTick, hotGpu; bool upsFound; bool? wasOnline; readonly HashSet<string> raised = new HashSet<string>();
    void SampleUps() {   // 每 10 秒讀一次；沒有 UPS 時每分鐘找一次
        int k = upsTick++; if (upsFound ? k % 5 != 0 : k % 30 != 0) return; if (Interlocked.Exchange(ref upsBusy, 1) == 1) return;
        ThreadPool.QueueUserWorkItem(delegate { try { if (!upsFound) upsFound = Ups.Find(); if (upsFound) { Ups.Read(false); if (!Ups.Ok) upsFound = false; else if (Ups.Load >= 0) lock (Load) Load.Add((float)Ups.Load); } } catch { upsFound = false; } finally { Interlocked.Exchange(ref upsBusy, 0); } });
    }
    // 同一件事只通知一次，恢復正常後才會再次通知
    void Rule(string key, bool on, bool off, string title, string text) { if (on && raised.Add(key)) { if (Alert != null) Alert(key, title, text); } else if (off) raised.Remove(key); }
    void Check() {
        hotGpu = HasGpu && Temp >= 85 ? hotGpu + 1 : 0; Rule("gpu", hotGpu >= 5, Temp < 78, Lang.L("GPU 溫度過高", "GPU temperature high"), Lang.L("目前 ", "Currently ") + Temp + Lang.L("°C，已持續 10 秒以上。", "°C for more than 10 seconds."));
        if (++tempTick % 150 == 15) { var ds = Disks; ThreadPool.QueueUserWorkItem(delegate { try { Sys.Temps(ds.Where(d => !d.Hdd || d.R.V.Concat(d.W.V).Any(v => v > 0)).ToList()); } catch { } }); }   // 每 5 分鐘；不查詢閒置中的傳統硬碟
        foreach (var d in Disks) {
            string n = d.Letters == "" ? d.Model : d.Letters.Replace(" ", Lang.L(":、", ":, ")) + ":"; int lim = d.Hdd ? 55 : 70; Rule("t" + d.Num + d.Model, d.Temp >= lim, d.Temp < lim - 5, Lang.L("磁碟溫度過高", "Drive temperature high"), n + Lang.L(" 目前 ", " is at ") + d.Temp + Lang.L("°C。", "°C."));
            if (d.Total > 0) { double f = d.Total - d.Used, g = f / 1073741824.0; bool sys = d.Letters.Contains(Environment.SystemDirectory.Substring(0, 1)); double pct = 100 * f / d.Total; Rule("s" + d.Num + d.Model, pct < 5 || (sys && g < 20), pct > 7 && (!sys || g > 25), Lang.L("磁碟空間不足", "Low disk space"), n + Lang.L(" 可用空間剩餘 ", " has ") + g.ToString("0.0") + Lang.L(" GB（", " GB free (") + pct.ToString("0") + Lang.L("%）。", "%).")); }
        }
        if (Ups.Ok) { bool on = Ups.Online; if (wasOnline.HasValue && wasOnline != on && Alert != null) Alert("ups", on ? Lang.L("市電已恢復", "Utility power restored") : Lang.L("市電中斷，改由 UPS 供電", "Power outage, running on UPS"), Lang.L("電量 ", "Battery ") + Ups.Charge.ToString("0") + "%" + (on ? Lang.L("。", ".") : Lang.L("，預估可供電 ", ", about ") + Ups.Minutes.ToString("0") + Lang.L(" 分鐘。", " min remaining."))); wasOnline = on;
            Rule("load", Ups.Load >= 90, Ups.Load < 80, Lang.L("UPS 負載過高", "UPS load high"), Lang.L("目前負載 ", "Load is ") + Ups.Load.ToString("0") + Lang.L("%，停電時可能無法供電。", "%. It may not hold during an outage.")); Rule("low", !on && Ups.Charge <= 25, on, Lang.L("UPS 電量偏低", "UPS battery low"), Lang.L("剩餘 ", "") + Ups.Charge.ToString("0") + Lang.L("%，請儲存工作並關機。", "% left. Save your work and shut down.")); }
    }
    readonly List<NetworkInterface> nics = new List<NetworkInterface>(); volatile bool nicsDirty = true;
    public Stats() { InitGpu(); NetworkChange.NetworkAddressChanged += delegate { nicsDirty = true; }; }

    public void Sample() {
        long i, k, u; N.GetSystemTimes(out i, out k, out u);
        double tot = (k - pk) + (u - pu);
        if (!first && tot > 0) Cpu.Add((float)Math.Max(0, Math.Min(100, 100 * (1 - (i - pi) / tot))));
        pi = i; pk = k; pu = u;

        var m = new N.MEM(); N.GlobalMemoryStatusEx(m);
        RamTotal = m.total / 1073741824.0; RamUsed = (m.total - m.avail) / 1073741824.0; Ram.Add((float)(100 * RamUsed / RamTotal));

        if (HasGpu) {
            Card.Read(); HasGpu = Card.Ok;   // 驅動更新或重設後，稍後重新尋找
            if (HasGpu) { Gpu.Add((float)Card.Load); VramTotal = Card.Total; VramUsed = Card.Used; Vram.Add((float)(VramTotal > 0 ? 100 * VramUsed / VramTotal : 0)); Temp = Card.Temp; }
        } else if (++retry % 15 == 0) InitGpu();

        SampleDisks(); SampleUps(); Check();

        // 只算有預設閘道的實體網卡，避免 VPN 重複計算
        long r = 0, s = 0;
        if (nicsDirty) {
            nicsDirty = false; nics.Clear(); nic = ""; NicName = ""; NicSpeed = NicIp = "—";
            try {
                foreach (var n in NetworkInterface.GetAllNetworkInterfaces()) {
                    var ty = n.NetworkInterfaceType;
                    if (n.OperationalStatus != OperationalStatus.Up || (ty != NetworkInterfaceType.Ethernet && ty != NetworkInterfaceType.Wireless80211 && ty != NetworkInterfaceType.GigabitEthernet)) continue;
                    if (n.GetIPProperties().GatewayAddresses.Count > 0) {
                        nics.Add(n); if (nics.Count > 1) continue; NicName = n.Name; NicSpeed = n.Speed >= 1000000000 ? (n.Speed / 1e9).ToString("0.#") + " Gbps" : (n.Speed / 1e6).ToString("0") + " Mbps";
                        foreach (var ip in n.GetIPProperties().UnicastAddresses) if (ip.Address.AddressFamily == System.Net.Sockets.AddressFamily.InterNetwork) NicIp = ip.Address.ToString();
                    }
                }
            } catch { }
        }
        string id = "ok";
        try { foreach (var n in nics) { var st = n.GetIPStatistics(); r += st.BytesReceived; s += st.BytesSent; } } catch { nicsDirty = true; id = ""; }
        double sec = sw.Elapsed.TotalSeconds; sw.Restart();
        bool ok = !first && id == "ok" && nic == "ok" && sec > 0.2;
        Down.Add(ok ? (float)Math.Max(0, (r - pr) / sec) : 0); Up.Add(ok ? (float)Math.Max(0, (s - ps) / sec) : 0);
        if (ok) { DownSum += Math.Max(0, r - pr); UpSum += Math.Max(0, s - ps); }
        pr = r; ps = s; nic = id; first = false;
    }
    public static string Rate(double b) {
        if (b < 1000 * 1024) return (b / 1024).ToString("0") + " KB/s";
        return (b / 1048576).ToString(b < 100 * 1048576 ? "0.0" : "0") + " MB/s";
    }
}

// 更新檢查：啟動後向 GitHub 詢問一次最新版號，不傳送任何資料，也不自動下載
static class Updater {
    const string Host = "github.com", Path = "/sdgary56249128/TaskbarStats/releases/latest";
    public static bool On = true, Done; public static string Found, Told = "";
    [DllImport("winhttp.dll", CharSet = CharSet.Unicode)] static extern IntPtr WinHttpOpen(string ua, int type, string proxy, string bypass, int flags);
    [DllImport("winhttp.dll", CharSet = CharSet.Unicode)] static extern IntPtr WinHttpConnect(IntPtr h, string host, ushort port, int r);
    [DllImport("winhttp.dll", CharSet = CharSet.Unicode)] static extern IntPtr WinHttpOpenRequest(IntPtr h, string verb, string path, string ver, string refer, IntPtr types, int flags);
    [DllImport("winhttp.dll")] static extern bool WinHttpSetOption(IntPtr h, int o, ref int v, int n);
    [DllImport("winhttp.dll")] static extern bool WinHttpSendRequest(IntPtr h, IntPtr hd, int hn, IntPtr d, int dn, int total, IntPtr c);
    [DllImport("winhttp.dll")] static extern bool WinHttpReceiveResponse(IntPtr h, IntPtr r);
    [DllImport("winhttp.dll", CharSet = CharSet.Unicode)] static extern bool WinHttpQueryHeaders(IntPtr h, int level, IntPtr name, StringBuilder b, ref int n, IntPtr idx);
    [DllImport("winhttp.dll")] static extern bool WinHttpCloseHandle(IntPtr h);
    public static void Check(Action found) {
        if (!On || Done) return; ThreadPool.QueueUserWorkItem(delegate {
            IntPtr a = IntPtr.Zero, b = a, c = a;
            try {
                a = WinHttpOpen("TaskbarStats", 4, null, null, 0); b = WinHttpConnect(a, Host, 443, 0); c = WinHttpOpenRequest(b, "HEAD", Path, null, null, IntPtr.Zero, 0x800000); int off = 2; WinHttpSetOption(c, 63, ref off, 4);   // 不跟隨轉址，版號就在轉址位置裡
                var s = new StringBuilder(1024); int n = 2048; if (!WinHttpSendRequest(c, IntPtr.Zero, 0, IntPtr.Zero, 0, 0, IntPtr.Zero) || !WinHttpReceiveResponse(c, IntPtr.Zero) || !WinHttpQueryHeaders(c, 33, IntPtr.Zero, s, ref n, IntPtr.Zero)) return;
                var u = s.ToString(); int i = u.LastIndexOf("/tag/v"); Version v; if (i > 0 && Version.TryParse(u.Substring(i + 6), out v)) { Done = true; if (v > new Version(Program.Ver)) { Found = v.ToString(); found(); } }
            } catch { } finally { foreach (var h in new[] { c, b, a }) if (h != IntPtr.Zero) WinHttpCloseHandle(h); }
        });
    }
    public static void Open() { try { Process.Start("https://" + Host + Path); } catch { } }
}
// 網速單位：MB/s（位元組）或 Mbps（位元，1 MB/s = 8 Mbps）
static class NetUnit {
    public static bool Bits; public static Action Toggle = delegate { };
    public static string Rate(double v) { if (!Bits) return Stats.Rate((float)v); v = v * 8 / 1000; if (v < 999.5) return v.ToString("0") + " Kbps"; v /= 1000; if (v < 999.5) return v.ToString(v < 9.95 ? "0.0" : "0") + " Mbps"; return (v / 1000).ToString("0.00") + " Gbps"; }
    // 圓環內的短寫：位元組 1.2M，位元 9.8Mb
    public static string Short(double v) { v = Bits ? v * 8 / 1000 : v / 1024; string b = Bits ? "b" : ""; if (v < 999.5) return v.ToString("0") + "K" + b; v /= Bits ? 1000 : 1024; if (v < 999.5) return v.ToString(v < 9.95 ? "0.0" : "0") + "M" + b; return (v / (Bits ? 1000 : 1024)).ToString("0.0") + "G" + b; }
}
// 介面語言：自動（依系統）、繁體中文、English
static class Lang {
    public static bool En; public static string Mode = "auto";
    public static void Set(string m) { Mode = m == "zh" || m == "en" ? m : "auto"; En = Mode == "en" || (Mode == "auto" && !System.Globalization.CultureInfo.CurrentUICulture.Name.StartsWith("zh", StringComparison.OrdinalIgnoreCase)); }
    public static string L(string zh, string en) { return En ? en : zh; }
}
static class Draw {
    static string iconFont;   // Windows 11 為 Fluent，Windows 10 為 MDL2
    public static string IconFont { get { if (iconFont == null) using (var f = new Font("Segoe Fluent Icons", 10)) iconFont = f.Name == "Segoe Fluent Icons" ? f.Name : "Segoe MDL2 Assets"; return iconFont; } }
    // 圓角統一依 Windows 11 規範：視窗與卡片 8、按鈕與列 4；進度條為全圓角
    public const float Big = 8, Small = 4;
    public static readonly Color Blue = Color.FromArgb(132, 176, 230), Green = Color.FromArgb(136, 200, 160), Purple = Color.FromArgb(180, 164, 222),
        Orange = Color.FromArgb(230, 184, 134), Teal = Color.FromArgb(130, 196, 202), Red = Color.FromArgb(238, 128, 122), Accent = Color.FromArgb(84, 132, 192);   // 低飽和色；Accent 為開關與選取底色
    public static readonly Color Ink = Color.FromArgb(246, 246, 248), Dim = Color.FromArgb(222, 222, 228);
    public static Font F(float px, bool bold) { return Lang.En ? new Font(bold ? "Segoe UI Semibold" : "Segoe UI", px, FontStyle.Regular, GraphicsUnit.Pixel) : new Font("Microsoft JhengHei UI", px, bold ? FontStyle.Bold : FontStyle.Regular, GraphicsUnit.Pixel); }
    public static GraphicsPath Round(RectangleF r, float d) {
        var p = new GraphicsPath(); p.AddArc(r.X, r.Y, d, d, 180, 90); p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
        p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90); p.AddArc(r.X, r.Bottom - d, d, d, 90, 90); p.CloseFigure(); return p;
    }
    public static void Graph(Graphics g, RectangleF r, Hist h, int count, float max, Color c, float s, bool box) {
        if (box) using (var p = Round(r, 6 * s)) using (var b = new SolidBrush(Color.FromArgb(34, 255, 255, 255))) g.FillPath(b, p);
        int n = Math.Min(count, h.V.Count); if (n < 2 || max <= 0) return;
        var pts = new List<PointF>(); float step = r.Width / (count - 1), pad = 1.5f * s;
        for (int i = 0; i < n; i++) {
            float v = Math.Min(1, h.V[h.V.Count - n + i] / max);
            pts.Add(new PointF(r.Right - (n - 1 - i) * step, r.Bottom - pad - v * (r.Height - 2 * pad)));
        }
        var state = g.Save();
        using (var clip = Round(r, 6 * s)) g.SetClip(clip, CombineMode.Intersect);
        var poly = new List<PointF>(pts); poly.Add(new PointF(pts[n - 1].X, r.Bottom)); poly.Add(new PointF(pts[0].X, r.Bottom));
        using (var b = new SolidBrush(Color.FromArgb(70, c))) g.FillPolygon(b, poly.ToArray());
        using (var pen = new Pen(c, 1.4f * s)) { pen.LineJoin = LineJoin.Round; g.DrawLines(pen, pts.ToArray()); }
        g.Restore(state);
    }
    public static void Ring(Graphics g, float x, float y, float d, float v, Color c, float s) {
        float w = 3.6f * s; var q = new RectangleF(x + w / 2, y + w / 2, d - w, d - w);
        using (var p = new Pen(Color.FromArgb(60, 255, 255, 255), w)) g.DrawEllipse(p, q);
        if (v >= 0.5f) using (var p = new Pen(c, w)) { p.StartCap = p.EndCap = LineCap.Round; g.DrawArc(p, q, -90, Math.Min(360, 3.6f * v)); }
    }
    public static void Text(Graphics g, string t, Font f, Color c, float x, float y) {
        using (var b = new SolidBrush(c)) g.DrawString(t, f, b, x, y, StringFormat.GenericTypographic);
    }
    public static void TextR(Graphics g, string t, Font f, Color c, float right, float y) {
        Text(g, t, f, c, right - g.MeasureString(t, f, 9999, StringFormat.GenericTypographic).Width, y);
    }
}

// UI Automation 原生介面，只宣告用到的部分（.NET 版會連帶載入 WPF，多佔約 7 MB）
static class Uia {
    [ComImport, Guid("30cbe57d-d9d0-452a-ab13-7ac5ac4825ee"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IAuto {
        void a0(); void a1(); void a2(); IElem FromHandle(IntPtr h); void a4(); void a5(); void a6(); void a7(); void a8(); void a9(); void a10(); void a11(); void a12(); void a13(); void a14(); void a15(); void a16();
        ICache CreateCache(); void a18(); void a19(); [return: MarshalAs(UnmanagedType.IUnknown)] object Property(int id, [MarshalAs(UnmanagedType.Struct)] object v); }
    [ComImport, Guid("d22108aa-8ac5-49a5-837b-37bbb3d7591e"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IElem {
        void b0(); void b1(); void b2(); void b3(); void b4(); IArr FindAll(int scope, [MarshalAs(UnmanagedType.IUnknown)] object cond, ICache c); void b6(); void b7(); void b8(); [return: MarshalAs(UnmanagedType.Struct)] object Cached(int id); }
    [ComImport, Guid("b32a92b5-bc25-4078-9c08-d7ee95c48e03"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ICache { void Add(int id); void c1(); void c2(); void c3(); void c4(); void c5(); void c6(); void c7(); void SetMode(int m); }
    [ComImport, Guid("14314595-b4bc-4055-95f2-58f2e42c9855"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IArr { int Count(); IElem Get(int i); }
    static IAuto auto; static object cond; static ICache cache;
    public static double Right(IntPtr h) {
        if (auto == null) { auto = (IAuto)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("ff48dba4-60ef-4201-aa87-54103eef594e"))); cond = auto.Property(30012, "Taskbar.TaskListButtonAutomationPeer"); cache = auto.CreateCache(); cache.Add(30001); cache.SetMode(0); }
        double right = 0; IElem root = null; IArr l = null;
        try { root = auto.FromHandle(h); l = root.FindAll(4, cond, cache); int n = l.Count(); for (int i = 0; i < n; i++) { var e = l.Get(i); var r = e.Cached(30001) as double[]; if (r != null && r.Length == 4 && r[2] > 0) right = Math.Max(right, r[0] + r[2]); Marshal.ReleaseComObject(e); } }
        finally { if (l != null) Marshal.ReleaseComObject(l); if (root != null) Marshal.ReleaseComObject(root); } return right;
    }
}

class Bar : Form {
    public const int W = 416, H = 44; static readonly int[] Wide = { 416, 332, 168 }, Slim = { 216, 174, 90 };   // 完整 / 無網速 / 只有 CPU、GPU
    public static bool Compact = true; static int[] Ws { get { return Compact ? Slim : Wide; } }   // 精簡：數字在圓內
    int level; volatile int iconsRight; int probing; long probed;
    readonly Stats st = new Stats(); readonly System.Windows.Forms.Timer sample = new System.Windows.Forms.Timer(), follow = new System.Windows.Forms.Timer();
    Flyout menu; long menuClosed; Panel2 panel; long panelClosed; readonly List<Panel2> pins = new List<Panel2>(); readonly List<string> savedPins = new List<string>();
    float s = 1; bool solid, shown, pinned, second; int offset; Point down; int downOff; bool dragging, pressed;
    readonly string ini = Program.DataFile("settings.ini");
    N.HOOK hook; IntPtr hookId, trayWnd;   // 工具列一移動就收到通知，不必一直輪詢
    void Watch(IntPtr tray) {
        if (tray == trayWnd) return; if (hookId != IntPtr.Zero) N.UnhookWinEvent(hookId); trayWnd = tray;
        uint pid, tid = N.GetWindowThreadProcessId(tray, out pid); hookId = N.SetWinEventHook(0x800B, 0x800B, IntPtr.Zero, hook, pid, tid, 0);
    }
    const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";

    protected override CreateParams CreateParams {
        get { var c = base.CreateParams; c.ExStyle |= 0x80000 | 0x80 | 0x8 | 0x08000000; return c; }  // layered, toolwindow, topmost, noactivate
    }
    protected override bool ShowWithoutActivation { get { return true; } }

    public Bar() {
        FormBorderStyle = FormBorderStyle.None; ShowInTaskbar = false; StartPosition = FormStartPosition.Manual; AutoScaleMode = AutoScaleMode.None;
        Location = new Point(-32000, -32000); Text = "TaskbarStats"; Load2();

        // 警示：用到時才顯示通知區圖示，10 秒後收起
        tip.BalloonTipClicked += delegate { if (tipUpdate) Updater.Open(); }; updates.Tick += delegate { if (tries == 0) ThreadPool.QueueUserWorkItem(delegate { Thread.Sleep(8000); N.Trim(); }); updates.Interval = 60000; if (Updater.Done || !Updater.On || ++tries > 3) updates.Stop(); else CheckUpdate(); }; updates.Start();
        tip.Icon = SystemIcons.Warning; tip.Text = "TaskbarStats"; tipOff.Interval = 10000; tipOff.Tick += delegate { tipOff.Stop(); tip.Visible = false; };
        st.Alert = (k, a, b) => { if (notify) Tell(a, b); };
        st.Sample(); Probe(N.FindWindowEx(IntPtr.Zero, IntPtr.Zero, "Shell_TrayWnd", null));
        sample.Interval = 2000; sample.Tick += delegate { st.Sample(); if (shown) Render(); if (panel != null) panel.Tick(); foreach (var p in pins) p.Tick(); }; sample.Start();
        Shown += delegate { RestorePins(); };
        follow.Interval = 1000; follow.Tick += delegate { Follow(); }; follow.Start();
        hook = delegate(IntPtr k, uint e, IntPtr h, int o, int c, uint t, uint ms) { if (h == trayWnd && o == 0) Follow(); };
    }
    List<Flyout.Item> MenuItems() {
        var l = new List<Flyout.Item>(); if (Updater.On && Updater.Found != null) { l.Add(Flyout.Go(0xE896, Lang.L("下載新版本 ", "Download ") + Updater.Found, Updater.Open)); l.Add(Flyout.Line()); }
        l.Add(Flyout.Seg(0xE7B3, Lang.L("樣式", "Style"), new[] { Lang.L("精簡", "Compact"), Lang.L("完整", "Full") }, Compact ? 0 : 1, i => { if (Compact != (i == 0)) Style(); }));
        l.Add(Flyout.Seg(0xEC05, Lang.L("網速單位", "Network unit"), new[] { "MB/s", "Mbps" }, NetUnit.Bits ? 1 : 0, i => { if (NetUnit.Bits != (i == 1)) NetUnit.Toggle(); }));
        l.Add(Flyout.Seg(0xF2B7, Lang.L("語言", "Language"), new[] { Lang.L("自動", "Auto"), "中文", "English" }, Lang.Mode == "zh" ? 1 : Lang.Mode == "en" ? 2 : 0, i => { Lang.Set(i == 1 ? "zh" : i == 2 ? "en" : "auto"); Save(); if (shown) Render(); foreach (var q in pins) q.Invalidate(); }));
        l.Add(Flyout.Line());
        l.Add(Flyout.Switch(0xE7E8, Lang.L("開機自動啟動", "Start with Windows"), null, IsRun(), ToggleRun));
        l.Add(Flyout.Switch(0xEA8F, Lang.L("警示通知", "Alerts"), Lang.L("過熱、空間不足、停電", "Heat, low space, power outage"), notify, () => { notify = !notify; Save(); }));
        l.Add(Flyout.Switch(0xE895, Lang.L("檢查更新", "Check for updates"), Lang.L("啟動時一次，連線至 GitHub", "Once at startup, via GitHub"), Updater.On, () => { Updater.On = !Updater.On; Save(); if (Updater.On) CheckUpdate(); }));
        l.Add(Flyout.Switch(0xE7F4, Lang.L("顯示在副螢幕", "Show on second display"), null, second, () => { second = !second; offset = 0; Save(); Follow(); }));
        l.Add(Flyout.Switch(0xE718, Lang.L("工具列隱藏時仍顯示", "Stay when taskbar hides"), Lang.L("OLED 螢幕不建議", "Not advised on OLED"), pinned, () => { pinned = !pinned; Save(); Follow(); }));
        l.Add(Flyout.Line());
        l.Add(Flyout.Go(0xE9D9, Lang.L("工作管理員", "Task Manager"), () => { try { Process.Start("taskmgr.exe"); } catch { } }));
        l.Add(Flyout.Go(0xE72C, Lang.L("重設位置", "Reset position"), () => { offset = 0; Save(); Follow(); }));
        l.Add(Flyout.Go(0xE724, Lang.L("傳送測試通知", "Send test notification"), () => Tell(Lang.L("測試通知", "Test notification"), Lang.L("警示通知運作正常。", "Alerts are working."))));
        l.Add(Flyout.Line()); var exit = Flyout.Go(0xE711, Lang.L("結束", "Exit"), Close); exit.Note = "v" + Program.Ver; l.Add(exit); return l;
    }
    void Load2() {
        Lang.Set("auto"); NetUnit.Toggle = () => { NetUnit.Bits = !NetUnit.Bits; Save(); if (shown) Render(); if (panel != null) panel.Invalidate(); foreach (var q in pins) q.Invalidate(); };
        try { foreach (var l in File.ReadAllLines(ini)) { var a = l.Split('='); if (a.Length != 2) continue;
            if (a[0] == "update") Updater.On = a[1] == "1"; if (a[0] == "told") Updater.Told = a[1]; if (a[0] == "bits") NetUnit.Bits = a[1] == "1"; if (a[0] == "compact") Compact = a[1] == "1"; if (a[0] == "lang") Lang.Set(a[1]); if (a[0] == "notify") notify = a[1] == "1"; if (a[0] == "pin") savedPins.Add(a[1]); if (a[0] == "offset") int.TryParse(a[1], out offset); if (a[0] == "pinned") pinned = a[1] == "1"; if (a[0] == "second") second = a[1] == "1"; } } catch { }
    }
    void Save() { try { File.WriteAllLines(ini, new[] { "offset=" + offset, "pinned=" + (pinned ? 1 : 0), "second=" + (second ? 1 : 0), "notify=" + (notify ? 1 : 0), "lang=" + Lang.Mode, "compact=" + (Compact ? 1 : 0), "bits=" + (NetUnit.Bits ? 1 : 0), "update=" + (Updater.On ? 1 : 0), "told=" + Updater.Told }.Concat(pins.Select(p => { var q = p.Saved; return "pin=" + q.X + "," + q.Y + "," + p.PageName; }))); } catch { } }
    void Hook(Panel2 p) {   // 釘選後脫離工具列，成為獨立視窗並記住位置；可同時釘選多個
        p.Changed = q => { if (!pins.Contains(q)) { pins.Add(q); if (panel == q) panel = null; } Save(); };
        p.FormClosed += delegate(object o, FormClosedEventArgs e) { if (panel == p) { panel = null; panelClosed = Environment.TickCount; ThreadPool.QueueUserWorkItem(delegate { Thread.Sleep(3000); if (panel == null) N.Trim(); }); } if (pins.Remove(p) && e.CloseReason != CloseReason.WindowsShutDown && !quitting) Save(); };
    }
    readonly NotifyIcon tip = new NotifyIcon(); readonly System.Windows.Forms.Timer tipOff = new System.Windows.Forms.Timer(); bool notify = true;
    void Tell(string a, string b, bool update = false) { tipOff.Stop(); tipUpdate = update; tip.Icon = update ? SystemIcons.Information : SystemIcons.Warning; tip.Visible = true; tip.ShowBalloonTip(8000, a, b, update ? ToolTipIcon.Info : ToolTipIcon.Warning); tipOff.Start(); }
    bool tipUpdate; readonly System.Windows.Forms.Timer updates = new System.Windows.Forms.Timer { Interval = 20000 }; int tries;   // 啟動 20 秒後檢查一次；還沒連上網路才重試，最多 3 次
    void CheckUpdate() { Updater.Check(() => { try { BeginInvoke((Action)delegate { if (Updater.Told == Updater.Found) return; Updater.Told = Updater.Found; Save(); Tell(Lang.L("TaskbarStats 有新版本", "TaskbarStats update available"), Updater.Found + Lang.L("，點此開啟下載頁。", ". Click to open the download page."), true); }); } catch { } }); }
    protected override void WndProc(ref Message m) { base.WndProc(ref m); if (m.Msg == 0x219) st.Rescan(); }   // 裝置插拔
    bool quitting; protected override void OnFormClosing(FormClosingEventArgs e) { quitting = true; tip.Visible = false; base.OnFormClosing(e); }
    void RestorePins() {
        foreach (var l in savedPins) { var a = l.Split(','); int x, y; if (a.Length < 3 || !int.TryParse(a[0], out x) || !int.TryParse(a[1], out y)) continue; var p = new Panel2(st, 1, true, a[2]) { Saved = new Point(x, y) }; Hook(p); pins.Add(p); p.Settle(); }
        savedPins.Clear();
    }
    bool IsRun() { using (var k = Registry.CurrentUser.OpenSubKey(RunKey)) return k != null && k.GetValue("TaskbarStats") != null; }
    void ToggleRun() { bool on = IsRun(); using (var k = Registry.CurrentUser.CreateSubKey(RunKey)) { if (on) k.DeleteValue("TaskbarStats", false); else k.SetValue("TaskbarStats", "\"" + Application.ExecutablePath + "\""); } }

    // 讀取工具列程式圖示的右緣（在背景執行緒，避免卡住畫面）
    void Probe(IntPtr tray) {
        if (Interlocked.Exchange(ref probing, 1) == 1) return; probed = Environment.TickCount;
        ThreadPool.QueueUserWorkItem(delegate {
            try {
                var br = N.FindWindowEx(tray, IntPtr.Zero, "Windows.UI.Composition.DesktopWindowContentBridge", null); double right = 0;
                if (br != IntPtr.Zero) right = Uia.Right(br);
                if ((int)right != iconsRight) { iconsRight = (int)right; BeginInvoke((Action)Follow); }
            } catch { } finally { Interlocked.Exchange(ref probing, 0); }
        });
    }

    void Follow() {
        IntPtr tray = IntPtr.Zero; bool isSecond = false;
        if (second) { tray = N.FindWindowEx(IntPtr.Zero, IntPtr.Zero, "Shell_SecondaryTrayWnd", null); isSecond = tray != IntPtr.Zero; }
        if (tray == IntPtr.Zero) tray = N.FindWindowEx(IntPtr.Zero, IntPtr.Zero, "Shell_TrayWnd", null);
        N.RECT r; if (tray == IntPtr.Zero || !N.GetWindowRect(tray, out r)) { Vis(false); return; }
        Watch(tray);
        var scr = Screen.FromRectangle(Rectangle.FromLTRB(r.L, r.T - 4, r.R, r.T)).Bounds;
        float ns = Math.Min(Math.Max(1, N.GetDpiForWindow(tray) / 96f), Math.Max(0.6f, (r.B - r.T) / 46f)); bool redraw = Math.Abs(ns - s) > 0.01f; s = ns;
        int h = (int)(H * s), barH = r.B - r.T;
        bool hidden = r.T > scr.Bottom - barH / 4;
        if (hidden && !pinned) { Vis(false); return; }
        if (pinned && FullScreen(scr)) { Vis(false); return; }
        int right = isSecond ? r.R - (int)(150 * s) : r.R - (int)(300 * s);
        if (!isSecond) { var nt = N.FindWindowEx(tray, IntPtr.Zero, "TrayNotifyWnd", null); N.RECT q; if (nt != IntPtr.Zero && N.GetWindowRect(nt, out q) && q.L > r.L + 100) right = q.L; }
        if (!shown || Environment.TickCount - probed > 2000) Probe(tray);
        int edge = Math.Min(scr.Right, right - (int)(6 * s) + offset), room = hidden ? int.MaxValue : edge - iconsRight - (int)(4 * s), lv = 0;
        while (lv < Ws.Length - 1 && Ws[lv] * s > room) lv++; if (lv != level) { level = lv; redraw = true; }
        int w = (int)(Ws[level] * s), x = Math.Max(scr.Left, edge - w);
        int y = (hidden ? scr.Bottom - barH : r.T) + (barH - h) / 2;
        if (solid != hidden) { solid = hidden; redraw = true; }   // 不在工具列上時加深色底
        if (!shown || redraw) Render();
        N.SetWindowPos(Handle, new IntPtr(-1), x, y, 0, 0, (uint)(0x1 | 0x10 | (menu != null ? 0x4 : 0)));   // 選單開啟時不搶到最上層
        Vis(true);
    }
    static bool FullScreen(Rectangle scr) {
        var f = N.GetForegroundWindow(); N.RECT r; if (f == IntPtr.Zero || !N.GetWindowRect(f, out r)) return false;
        var c = new StringBuilder(64); N.GetClassName(f, c, 64); var n = c.ToString();
        if (n == "Progman" || n == "WorkerW" || n.StartsWith("Shell_")) return false;
        return r.L <= scr.Left && r.T <= scr.Top && r.R >= scr.Right && r.B >= scr.Bottom;
    }
    void Vis(bool v) { if (v == shown) return; shown = v; follow.Interval = v ? 250 : 1000; N.ShowWindow(Handle, v ? 8 : 0); }

    public static Bitmap Paint2(Stats st, float s, bool solid, int level) {
        var bmp = new Bitmap((int)(Ws[level] * s), (int)(H * s), PixelFormat.Format32bppPArgb);
        using (var g = Graphics.FromImage(bmp)) using (var small = Draw.F(10.5f * s, false)) using (var big = Draw.F(14 * s, true)) {
            g.Clear(Color.FromArgb(1, 0, 0, 0)); g.SmoothingMode = SmoothingMode.AntiAlias; g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit;
            if (solid) using (var p = Draw.Round(new RectangleF(0, 0, bmp.Width - 1, bmp.Height - 1), 2 * Draw.Big * s)) using (var b = new SolidBrush(Color.FromArgb(225, 28, 28, 31))) g.FillPath(b, p);
            if (Compact) {
                float cx = 24 * s, cy = H * s / 2, step = 42 * s; if (level == 0) { NetDot(g, cx, cy, s, st.Up.Last, st.Down.Last); cx += step; }
                Dot(g, cx, cy, s, "CPU", st.Cpu.Last, Draw.Blue, true); cx += step; Dot(g, cx, cy, s, "GPU", st.Gpu.Last, Draw.Green, st.HasGpu); cx += step; if (level == 2) return bmp;
                Dot(g, cx, cy, s, "VRAM", st.Vram.Last, Draw.Teal, st.HasGpu); cx += step; Dot(g, cx, cy, s, "RAM", st.Ram.Last, Draw.Purple, true); return bmp;
            }
            // 網速 | CPU | GPU | 顯示記憶體 | RAM
            float x = 8 * s;
            if (level == 0) {
            Draw.Text(g, "↓", small, Draw.Teal, x, 7 * s); Draw.TextR(g, NetUnit.Rate(st.Down.Last), small, Draw.Ink, x + 70 * s, 7 * s);
            Draw.Text(g, "↑", small, Draw.Orange, x, 23 * s); Draw.TextR(g, NetUnit.Rate(st.Up.Last), small, Draw.Ink, x + 70 * s, 23 * s);
            x += 86 * s;
            }
            Mod(g, x, s, "CPU", st.Cpu.Last, Draw.Blue, small, big, true); x += 82 * s;
            Mod(g, x, s, "GPU", st.Gpu.Last, Draw.Green, small, big, st.HasGpu); x += 82 * s;
            if (level == 2) return bmp;
            Mod(g, x, s, "VRAM", st.Vram.Last, Draw.Teal, small, big, st.HasGpu); x += 82 * s;
            Mod(g, x, s, "RAM", st.Ram.Last, Draw.Purple, small, big, true);
        }
        return bmp;
    }
    const float Dia = 37;   // 圓的直徑
    static void Mid(Graphics g, string t, string font, float px, Color c, float cx, float top) { using (var f = new Font(font, px, FontStyle.Regular, GraphicsUnit.Pixel)) { float w = g.MeasureString(t, f, 9999, StringFormat.GenericTypographic).Width; Draw.Text(g, t, f, c, cx - w / 2, top); } }
    // 弧度極小時 GDI+ 會誤報「記憶體不足」，因此至少畫 2 度
    static void Arc(Graphics g, float cx, float cy, float s, float from, float sweep, Color c) { float r = (Dia / 2 - 1.5f) * s; if (Math.Abs(sweep) < 2) { if (sweep == 0) return; sweep = 2 * Math.Sign(sweep); } using (var p = new Pen(c, 2.8f * s)) { p.StartCap = p.EndCap = LineCap.Round; g.DrawArc(p, cx - r, cy - r, 2 * r, 2 * r, from, sweep); } }
    static void Dot(Graphics g, float cx, float cy, float s, string name, float v, Color c, bool ok) {
        bool hot = v >= 90 && name != "GPU"; if (hot) c = Draw.Red; Arc(g, cx, cy, s, 0, 360, Color.FromArgb(60, 255, 255, 255)); if (ok) Arc(g, cx, cy, s, -90, 3.6f * Math.Max(0, Math.Min(100, v)), c);
        Mid(g, ok ? v.ToString("0") : "—", "Segoe UI Semibold", 14 * s, hot ? Draw.Red : Draw.Ink, cx, cy - 13 * s); Mid(g, name, "Segoe UI Semibold", 7.5f * s, c, cx, cy + 3.5f * s);
    }
    static float Log(float v) { return v < 1024 ? 0 : (float)Math.Min(1, Math.Log10(v / 1024) / 5); }   // 對數刻度：1 KB/s 到 100 MB/s
    static void NetDot(Graphics g, float cx, float cy, float s, float up, float down) {   // 上半圈下載、下半圈上傳，皆由左至右
        var tr = Color.FromArgb(60, 255, 255, 255); Arc(g, cx, cy, s, 189, 162, tr); Arc(g, cx, cy, s, 171, -162, tr); Arc(g, cx, cy, s, 189, 162 * Log(down), Draw.Teal); Arc(g, cx, cy, s, 171, -162 * Log(up), Draw.Orange);
        float px = NetUnit.Bits ? 8.5f : 10, up0 = NetUnit.Bits ? 12.5f : 13.5f; Mid(g, NetUnit.Short(down), "Segoe UI Semibold", px * s, Draw.Teal, cx, cy - up0 * s); Mid(g, NetUnit.Short(up), "Segoe UI Semibold", px * s, Draw.Orange, cx, cy - 0.5f * s);
    }
    void Style() { Compact = !Compact; Save(); Follow(); if (shown) Render(); }
    static void Mod(Graphics g, float x, float s, string name, float v, Color c, Font small, Font big, bool ok) {
        bool hot = v >= 90 && name != "GPU";   // 顯示卡滿載屬正常使用，不標紅
        Draw.Ring(g, x, 8 * s, 28 * s, ok ? v : 0, hot ? Draw.Red : c, s);
        Draw.Text(g, name, small, Draw.Dim, x + 35 * s, 6 * s);
        Draw.Text(g, ok ? v.ToString("0") + "%" : "—", big, hot ? Draw.Red : Draw.Ink, x + 35 * s, 19 * s);
    }
    void Render() {
        using (var bmp = Paint2(st, s, solid, level)) {
            IntPtr sd = N.GetDC(IntPtr.Zero), md = N.CreateCompatibleDC(sd), hb = bmp.GetHbitmap(Color.FromArgb(0)), old = N.SelectObject(md, hb);
            var sz = new N.SZ(bmp.Width, bmp.Height); var p = new N.PT(0, 0); var b = new N.BLEND { Alpha = 255, Format = 1 };
            N.UpdateLayeredWindow(Handle, sd, IntPtr.Zero, ref sz, md, ref p, 0, ref b, 2);
            N.SelectObject(md, old); N.DeleteObject(hb); N.DeleteDC(md); N.ReleaseDC(IntPtr.Zero, sd);
        }
    }
    protected override void OnMouseDown(MouseEventArgs e) { if (e.Button == MouseButtons.Left) { pressed = true; dragging = false; down = Cursor.Position; downOff = offset; Capture = true; } }
    protected override void OnMouseMove(MouseEventArgs e) {
        if (!pressed) return; int d = Cursor.Position.X - down.X;
        if (!dragging && Math.Abs(d) > 8 * s) dragging = true; if (dragging) { offset = downOff + d; Follow(); }
    }
    protected override void OnMouseUp(MouseEventArgs e) {
        if (e.Button == MouseButtons.Right) {
            if (menu != null) { menu.Close(); return; } if (Environment.TickCount - menuClosed < 300) return;
            N.RECT mr; N.GetWindowRect(Handle, out mr); menu = new Flyout(MenuItems, s); menu.FormClosed += delegate { menu = null; menuClosed = Environment.TickCount; }; menu.Pop(Cursor.Position.X, mr.T - (int)(10 * s), true); return;
        }
        if (e.Button == MouseButtons.Middle) { Style(); return; }
        if (!pressed) return; pressed = false; Capture = false;
        if (dragging) { Save(); return; }
        if (level == 0 && e.X < (Compact ? 45 : 90) * s) { NetUnit.Toggle(); return; }   // 點網速：切換單位
        if (panel != null) { panel.Shut(); return; }
        if (Environment.TickCount - panelClosed < 300) return;
        N.RECT r; N.GetWindowRect(Handle, out r); var scr = Screen.FromRectangle(Rectangle.FromLTRB(r.L, r.T, r.R, r.B)).Bounds;
        float ps = Panel2.ScaleFor(scr, r.T - scr.Top - (int)(10 * s), st); panel = new Panel2(st, ps, false, ""); Hook(panel); panel.Tray = trayWnd;
        panel.Bottom0 = r.T - (int)(10 * s); panel.Location = new Point(Math.Max(scr.Left, Math.Min(scr.Right - panel.Width - (int)(8 * s), r.L)), panel.Bottom0 - panel.Height);
        N.SetForegroundWindow(panel.Handle); panel.Open(); if (panel != null) N.SetForegroundWindow(panel.Handle);
    }
}

class Panel2 : Form {
    public const int W = 368; const float P = 12, CW = W - 2 * P;   // 面板寬、外距、卡片寬
    static readonly Color Bg = Color.FromArgb(24, 24, 27), Card = Color.FromArgb(20, 255, 255, 255), Over = Color.FromArgb(40, 255, 255, 255), Track = Color.FromArgb(38, 255, 255, 255);
    public class Data {   // 背景執行緒整批換掉，畫面只讀
        public Proc[] Cpu = new Proc[0], Mem = new Proc[0], Io = new Proc[0], Vram = new Proc[0]; public float[] Cores = new float[0]; public double User, Kernel, Mhz, Watt;
        public Sys.PERF Perf; public uint Clock, MemClock, Fan; public bool HasFan; public List<UsbDev> Usb = new List<UsbDev>();
    }
    // 收集「面板打開時」才需要的細節
    public class Collector : IDisposable {
        Dictionary<int, Sys.Raw> prev; long[][] pc; readonly Stopwatch sw = Stopwatch.StartNew(); Sys.Pdh mhz, vram; int tick;
        public static string CpuName = ""; static readonly double BaseMhz = ReadBase();
        static double ReadBase() { try { using (var k = Registry.LocalMachine.OpenSubKey(@"HARDWARE\DESCRIPTION\System\CentralProcessor\0")) { CpuName = ((string)k.GetValue("ProcessorNameString", "")).Replace("(R)", "").Replace("(TM)", "").Trim(); int a = CpuName.IndexOf(" CPU"); if (a > 0) CpuName = CpuName.Substring(0, a); return Convert.ToDouble(k.GetValue("~MHz", 0)); } } catch { return 0; } }
        static Proc[] Top(IEnumerable<Proc> e, Func<Proc, double> f, int n) { return e.Where(x => f(x) > 0).OrderByDescending(f).Take(n).ToArray(); }
        Data last; Smi nv; public bool Fresh; string lastPage = "";
        public Data Next(string page, Stats st) {
            var d = new Data(); double dt = sw.Elapsed.TotalSeconds; bool full = last == null || prev == null || dt >= (last.Cpu.Length == 0 ? 0.4 : 0.9);
            Dictionary<int, double> vr = null;
            if (page == "gpu" || (last != null && last.Vram.Length == 0 && st.HasGpu)) {   // 開面板後先備好，切頁時不會空白
                if (vram == null) vram = new Sys.Pdh(@"\GPU Process Memory(*)\Dedicated Usage"); vr = new Dictionary<int, double>();
                foreach (var k in vram.Read()) { var a = k.Key.Split('_'); int id; if (a.Length > 1 && int.TryParse(a[1], out id)) { double o; vr.TryGetValue(id, out o); vr[id] = o + k.Value; } }
            }
            d.MemClock = (uint)st.Card.MemMhz; if (page == "gpu") { if (nv == null) nv = new Smi(); nv.Read(d); } else if (nv != null) { nv.Dispose(); nv = null; }
            var by = new Dictionary<string, Proc>();
            if (full || vr != null) {
                var cur = Sys.Procs();
                foreach (var p in cur) {
                    Proc x; if (!by.TryGetValue(p.Value.Name, out x)) by[p.Value.Name] = x = new Proc { Name = p.Value.Name }; Sys.Raw o; x.Mem += p.Value.Ws;
                    if (prev != null && prev.TryGetValue(p.Key, out o) && o.Name == p.Value.Name) { x.Cpu += Math.Max(0, p.Value.Cpu - o.Cpu) / 1e5 / dt / Environment.ProcessorCount; x.Io += Math.Max(0, p.Value.Io - o.Io) / dt; }
                    double v; if (vr != null && vr.TryGetValue(p.Key, out v)) x.Vram += v;
                }
                if (full) { prev = cur; sw.Restart(); }
            }
            d.Vram = vr != null ? Top(by.Values.Where(x => x.Vram <= st.VramUsed * 1073741824.0), x => x.Vram, 24) : last != null ? last.Vram : d.Vram;
            Sys.GetPerformanceInfo(out d.Perf, Marshal.SizeOf(typeof(Sys.PERF)));
            if (!full) { d.Cpu = last.Cpu; d.Mem = last.Mem; d.Io = last.Io; d.Cores = last.Cores; d.User = last.User; d.Kernel = last.Kernel; d.Mhz = last.Mhz; }
            else {
                d.Cpu = Top(by.Values, x => x.Cpu, 24); d.Mem = Top(by.Values, x => x.Mem, 24); d.Io = Top(by.Values, x => x.Io, 5);
                var c = Sys.Cores();
                if (pc != null && pc.Length == c.Length) { d.Cores = new float[c.Length]; double T = 0, U = 0, K = 0;
                    for (int i = 0; i < c.Length; i++) { double id = c[i][0] - pc[i][0], k = c[i][1] - pc[i][1], u = c[i][2] - pc[i][2]; if (k + u > 0) d.Cores[i] = (float)(100 * (1 - id / (k + u))); T += k + u; U += u; K += k - id; }
                    if (T > 0) { d.User = 100 * U / T; d.Kernel = 100 * K / T; } }
                pc = c; if (mhz == null) mhz = new Sys.Pdh(@"\Processor Information(_Total)\% Processor Performance"); else foreach (var v in mhz.Read().Values) d.Mhz = BaseMhz * v / 100;
            }
            d.Usb = last != null ? last.Usb : d.Usb; if (tick % 5 == 0 || page == "usb") try { int np; d.Usb = Usb.List(out np); } catch { }
            if (tick++ % 5 == 0) Sys.Space(st.Disks); if (page == "disk" && (tick % 5 == 1 || lastPage != "disk")) Sys.Temps(st.Disks); lastPage = page;
            Fresh = last == null; return last = d;
        }
        public void Dispose() { if (nv != null) nv.Dispose(); if (mhz != null) mhz.Dispose(); if (vram != null) vram.Dispose(); }
    }

    readonly Stats st; float s; volatile Data data = cache ?? new Data(); static Data cache; volatile bool closed, asleep; volatile string page = ""; readonly AutoResetEvent wake = new AutoResetEvent(false);
    List<KeyValuePair<RectangleF, string>> hits = new List<KeyValuePair<RectangleF, string>>(); string hover; public int Bottom0; public IntPtr Tray; bool glass, busy, closing, pressing, moved; Point downAt, downLoc;
    public bool Pinned; public Point Saved; public Action<Panel2> Changed; float prog, dir; Layer from, to;
    readonly System.Windows.Forms.Timer display = new System.Windows.Forms.Timer { Interval = 1500 };
    public string PageName { get { return page; } }

    // 每一頁高度相同，視窗不必改變大小，也就不會抖動
    public static float HomeH(Stats st) { return 44 + 240 + 40 + 21 * st.Disks.Count + 8 + 60 + 140 + P; }
    // 依螢幕縮放比例決定大小；螢幕太矮時自動縮小
    public static float ScaleFor(Rectangle scr, int room, Stats st) {
        uint x = 96, y; try { N.GetDpiForMonitor(N.MonitorFromPoint(new N.PT(scr.Left + scr.Width / 2, scr.Top + scr.Height / 2), 2), 0, out x, out y); } catch { }
        return Math.Max(0.6f, Math.Min(x / 96f, Math.Min((room - 16) / HomeH(st), (scr.Width - 16) / (float)W)));
    }
    public Panel2(Stats st, float s, bool pinned, string page) {
        this.st = st; this.s = s; this.page = page; Pinned = pinned; FormBorderStyle = FormBorderStyle.None; ShowInTaskbar = false; TopMost = true; StartPosition = FormStartPosition.Manual;
        AutoScaleMode = AutoScaleMode.None; SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint | ControlStyles.Opaque, true); BackColor = Color.Black; KeyPreview = true; Text = "TaskbarStatsPanel"; Fix();
        glass = Glass(this);
        display.Tick += delegate { display.Stop(); Settle(); };
        var th = new Thread(Loop); th.IsBackground = true; th.Start();
    }
    // 玻璃反光：由左上往右下淡出的柔光
    public static void Sheen(Graphics g, int w, int h) {
        using (var b = new LinearGradientBrush(new PointF(0, 0), new PointF(w * 0.9f, w * 1.1f), Color.FromArgb(40, 255, 255, 255), Color.FromArgb(0, 255, 255, 255))) { b.WrapMode = WrapMode.TileFlipXY;
            var c = new ColorBlend(4); c.Colors = new[] { Color.FromArgb(40, 255, 255, 255), Color.FromArgb(16, 255, 255, 255), Color.FromArgb(3, 255, 255, 255), Color.FromArgb(0, 255, 255, 255) }; c.Positions = new[] { 0f, 0.35f, 0.75f, 1f }; b.InterpolationColors = c;
            using (var p = new GraphicsPath()) { p.AddPolygon(new[] { new PointF(0, 0), new PointF(w * 2.244f, 0), new PointF(0, w * 1.836f) }); g.FillPath(b, p); } }
    }
    // 圓角、細框與毛玻璃：由系統（DWM）模糊背景，這裡只給深色色調
    public static bool Glass(Form f) {
        int v = 2; try { N.DwmSetWindowAttribute(f.Handle, 33, ref v, 4); int bc = 0x8C8680; N.DwmSetWindowAttribute(f.Handle, 34, ref bc, 4); } catch { }
        try { var a = new N.ACCENT { State = 4, Flags = 2, Color = 0x482A2420 }; int n = Marshal.SizeOf(a); var m = Marshal.AllocHGlobal(n); Marshal.StructureToPtr(a, m, false);
            var w = new N.WCA { Attr = 19, Data = m, Size = n }; bool ok = N.SetWindowCompositionAttribute(f.Handle, ref w) != 0; Marshal.FreeHGlobal(m); return ok; } catch { return false; }
    }
    protected override CreateParams CreateParams { get { var c = base.CreateParams; c.ExStyle |= 0x80; return c; } }
    protected override bool ShowWithoutActivation { get { return Pinned; } }
    void Fix() { var z = new Size((int)(W * s), (int)Math.Round(HomeH(st) * s)); if (Size != z) { if (Pinned || Bottom0 == 0) Size = z; else SetBounds(Left, Bottom0 - z.Height, z.Width, z.Height); } }
    public void Tick() { if (busy || closing || asleep) return; if (ask != null && (DateTime.Now - askAt).TotalSeconds > 10) ask = null; if (note != null && (DateTime.Now - noteAt).TotalSeconds > 4) note = null; Fix(); Invalidate(); }

    // ---- 轉場：畫面先畫成圖，動畫時只移動視窗或合成，不重畫文字 ----
    public class Layer : IDisposable {
        public IntPtr Dc, Bmp, Old; public int W, H;
        public Layer(int w, int h, Action<Graphics> paint) {
            W = w; H = h; using (var b = new Bitmap(w, h, PixelFormat.Format32bppPArgb)) { if (paint != null) using (var g = Graphics.FromImage(b)) paint(g); Bmp = b.GetHbitmap(Color.FromArgb(0)); }
            Dc = N.CreateCompatibleDC(IntPtr.Zero); Old = N.SelectObject(Dc, Bmp);
        }
        public void Dispose() { N.SelectObject(Dc, Old); N.DeleteObject(Bmp); N.DeleteDC(Dc); }
    }
    Layer Snap(List<KeyValuePair<RectangleF, string>> h) { return new Layer(Width, Height, g => { g.Clear(glass ? Color.FromArgb(0, 0, 0, 0) : Bg); if (glass) Sheen(g, Width, Height); new Painter(g, s, st, data, h, hover, Pinned) { ask = ask, askN = askN, note = note }.Page(page); }); }
    string ask, note; int askN; DateTime askAt, noteAt;   // 結束處理程序：先確認；確認期間凍結排行，避免點錯
    static void Put(IntPtr dc, Layer l, int x, float a) {
        if (l == null || a <= 0) return; var b = new N.BLEND { Alpha = (byte)(255 * Math.Min(1, a)), Format = 1 }; N.AlphaBlend(dc, x, 0, l.W, l.H, l.Dc, 0, 0, l.W, l.H, b);
    }
    public static void Run(int ms, Action<float> f) { var sw = Stopwatch.StartNew(); float t; do { N.DwmFlush(); t = Math.Min(1, sw.ElapsedMilliseconds / (float)ms); f(t); } while (t < 1); }
    int Travel() {   // 從工具列後方滑出；下方若還有另一個螢幕，只滑一小段
        var c = Screen.FromRectangle(new Rectangle(Left, Bottom0 - Height, Width, Height)).Bounds; var below = new Point(Left + Width / 2, c.Bottom + 20);
        return Screen.AllScreens.Any(x => x.Bounds.Contains(below)) ? (int)(24 * s) : c.Bottom - (Bottom0 - Height);
    }
    void MoveTo(int y) { N.SetWindowPos(Handle, Tray, Left, y, 0, 0, 0x1 | 0x10); }   // 疊在工具列後面
    public void Open() {
        busy = true; int y1 = Bottom0 - Height, d = Travel(); int on = 1, off = 0;
        N.DwmSetWindowAttribute(Handle, 13, ref on, 4); Top = y1; Show(); Invalidate(); Update(); N.DwmFlush();   // 先隱形在定位點畫好，否則螢幕外的部分不會被畫出來
        MoveTo(y1 + d); N.DwmFlush(); N.DwmSetWindowAttribute(Handle, 13, ref off, 4);
        Run(300, t => MoveTo(y1 + (int)Math.Round(d * Math.Pow(1 - t, 4)))); busy = false;
    }
    public void Shut() {
        if (closing || busy) return; closing = true; if (Pinned) { Close(); return; }
        int y0 = Top, d = Travel(); Run(190, t => MoveTo(y0 + (int)Math.Round(d * t * t * t))); Close();
    }
    void Act(string h) {
        if (h == "unit") NetUnit.Toggle(); else if (h == "pin") Pin(!Pinned); else if (h.StartsWith("end:")) { ask = h.Substring(4); askAt = DateTime.Now; askN = Sys.Count(ask); hover = null; Invalidate(); }
        else if (h == "end0") { ask = null; Invalidate(); }
        else if (h == "end!") { var n = ask; ask = null; int bad = 0, ok = 0; if (n != null && Sys.CanEnd(n)) foreach (var p in Process.GetProcessesByName(n)) { try { p.Kill(); ok++; } catch (InvalidOperationException) { } catch { bad++; } p.Dispose(); }
            note = bad == 0 ? Lang.L("已結束 ", "Ended ") + n : ok == 0 ? Lang.L("無法結束 ", "Could not end ") + n + Lang.L("（權限不足）", " (access denied)") : Lang.L("已結束 ", "Ended ") + n + Lang.L(" 的 ", ": ") + ok + Lang.L(" 個，", " ended, ") + bad + Lang.L(" 個權限不足", " denied"); noteAt = DateTime.Now; wake.Set(); Invalidate(); }
        else Go(h == "back" ? "" : h);
    }
    void Go(string p) {
        if (busy || closing || p == page) return; ask = note = null; from = Snap(null); dir = p == "" ? -1 : 1; page = p; hover = null; Cursor = Cursors.Default; to = Snap(null); wake.Set();
        busy = true; Run(200, t => { prog = 1 - (1 - t) * (1 - t) * (1 - t); Invalidate(); Update(); }); busy = false; from.Dispose(); to.Dispose(); from = to = null; Invalidate(); if (Pinned && Changed != null) Changed(this);
    }
    void Loop() {
        using (var c = new Collector()) while (!closed) {
            if (asleep) { wake.WaitOne(5000); continue; }
            try { var nd = c.Next(page, st); if (ask == null) data = nd; if (nd.Cpu.Length > 0) cache = nd; BeginInvoke((Action)Tick); } catch { }
            wake.WaitOne(data.Cpu.Length == 0 || c.Fresh ? 500 : 2000);
        }
    }

    // ---- 釘選：成為獨立視窗，可拖到任何螢幕 ----
    void Pin(bool on) { if (on == Pinned) return; if (on) { Pinned = true; Saved = Location; TopMost = true; if (Changed != null) Changed(this); Invalidate(); } else Shut(); }
    public void Settle() {   // 螢幕增減後：原本的螢幕還在就放回去，不在就先隱藏
        if (!Pinned || closing) return; var mid = new Point(Saved.X + Width / 2, Saved.Y + Math.Min(Height / 2, 200)); var sc = Screen.AllScreens.FirstOrDefault(x => x.Bounds.Contains(mid));
        if (sc == null) { asleep = true; Hide(); return; }
        s = ScaleFor(sc.Bounds, sc.WorkingArea.Height, st); Fix(); Location = Clamp(Saved, sc.WorkingArea); if (!Visible) Show(); asleep = false; wake.Set(); Invalidate();
    }
    Point Clamp(Point p, Rectangle a) { return new Point(Math.Max(a.Left, Math.Min(a.Right - Width, p.X)), Math.Max(a.Top, Math.Min(a.Bottom - Height, p.Y))); }
    void SendTo(Screen sc) { Pin(true); Saved = new Point(sc.WorkingArea.Right - 40 - Width, sc.WorkingArea.Top + 40); Settle(); Saved = Location; if (Changed != null) Changed(this); }
    void ShowMenu() {
        var l = new List<Flyout.Item> { Flyout.Go(Pinned ? 0xE77A : 0xE718, Pinned ? Lang.L("取消釘選並關閉", "Unpin and close") : Lang.L("釘選", "Pin"), () => Pin(!Pinned)), Flyout.Line() }; int i = 0;
        foreach (var sc in Screen.AllScreens) { var to = sc; i++; l.Add(Flyout.Go(0xE7F4, Lang.L("釘選至螢幕 ", "Pin to display ") + i, sc.Bounds.Width + " × " + sc.Bounds.Height + (sc.Primary ? Lang.L("，主螢幕", ", main") : ""), () => SendTo(to))); }
        inMenu = true; var m = new Flyout(() => l, s); m.FormClosed += delegate { inMenu = false; if (!Pinned && !closing && !IsDisposed) Activate(); }; m.Pop(Cursor.Position.X, Cursor.Position.Y, false);
    }
    bool inMenu;
    protected override void WndProc(ref Message m) {
        base.WndProc(ref m); if (m.Msg == 0x7E && Pinned) { display.Stop(); display.Start(); }
        if (m.Msg == 0x2E0 && Pinned && !busy) { var sc = Screen.FromControl(this); s = ScaleFor(sc.Bounds, sc.WorkingArea.Height, st); Fix(); Invalidate(); }
    }
    protected override void OnDeactivate(EventArgs e) { base.OnDeactivate(e); if (!Pinned && !inMenu) BeginInvoke((Action)delegate { if (!Pinned) Shut(); }); }
    protected override void OnKeyDown(KeyEventArgs e) { if (e.KeyCode == Keys.Escape || e.KeyCode == Keys.Back) { if (page != "") Go(""); else if (e.KeyCode == Keys.Escape && !Pinned) Shut(); } }
    protected override void OnFormClosed(FormClosedEventArgs e) { closed = true; display.Dispose(); wake.Set(); base.OnFormClosed(e); }
    string At(Point p) { foreach (var h in hits) if (h.Key.Contains(p.X / s, p.Y / s)) return h.Value; return null; }
    protected override void OnMouseDown(MouseEventArgs e) { if (e.Button == MouseButtons.Left) { pressing = true; moved = false; downAt = Cursor.Position; downLoc = Location; } }
    protected override void OnMouseMove(MouseEventArgs e) {
        if (pressing) { var c = Cursor.Position; int dx = c.X - downAt.X, dy = c.Y - downAt.Y; if (!moved && Math.Abs(dx) + Math.Abs(dy) > 10 * s) { moved = true; Pin(true); } if (moved) { Location = new Point(downLoc.X + dx, downLoc.Y + dy); return; } }
        var h = At(e.Location); if (h == hover) return; hover = h; Cursor = h == null ? Cursors.Default : Cursors.Hand; Invalidate();
    }
    protected override void OnMouseLeave(EventArgs e) { if (hover != null) { hover = null; Invalidate(); } }
    protected override void OnMouseUp(MouseEventArgs e) {
        if (e.Button == MouseButtons.XButton1) { Go(""); return; } if (e.Button == MouseButtons.Right) { ShowMenu(); return; } if (e.Button != MouseButtons.Left || !pressing) return; pressing = false;
        if (moved) { Location = Clamp(Location, Screen.FromControl(this).WorkingArea); Saved = Location; if (Changed != null) Changed(this); return; }
        var h = At(e.Location); if (h != null) Act(h);
    }
    protected override void OnPaint(PaintEventArgs e) {   // 帶透明度的點陣圖直接貼上，保留 alpha 給系統合成
        if (from != null && to != null) {
            using (var c = new Layer(Width, Height, null)) { int d = (int)(18 * s); Put(c.Dc, from, (int)(-dir * d * prog), 1 - prog * 1.5f); Put(c.Dc, to, (int)(dir * d * (1 - prog)), (prog - 0.2f) / 0.8f); IntPtr w = e.Graphics.GetHdc(); N.BitBlt(w, 0, 0, Width, Height, c.Dc, 0, 0, 0xCC0020); e.Graphics.ReleaseHdc(w); }
            return;
        }
        var h = new List<KeyValuePair<RectangleF, string>>();
        using (var l = Snap(h)) { IntPtr w = e.Graphics.GetHdc(); N.BitBlt(w, 0, 0, Width, Height, l.Dc, 0, 0, 0xCC0020); e.Graphics.ReleaseHdc(w); }
        hits = h;
    }
    public static void Shot(string file, string page, Stats st, Data d, float s) {
        using (var b = new Bitmap((int)(W * s), (int)Math.Round(HomeH(st) * s))) { using (var g = Graphics.FromImage(b)) { g.Clear(Bg); new Painter(g, s, st, d, null, null, false).Page(page); } b.Save(file); }
    }

    class Painter {
        readonly Graphics g; readonly float s; readonly Stats st; readonly Data d; readonly List<KeyValuePair<RectangleF, string>> hits; readonly string hover; readonly bool pinned; readonly float H; float y = P;
        static readonly Dictionary<string, Font> fonts = new Dictionary<string, Font>();
        public Painter(Graphics g, float s, Stats st, Data d, List<KeyValuePair<RectangleF, string>> hits, string hover, bool pinned) { this.pinned = pinned; H = HomeH(st); this.g = g; this.s = s; this.st = st; this.d = d; this.hits = hits; this.hover = hover; g.SmoothingMode = SmoothingMode.AntiAlias; g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit; }
        Font F(float px, bool bold) { var k = px * s + (bold ? "b" : "") + (Lang.En ? "e" : ""); Font f; if (!fonts.TryGetValue(k, out f)) fonts[k] = f = Draw.F(px * s, bold); return f; }
        void T(string t, float px, bool b, Color c, float x, float yy) { Draw.Text(g, t, F(px, b), c, x * s, yy * s); }
        void TR(string t, float px, bool b, Color c, float r, float yy) { Draw.TextR(g, t, F(px, b), c, r * s, yy * s); }
        void Num(string t, float px, Color c, float x, float yy) {   // 大數字用 Segoe UI Semibold，較俐落
            var k = "n" + px * s; Font f; if (!fonts.TryGetValue(k, out f)) fonts[k] = f = new Font("Segoe UI Semibold", px * s, FontStyle.Regular, GraphicsUnit.Pixel); Draw.Text(g, t, f, c, x * s, yy * s);
        }
        // 圖示字型，置中於 (cx, cy)
        void Icon(int code, float px, Color c, float cx, float cy) {
            var k = "i" + px * s; Font f; if (!fonts.TryGetValue(k, out f)) fonts[k] = f = new Font(Draw.IconFont, px * s, FontStyle.Regular, GraphicsUnit.Pixel); var ch = ((char)code).ToString(); var z = g.MeasureString(ch, f, 9999, StringFormat.GenericTypographic);
            var old = g.TextRenderingHint; g.TextRenderingHint = TextRenderingHint.AntiAlias; Draw.Text(g, ch, f, c, cx * s - z.Width / 2, cy * s - z.Height / 2); g.TextRenderingHint = old;
        }
        void Chip(int code, Color c, float x, float yy) { Box(x, yy, 22, 22, Draw.Small, Color.FromArgb(48, c)); Icon(code, 13, c, x + 11, yy + 11.5f); }
        float Wd(string t, float px, bool b) { return g.MeasureString(t, F(px, b), 9999, StringFormat.GenericTypographic).Width / s; }
        string Cut(string t, float px, float max) { if (Wd(t, px, false) <= max) return t; while (t.Length > 1 && Wd(t + "…", px, false) > max) t = t.Substring(0, t.Length - 1); return t.TrimEnd() + "…"; }
        void Box(float x, float yy, float w, float h, float r, Color c) { if (w <= 0) return; using (var p = Draw.Round(new RectangleF(x * s, yy * s, w * s, h * s), Math.Min(2 * r, Math.Min(w, h)) * s)) using (var b = new SolidBrush(c)) g.FillPath(b, p); }
        void Half(float x, float w, string link) { bool ov = hover == link; Pane(52, ov, x, w); if (hits != null) hits.Add(new KeyValuePair<RectangleF, string>(new RectangleF(x, y, w, 52), link)); Icon(0xE76C, 9, ov ? Draw.Ink : Draw.Dim, x + w - 15, y + 15); }
        void Pane(float h, bool ov) { Pane(h, ov, P, CW); }
        void Pane(float h, bool ov, float px, float pw) {   // 卡片：均勻填色，四邊等寬的細線（對齊像素，不會有粗有細）
            float w = Math.Max(1, (float)Math.Round(0.75f * s)), a = (float)Math.Round(px * s), b0 = (float)Math.Round(y * s);
            var r = new RectangleF(a + w / 2, b0 + w / 2, (float)Math.Round((px + pw) * s) - a - w, (float)Math.Round((y + h) * s) - b0 - w); g.PixelOffsetMode = PixelOffsetMode.Half;
            using (var p = Draw.Round(r, 2 * Draw.Big * s)) { using (var b = new LinearGradientBrush(new RectangleF(r.X, r.Y - 1, r.Width, r.Height + 2), Color.FromArgb(ov ? 52 : 28, 255, 255, 255), Color.FromArgb(ov ? 24 : 7, 255, 255, 255), 90f)) g.FillPath(b, p); using (var pen = new Pen(Color.FromArgb(ov ? 104 : 62, 255, 255, 255), w)) g.DrawPath(pen, p); }
            g.PixelOffsetMode = PixelOffsetMode.Default;
        }
        void Meter(float x, float yy, float w, float h, double v, Color c) { Box(x, yy, w, h, h / 2, Track); v = Math.Max(0, Math.Min(100, v)); if (v <= 0) return; if (v >= 90) c = Draw.Red; float mw = Math.Max(h, (float)(w * v / 100)); using (var p = Draw.Round(new RectangleF(x * s, yy * s, mw * s, h * s), h * s)) using (var b = new LinearGradientBrush(new RectangleF(x * s - 1, yy * s, w * s + 2, h * s), Color.FromArgb(c.R * 3 / 4, c.G * 3 / 4, c.B * 3 / 4), c, 0f)) g.FillPath(b, p); }
        void CardBox(float h, string link) { bool ov = link != null && hover == link; Pane(h, ov); if (link != null) { if (hits != null) hits.Add(new KeyValuePair<RectangleF, string>(new RectangleF(P, y, CW, h), link)); Icon(0xE76C, 9, ov ? Draw.Ink : Draw.Dim, P + CW - 15, y + 17); } }
        void Line(float x, float yy, float w, float h, Hist a, float max, Color c, bool fill, bool dot = true) {
            int n = a.V.Count; if (n < 2 || max <= 0) return; var pts = new PointF[n]; float step = w / (Hist.Max - 1);
            for (int i = 0; i < n; i++) pts[i] = new PointF((x + w - (n - 1 - i) * step) * s, (yy + h - 1 - Math.Min(1, a.V[i] / max) * (h - 2)) * s);
            float bottom = (yy + h) * s;
            using (var path = new GraphicsPath()) {
                for (int i = 1; i < n; i++) { float mx = (pts[i - 1].X + pts[i].X) / 2; path.AddBezier(pts[i - 1], new PointF(mx, pts[i - 1].Y), new PointF(mx, pts[i].Y), pts[i]); }   // 平滑但不會超出實際數值
                using (var pen = new Pen(c, 1.6f * s)) { pen.LineJoin = LineJoin.Round; pen.StartCap = LineCap.Round;
                    if (fill) using (var area = (GraphicsPath)path.Clone()) { area.AddLine(pts[n - 1].X, bottom, pts[0].X, bottom); area.CloseFigure(); using (var b = new LinearGradientBrush(new RectangleF(0, yy * s - 1, 10, h * s + 2), Color.FromArgb(120, c), Color.FromArgb(6, c), 90f)) g.FillPath(b, area); }
                    g.DrawPath(pen, path); } }
            if (!dot) return;
            float q = 2.2f * s; using (var b = new SolidBrush(c)) g.FillEllipse(b, pts[n - 1].X - q, pts[n - 1].Y - q, 2 * q, 2 * q);
        }
        void Base(float x, float yy, float w, float h) { using (var p = new Pen(Color.FromArgb(30, 255, 255, 255), 1)) { g.DrawLine(p, x * s, (yy + h) * s, (x + w) * s, (yy + h) * s); g.DrawLine(p, x * s, (yy + h / 2) * s, (x + w) * s, (yy + h / 2) * s); } }
        static string GB(double b) { return b >= 1e12 ? (b / 1099511627776.0).ToString("0.00") + " TB" : b >= 1048576000 ? (b / 1073741824.0).ToString(b < 107374182400.0 ? "0.0" : "0") + " GB" : (b / 1048576).ToString("0") + " MB"; }
        static float Peak(float min, params Hist[] h) { float m = min; foreach (var a in h) foreach (var v in a.V) if (v * 1.1f > m) m = v * 1.1f; return m; }
        Color Hot(double v, Color c) { return v >= 90 ? Draw.Red : c; }

        // 總覽方格：圖示、名稱、大數字、補充資訊，底部為貼齊卡片邊緣的走勢圖
        void Tile(string page, float x, float w, int icon, string name, double v, string right, string sub, Hist h, Color c) {
            TileBack(page, x, w, h, 100, c, null, c); Chip(icon, c, x + 12, y + 11); T(name, 12, false, Draw.Dim, x + 41, y + 14);
            Num(v.ToString("0") + "%", 25, page == "gpu" ? Draw.Ink : Hot(v, Draw.Ink), x + 11, y + 35); TR(right, 11, false, st.Temp >= 85 && page == "gpu" ? Draw.Red : Draw.Dim, x + w - 13, y + 50); T(Cut(sub, 11, w - 24), 11, false, Draw.Dim, x + 13, y + 67);
        }
        void TileBack(string page, float x, float w, Hist h, float max, Color c, Hist h2, Color c2) {
            bool ov = hover == page; Pane(112, ov, x, w); if (hits != null) hits.Add(new KeyValuePair<RectangleF, string>(new RectangleF(x, y, w, 112), page));
            var keep = g.Save(); using (var p = Draw.Round(new RectangleF((x + 1) * s, (y + 1) * s, (w - 2) * s, 110 * s), 2 * (Draw.Big - 1) * s)) g.SetClip(p, CombineMode.Intersect);
            Line(x, y + 84, w, 27, h, max, c, true, false); if (h2 != null) Line(x, y + 84, w, 27, h2, max, c2, false, false); g.Restore(keep); Icon(0xE76C, 9, ov ? Draw.Ink : Draw.Dim, x + w - 16, y + 22);
        }
        public void Page(string p) {
            if (p == "cpu") Cpu(); else if (p == "gpu") Gpu(); else if (p == "ram") Ram(); else if (p == "net") Net(); else if (p == "disk") Dsk(); else if (p == "ups") UpsPage(); else if (p == "usb") UsbPage(); else Home();
        }
        // 共用標題列：返回、標題、說明、釘選
        void Head(string name, string sub, bool back) {
            float x = P + 4; if (back) { if (hits != null) hits.Add(new KeyValuePair<RectangleF, string>(new RectangleF(P, 8, 150, 28), "back")); if (hover == "back") Box(P, 8, 34 + Wd(name, 15, true), 28, Draw.Small, Over);
                Icon(0xE76B, 11, Draw.Ink, x + 8, 22); x += 22; }
            T(name, 15, true, Draw.Ink, x, 12); float px = P + CW - 28; TR(Cut(sub, 11, px - 14 - x - Wd(name, 15, true)), 11, false, Draw.Dim, px - 6, 15.5f);
            if (hits != null) hits.Add(new KeyValuePair<RectangleF, string>(new RectangleF(px, 8, 28, 28), "pin")); if (pinned || hover == "pin") Box(px, 8, 28, 28, Draw.Small, pinned ? Color.FromArgb(hover == "pin" ? 120 : 80, Draw.Blue) : Over);
            Icon(pinned ? 0xE841 : 0xE718, 14, pinned ? Color.White : Draw.Dim, px + 14, 22); y = 44;
        }
        void Home() {
            Head(Lang.L("系統狀態", "System"), Lang.L("運作時間 ", "Up ") + Up(), false);
            float tw = (CW - 8) / 2, x1 = P, x2 = P + tw + 8, y1 = y;
            Tile("cpu", x1, tw, 0xEEA1, "CPU", st.Cpu.Last, d.Mhz > 0 ? (d.Mhz / 1000).ToString("0.0") + " GHz" : "", Environment.ProcessorCount + Lang.L(" 個邏輯核心", " logical cores"), st.Cpu, Draw.Blue);
            if (st.HasGpu) { Tile("gpu", x2, tw, 0xE7F4, "GPU", st.Gpu.Last, st.TempText, "VRAM " + st.VramUsed.ToString("0.0") + " / " + st.VramTotal.ToString("0") + " GB", st.Gpu, Draw.Green); y += 120; }
            float rx = st.HasGpu ? x1 : x2; Tile("ram", rx, tw, 0xEEA0, "RAM", st.Ram.Last, "", st.RamUsed.ToString("0.0") + " / " + st.RamTotal.ToString("0.0") + " GB", st.Ram, Draw.Purple); if (!st.HasGpu) y += 120;
            float nx = st.HasGpu ? x2 : x1, nw = st.HasGpu ? tw : CW; TileBack("net", nx, nw, st.Down, Peak(102400, st.Down, st.Up), Draw.Teal, st.Up, Draw.Orange); Chip(0xE774, Draw.Teal, nx + 12, y + 11); T(Lang.L("網路", "Network"), 12, false, Draw.Dim, nx + 41, y + 14);
            Icon(0xE74B, 11, Draw.Teal, nx + 19, y + 50); T(NetUnit.Rate(st.Down.Last), 13, true, Draw.Ink, nx + 32, y + 41); Icon(0xE74A, 11, Draw.Orange, nx + 19, y + 71); T(NetUnit.Rate(st.Up.Last), 13, true, Draw.Ink, nx + 32, y + 62); y = y1 + 240;
            var ds = st.Disks; CardBox(34 + ds.Count * 21 + 6, "disk"); T(Lang.L("磁碟", "Drives"), 12, false, Draw.Dim, P + 14, y + 10); TR(Lang.L("讀取 ", "Read ") + Stats.Rate(ds.Sum(a => a.RBps)) + Lang.L("    寫入 ", "    Write ") + Stats.Rate(ds.Sum(a => a.WBps)), 11, false, Draw.Dim, P + CW - 28, y + 11);
            float q = y + 34; foreach (var k in Order(ds)) {
                T(Name(k), 12, true, Draw.Ink, P + 14, q); double u = k.Total > 0 ? 100 * k.Used / k.Total : 0; Meter(P + 44, q + 5.5f, 120, 6, u, Draw.Teal); TR(u.ToString("0") + "%", 11, false, Hot(u, Draw.Dim), P + 202, q + 1);
                double io = k.RBps + k.WBps; TR(io < 1024 ? Lang.L("閒置", "Idle") : Stats.Rate(io), 11, false, io < 1024 ? Color.FromArgb(170, 170, 178) : Draw.Ink, P + CW - 14, q + 1); q += 21;
            } y += 34 + ds.Count * 21 + 14;
            { var u = st.Ups; float hw = (CW - 8) / 2; bool two = u.Ok;   // UPS 與 USB 並排
                if (two) { Half(P, hw, "ups"); Icon(0xE945, 11, u.Online ? Draw.Green : Draw.Orange, P + 19, y + 15); T("UPS", 11, false, Draw.Dim, P + 29, y + 8); T(u.Charge.ToString("0") + "%", 14, true, u.Online ? Draw.Ink : Draw.Orange, P + 14, y + 24); TR(u.Online ? Lang.L("市電供應中", "On utility") : Lang.L("剩 ", "") + u.Minutes.ToString("0") + Lang.L(" 分鐘", " min"), 11, false, u.Online ? Draw.Dim : Draw.Orange, P + hw - 14, y + 27); }
                float x = two ? P + hw + 8 : P, w = two ? hw : CW; Half(x, w, "usb"); Icon(0xE88E, 12, Draw.Teal, x + 20, y + 15); T("USB", 11, false, Draw.Dim, x + 31, y + 8); T(d.Usb.Count(a => !a.Hub).ToString(), 14, true, Draw.Ink, x + 14, y + 24); TR(Lang.L("已連接裝置", "connected"), 11, false, Draw.Dim, x + w - 14, y + 27); y += 60; }
            List(Lang.L("CPU 使用率排行", "Top CPU"), d.Cpu, 5, a => a.Cpu.ToString("0.0") + "%", a => a.Cpu, 100, Draw.Blue);
        }
        static IEnumerable<Disk> Order(List<Disk> l) { return l.OrderBy(a => a.Letters == "" ? "~" + a.Num : a.Letters); }
        static string Name(Disk k) { return k.Letters == "" ? "#" + k.Num : string.Join(" ", k.Letters.Split(' ').Select(a => a + ":")); }
        static string Up() { var t = TimeSpan.FromMilliseconds(Sys.GetTickCount64()); return t.Days > 0 ? t.Days + Lang.L(" 天 ", "d ") + t.Hours + Lang.L(" 小時", "h") : t.Hours + Lang.L(" 小時 ", "h ") + t.Minutes + Lang.L(" 分", "m"); }
        void Btn(string t, float x, float yy, string link, Color c) { Box(x, yy, 42, 18, Draw.Small, hover == link ? Color.FromArgb(255, c) : Color.FromArgb(190, c)); T(t, 11, false, Color.White, x + (42 - Wd(t, 11, false)) / 2, yy + 1.5f); if (hits != null) hits.Add(new KeyValuePair<RectangleF, string>(new RectangleF(x, yy, 42, 18), link)); }
        public string ask, note; public int askN;
        void List(string title, IEnumerable<Proc> ps, int rows, Func<Proc, string> txt, Func<Proc, double> val, double max, Color c) {
            if (rows == 0) rows = Math.Max(1, (int)((H - P - y - 40) / 20)); float card = H - P - y;   // 排行填滿剩餘高度
            var a = ps.Take(rows).ToArray(); CardBox(card, null); T(note ?? title, 12, false, note != null ? Draw.Orange : Draw.Dim, P + 14, y + 10); float q = y + 33; if (a.Length == 0) T(Lang.L("讀取中…", "Loading…"), 12, false, Draw.Dim, P + 14, q);
            if (max <= 0 && a.Length > 0) max = val(a[0]);
            foreach (var x in a) {
                var rr = new RectangleF(P + 8, q - 2, CW - 16, 20); bool can = Sys.CanEnd(x.Name);
                if (ask == x.Name) {   // 二次確認
                    Box(rr.X, rr.Y, rr.Width, rr.Height, Draw.Small, Color.FromArgb(110, Draw.Red)); T(Cut(Lang.L("結束「", "End ") + x.Name + Lang.L("」？", "?"), 12, 130) + Lang.L("（", " (") + askN + Lang.L(" 個）", ")"), 12, false, Color.White, P + 14, q);
                    float bx = P + CW - 100; Btn(Lang.L("結束", "End"), bx, q - 1, "end!", Draw.Red); Btn(Lang.L("取消", "Cancel"), bx + 46, q - 1, "end0", Color.FromArgb(110, 110, 118)); q += 20; continue;
                }
                if (can && hits != null) hits.Add(new KeyValuePair<RectangleF, string>(rr, "end:" + x.Name)); if (can && hover == "end:" + x.Name) Box(rr.X, rr.Y, rr.Width, rr.Height, Draw.Small, Over);
                float bw = (float)((CW - 16) * Math.Min(1, val(x) / max)); if (bw >= 8) Box(P + 8, q - 1, bw, 18, Draw.Small, Color.FromArgb(75, c)); T(Cut(x.Name, 12, 220), 12, false, Draw.Ink, P + 14, q); TR(txt(x), 12, false, Draw.Ink, P + CW - 14, q); q += 20; }
            y += card;
        }
        void Big(string val, Color c, string right, Hist h, float max, Hist h2, Color c2, float gh = 66, string ago = null) {
            CardBox(gh + 66, null); Num(val, 28, c, P + 13, y + 5); TR(right, 11, false, Draw.Dim, P + CW - 14, y + 20); float x = P + 14, w = CW - 28; Base(x, y + 46, w, gh); Line(x, y + 46, w, gh, h, max, c, true); if (h2 != null) Line(x, y + 46, w, gh, h2, max, c2, false);
            T(ago ?? Lang.L("3 分鐘前", "3 min ago"), 9.5f, false, Draw.Dim, x, y + gh + 49); TR(Lang.L("目前", "Now"), 9.5f, false, Draw.Dim, x + w, y + gh + 49); y += gh + 74;
        }
        void Facts(params string[] kv) {
            int rows = (kv.Length / 2 + 1) / 2; float h = rows * 38 + 10; CardBox(h, null);
            for (int i = 0; i < kv.Length / 2; i++) { float x = P + 14 + (i % 2) * (CW / 2), q = y + 9 + i / 2 * 38; T(kv[2 * i], 11, false, Draw.Dim, x, q); T(Cut(kv[2 * i + 1], 13, CW / 2 - 18), 13, false, Draw.Ink, x, q + 14); } y += h + 8;
        }
        void Cpu() {
            Head("CPU", Collector.CpuName, true); Big(st.Cpu.Last.ToString("0") + "%", Hot(st.Cpu.Last, Draw.Blue), "", st.Cpu, 100, null, Draw.Blue);
            // 核心長條：依核心數自動分排與縮小，每排數量平均
            int n = Math.Max(Environment.ProcessorCount, d.Cores.Length), per = n <= 16 ? n : n <= 32 ? (n + 1) / 2 : 32, rows = (n + per - 1) / per; float gap = per <= 16 ? 6 : 3, bh = rows == 1 ? 40 : rows == 2 ? 30 : 20, h = 32 + rows * (bh + 6) + 6; CardBox(h, null); T(Lang.L("核心使用率", "Per core"), 12, false, Draw.Dim, P + 14, y + 10); if (n > 16) TR(n.ToString(), 11, false, Draw.Dim, P + CW - 14, y + 11); float bw = (CW - 28 - (per - 1) * gap) / per;
            for (int i = 0; i < n; i++) { float v = i < d.Cores.Length ? d.Cores[i] : 0, x = P + 14 + i % per * (bw + gap), q = y + 32 + i / per * (bh + 6); Box(x, q, bw, bh, Math.Min(Draw.Small, bw / 3), Track); if (v > 0) { float f = Math.Max(2, bh * v / 100); Box(x, q + bh - f, bw, f, Math.Min(Math.Min(Draw.Small, bw / 3), f / 2), Hot(v, Draw.Blue)); } } y += h + 8;
            Facts(Lang.L("使用者", "User"), d.User.ToString("0.0") + "%", Lang.L("系統", "System"), d.Kernel.ToString("0.0") + "%", Lang.L("時脈", "Clock"), d.Mhz > 0 ? (d.Mhz / 1000).ToString("0.00") + " GHz" : "—", Lang.L("運作時間", "Uptime"), Up(), Lang.L("處理程序", "Processes"), d.Perf.Procs.ToString("N0"), Lang.L("執行緒", "Threads"), d.Perf.Threads.ToString("N0"));
            List(Lang.L("CPU 使用率排行", "Top CPU"), d.Cpu, 0, a => a.Cpu.ToString("0.0") + "%", a => a.Cpu, 100, Draw.Blue);
        }
        void Gpu() {
            Head("GPU", st.GpuName.Replace("NVIDIA GeForce ", ""), true); Big(st.Gpu.Last.ToString("0") + "%", Draw.Green, "", st.Gpu, 100, null, Draw.Green);
            CardBox(48, null); T("VRAM", 12, false, Draw.Dim, P + 14, y + 8); TR(st.VramUsed.ToString("0.0") + " / " + st.VramTotal.ToString("0.0") + " GB", 12, false, Draw.Ink, P + CW - 14, y + 8); Meter(P + 14, y + 31, CW - 28, 7, st.Vram.Last, Draw.Green); y += 56;
            Facts(Lang.L("溫度", "Temperature"), st.TempText, Lang.L("耗電", "Power"), d.Watt > 0 ? d.Watt.ToString("0") + " W" : !Smi.Has && st.Card.Power > 0 ? st.Card.Power.ToString("0") + "% TDP" : "—", Lang.L("核心時脈", "Core clock"), (d.Clock > 0 ? d.Clock + " MHz" : "—"), Lang.L("VRAM 時脈", "VRAM clock"), (d.MemClock > 0 ? d.MemClock + " MHz" : "—"), Lang.L("風扇", "Fan"), d.HasFan ? (d.Fan == 0 ? Lang.L("停止", "Stopped") : d.Fan + "%") : "—", Lang.L("可用 VRAM", "VRAM available"), (st.VramTotal - st.VramUsed).ToString("0.0") + " GB");
            List(Lang.L("VRAM 使用量排行", "Top VRAM"), d.Vram, 0, a => GB(a.Vram), a => a.Vram, st.VramTotal * 1073741824.0, Draw.Green);
        }
        void Ram() {
            double pg = d.Perf.Page.ToInt64(); Head("RAM", Lang.L("總計 ", "Total ") + st.RamTotal.ToString("0.0") + " GB", true); Big(st.Ram.Last.ToString("0") + "%", Hot(st.Ram.Last, Draw.Purple), st.RamUsed.ToString("0.0") + " / " + st.RamTotal.ToString("0.0") + " GB", st.Ram, 100, null, Draw.Purple, 110);
            Facts(Lang.L("可用", "Available"), (st.RamTotal - st.RamUsed).ToString("0.0") + " GB", Lang.L("快取", "Cached"), GB(d.Perf.Cache.ToInt64() * pg), Lang.L("已認可", "Committed"), GB(d.Perf.Commit.ToInt64() * pg), Lang.L("認可上限", "Commit limit"), GB(d.Perf.Limit.ToInt64() * pg));
            List(Lang.L("RAM 使用量排行", "Top RAM"), d.Mem, 0, a => GB(a.Mem), a => a.Mem, 0, Draw.Purple);
        }
        void Net() {
            Head(Lang.L("網路", "Network"), st.NicName == "" ? Lang.L("未連線", "Not connected") : st.NicName, true); float gh = (H - P - 44 - 132) / 2 - 74;   // 兩張圖平分剩餘高度
            if (hits != null) hits.Add(new KeyValuePair<RectangleF, string>(new RectangleF(P, y, CW, 2 * gh + 140), "unit"));   // 點圖表切換單位
            Big("↓ " + NetUnit.Rate(st.Down.Last), Draw.Teal, Lang.L("下載・點擊切換單位", "Download · click to switch unit"), st.Down, Peak(102400, st.Down), null, Draw.Teal, gh); Big("↑ " + NetUnit.Rate(st.Up.Last), Draw.Orange, Lang.L("上傳", "Upload"), st.Up, Peak(102400, st.Up), null, Draw.Orange, gh);
            Facts(Lang.L("累計下載", "Downloaded"), GB(st.DownSum), Lang.L("累計上傳", "Uploaded"), GB(st.UpSum), Lang.L("連線速度", "Link speed"), st.NicSpeed, Lang.L("區域 IP 位址", "Local IP"), st.NicIp, Lang.L("下載峰值（3 分鐘）", "Peak download (3 min)"), NetUnit.Rate(st.Down.V.DefaultIfEmpty(0).Max()), Lang.L("上傳峰值（3 分鐘）", "Peak upload (3 min)"), NetUnit.Rate(st.Up.V.DefaultIfEmpty(0).Max()));
        }
        void UpsPage() {
            var u = st.Ups; Head("UPS", u.Model, true); if (!u.Ok) { CardBox(48, null); T(Lang.L("未偵測到 UPS", "No UPS detected"), 12, false, Draw.Dim, P + 14, y + 15); return; }
            var c = u.Charge <= 25 ? Draw.Red : u.Online ? Draw.Green : Draw.Orange; CardBox(80, null); Num(u.Charge.ToString("0") + "%", 28, c, P + 13, y + 5); TR(u.Online ? Lang.L("市電供應中", "On utility") : Lang.L("電池供電中", "On battery"), 12, false, u.Online ? Draw.Dim : Draw.Orange, P + CW - 14, y + 19); Box(P + 14, y + 54, CW - 28, 8, 4, Track); Box(P + 14, y + 54, (float)Math.Max(8, (CW - 28) * u.Charge / 100), 8, 4, c); y += 88;
            Func<double, string, string> f = (v, k) => v < 0 ? "—" : v.ToString("0") + k;
            Facts(Lang.L("預估供電時間", "Est. runtime"), f(u.Minutes, Lang.L(" 分鐘", " min")), Lang.L("電池狀態", "Battery"), u.Charging ? Lang.L("充電中", "Charging") : !u.Online ? Lang.L("放電中", "Discharging") : u.Charge >= 100 ? Lang.L("已充滿", "Full") : Lang.L("待機", "Standby"), Lang.L("輸出功率", "Output"), f(u.Watt, " W"), Lang.L("負載", "Load"), f(u.Load, "%"), Lang.L("輸入電壓", "Input voltage"), f(u.In, " V"), Lang.L("輸出電壓", "Output voltage"), f(u.Out, " V"));
            lock (st.Load) Big(f(u.Load, "%"), Hot(u.Load, Draw.Blue), Lang.L("負載", "Load"), st.Load, 100, null, Draw.Blue, H - P - y - 66, Lang.L("15 分鐘前", "15 min ago"));
        }
        void UsbPage() {
            var l = d.Usb.OrderBy(a => a.Hub).ToList(); Head("USB", l.Count(a => !a.Hub) + Lang.L(" 個裝置", " devices"), true); CardBox(H - P - y, null); float q = y + 10; if (l.Count == 0) T(Lang.L("讀取中…", "Loading…"), 12, false, Draw.Dim, P + 14, q);
            foreach (var a in l) { if (q + 40 > H - P) break; T(Cut(a.Name, 13, 220), 13, false, Draw.Ink, P + 14, q); T(Cut(a.Hub ? Lang.L("集線器", "Hub") : a.Kind == a.Name ? "" : Lang.En && a.Kind == "USB 輸入裝置" ? "USB Input Device" : a.Kind, 11, 220), 11, false, Draw.Dim, P + 14, q + 17); TR(a.Speed, 12, false, Draw.Teal, P + CW - 14, q + 8); q += 42; using (var pen = new Pen(Color.FromArgb(22, 255, 255, 255), 1)) g.DrawLine(pen, (P + 14) * s, (q - 5) * s, (P + CW - 14) * s, (q - 5) * s); }
        }
        void Dsk() {
            var ds = st.Disks; Head(Lang.L("磁碟", "Drives"), ds.Count + Lang.L(" 部磁碟", " drives"), true); float ch = Math.Max(66, Math.Min(96, (H - P - 44) / Math.Max(1, ds.Count) - 6)), o = (ch - 66) / 3;
            foreach (var k in Order(ds)) {
                if (y + ch > H - P) break; CardBox(ch, null); float x = P + 14, r1 = y + 6 + o / 2, r2 = y + 26.5f + o, r3 = r2 + 7, r4 = r3 + 13 + o; string nm = Name(k); T(nm, 14, true, Draw.Ink, x, r1 - 2); float w = Wd(nm, 14, true); T(Cut(k.Model, 11, 175 - w), 11, false, Draw.Dim, x + w + 8, r1 + 1);
                TR(k.Bus + (k.Temp > int.MinValue ? "   " + k.Temp + "°C" : ""), 11, false, k.Temp >= 65 ? Draw.Red : Draw.Dim, P + CW - 14, r1 + 1);
                double u = k.Total > 0 ? 100 * k.Used / k.Total : 0; Meter(x, r2, 196, 5, u, Draw.Teal); T(k.Total > 0 ? Lang.L("可用 ", "Free ") + GB(k.Total - k.Used) + " / " + GB(k.Total) : GB(k.Size), 11, false, Hot(u, Draw.Dim), x, r3);
                T(Lang.L("讀取 ", "Read ") + Stats.Rate(k.RBps) + Lang.L("  寫入 ", "  Write ") + Stats.Rate(k.WBps), 11, false, k.RBps + k.WBps < 1024 ? Color.FromArgb(170, 170, 178) : Draw.Ink, x, r4);
                float gx = P + 224, gw = CW - 238, m = Peak(1048576, k.R, k.W), gt = r2 - 2, gb = r4 - 2 - gt; Base(gx, gt, gw, gb); Line(gx, gt, gw, gb, k.R, m, Draw.Teal, true); Line(gx, gt, gw, gb, k.W, m, Draw.Orange, false); TR(Lang.L("使用率 ", "Active ") + k.Busy.ToString("0") + "%", 11, false, Hot(k.Busy, Draw.Dim), P + CW - 14, r4); y += ch + 6;
            }
        }
    }
}

// 右鍵選單：圖示、滑動開關與分段按鈕；切換設定時保持開啟
class Flyout : Form {
    public class Item { public int Icon, Kind, Sel; public string Text, Sub, Note; public bool On; public string[] Opt; public Action Do; public Action<int> Pick; public float H { get { return Kind == 3 ? 13 : Sub != null ? 50 : 40; } } }   // Kind：0 動作、1 開關、2 分段、3 分隔線
    public static Item Go(int icon, string text, Action f) { return new Item { Icon = icon, Text = text, Do = f }; }
    public static Item Go(int icon, string text, string sub, Action f) { return new Item { Icon = icon, Text = text, Sub = sub, Do = f }; }
    public static Item Switch(int icon, string text, string sub, bool on, Action f) { return new Item { Icon = icon, Text = text, Sub = sub, On = on, Do = f, Kind = 1 }; }
    public static Item Seg(int icon, string text, string[] opt, int sel, Action<int> f) { return new Item { Icon = icon, Text = text, Opt = opt, Sel = sel, Pick = f, Kind = 2 }; }
    public static Item Line() { return new Item { Kind = 3 }; }

    const float W = 316, Pad = 6, SegW = 56; readonly Func<List<Item>> make; List<Item> items; readonly float s; readonly bool glass; int hover = -1, hoverSeg = -1, anim = -1; float animT = 1; bool busy, done;
    public Flyout(Func<List<Item>> make, float s) {
        this.make = make; this.s = s; items = make(); FormBorderStyle = FormBorderStyle.None; ShowInTaskbar = false; TopMost = true; StartPosition = FormStartPosition.Manual; AutoScaleMode = AutoScaleMode.None; KeyPreview = true; Text = "TaskbarStatsMenu";
        SetStyle(ControlStyles.AllPaintingInWmPaint | ControlStyles.UserPaint | ControlStyles.Opaque, true); Size = new Size((int)(W * s), (int)((2 * Pad + items.Sum(a => a.H)) * s)); glass = Panel2.Glass(this);
    }
    protected override CreateParams CreateParams { get { var c = base.CreateParams; c.ExStyle |= 0x80; return c; } }
    // above：開在 y 之上並置中；否則從游標位置展開
    public void Pop(int x, int y, bool above) {
        var a = Screen.FromPoint(new Point(x, y - 1)).Bounds; int g = (int)(8 * s), left = above ? x - Width / 2 : x, top = above || y + Height > a.Bottom - g ? y - Height : y;
        left = Math.Max(a.Left + g, Math.Min(a.Right - Width - g, left)); top = Math.Max(a.Top + g, top); int on = 1, off = 0; busy = true;
        N.DwmSetWindowAttribute(Handle, 13, ref on, 4); Location = new Point(left, top); Show(); N.SetForegroundWindow(Handle); Invalidate(); Update(); N.DwmFlush(); int d = (int)(14 * s); Top = top + d; N.DwmSetWindowAttribute(Handle, 13, ref off, 4);
        Panel2.Run(170, t => { Top = top + (int)Math.Round(d * Math.Pow(1 - t, 3)); }); busy = false;
    }
    void Quit() { if (done) return; done = true; Close(); }
    protected override void OnDeactivate(EventArgs e) { base.OnDeactivate(e); if (!done) BeginInvoke((Action)Quit); }
    void Hit(Point p, out int row, out int seg) {
        row = seg = -1; float x = p.X / s, y = Pad, py = p.Y / s; if (x < Pad || x > W - Pad) return;
        for (int i = 0; i < items.Count; i++) { if (py >= y && py < y + items[i].H) { if (items[i].Kind == 3) return; row = i; if (items[i].Kind == 2) { float x0 = W - 14 - SegW * items[i].Opt.Length; if (x >= x0 && x < W - 14) seg = (int)((x - x0) / SegW); } return; } y += items[i].H; }
    }
    void Do(int i, int seg) {
        if (i < 0 || busy) return; var a = items[i];
        if (a.Kind == 0) { Quit(); a.Do(); return; }
        if (a.Kind == 2) { if (seg < 0 || seg == a.Sel) return; a.Pick(seg); items = make(); Invalidate(); return; }
        a.Do(); items = make(); anim = i; busy = true; Panel2.Run(130, t => { animT = 1 - (1 - t) * (1 - t); Invalidate(); Update(); }); busy = false; anim = -1; Invalidate();
    }
    protected override void OnMouseMove(MouseEventArgs e) { int r, g; Hit(e.Location, out r, out g); if (r == hover && g == hoverSeg) return; hover = r; hoverSeg = g; Cursor = r >= 0 && (items[r].Kind != 2 || g >= 0) ? Cursors.Hand : Cursors.Default; Invalidate(); }
    protected override void OnMouseLeave(EventArgs e) { hover = hoverSeg = -1; Invalidate(); }
    protected override void OnMouseUp(MouseEventArgs e) { if (e.Button != MouseButtons.Left) return; int r, g; Hit(e.Location, out r, out g); Do(r, g); }
    protected override bool ProcessCmdKey(ref Message m, Keys k) {
        if (k == Keys.Escape) { Quit(); return true; }
        if (k == Keys.Down || k == Keys.Up) { int d = k == Keys.Down ? 1 : -1, n = items.Count; if (hover < 0 && d < 0) hover = 0; do hover = (hover + d + n) % n; while (items[hover].Kind == 3); hoverSeg = -1; Invalidate(); return true; }
        if (hover >= 0 && items[hover].Kind == 2 && (k == Keys.Left || k == Keys.Right)) { int q = items[hover].Sel + (k == Keys.Right ? 1 : -1); if (q >= 0 && q < items[hover].Opt.Length) Do(hover, q); return true; }
        if (hover >= 0 && (k == Keys.Enter || k == Keys.Space)) { Do(hover, -1); return true; } return base.ProcessCmdKey(ref m, k);
    }
    void Box(Graphics g, float x, float y, float w, float h, float r, Color c) { using (var p = Draw.Round(new RectangleF(x * s, y * s, w * s, h * s), Math.Min(2 * r, Math.Min(w, h)) * s)) using (var b = new SolidBrush(c)) g.FillPath(b, p); }
    static Color Mix(Color a, Color b, float t) { return Color.FromArgb((int)(a.A + (b.A - a.A) * t), (int)(a.R + (b.R - a.R) * t), (int)(a.G + (b.G - a.G) * t), (int)(a.B + (b.B - a.B) * t)); }
    void Paint3(Graphics g) {
        g.Clear(glass ? Color.FromArgb(0, 0, 0, 0) : Color.FromArgb(32, 32, 36)); if (glass) Panel2.Sheen(g, Width, Height); g.SmoothingMode = SmoothingMode.AntiAlias; g.TextRenderingHint = TextRenderingHint.AntiAliasGridFit; float y = Pad; var fmt = StringFormat.GenericTypographic;
        using (var f = Draw.F(13 * s, false)) using (var f2 = Draw.F(10.5f * s, false)) using (var f3 = Draw.F(11.5f * s, false)) using (var ic = new Font(Draw.IconFont, 15 * s, FontStyle.Regular, GraphicsUnit.Pixel))
        for (int i = 0; i < items.Count; i++) {
            var a = items[i]; float h = a.H, mid = y + h / 2; if (a.Kind == 3) { using (var p = new Pen(Color.FromArgb(34, 255, 255, 255), 1)) g.DrawLine(p, 14 * s, mid * s, (W - 14) * s, mid * s); y += h; continue; }
            if (i == hover) Box(g, Pad, y + 1, W - 2 * Pad, h - 2, Draw.Small, Color.FromArgb(28, 255, 255, 255));
            var ch = ((char)a.Icon).ToString(); var z = g.MeasureString(ch, ic, 9999, fmt); Draw.Text(g, ch, ic, Draw.Ink, 26 * s - z.Width / 2, mid * s - z.Height / 2);
            float th = g.MeasureString(a.Text, f, 9999, fmt).Height; if (a.Sub == null) Draw.Text(g, a.Text, f, Draw.Ink, 46 * s, mid * s - th / 2); else { Draw.Text(g, a.Text, f, Draw.Ink, 46 * s, (y + 7) * s); Draw.Text(g, a.Sub, f2, Draw.Dim, 46 * s, (y + 27) * s); }
            if (a.Note != null) { var q = g.MeasureString(a.Note, f2, 9999, fmt); Draw.Text(g, a.Note, f2, Draw.Dim, (W - 14) * s - q.Width, mid * s - q.Height / 2); }
            if (a.Kind == 1) {   // 滑動開關
                float t = a.On ? 1 : 0; if (i == anim) t = a.On ? animT : 1 - animT; float x = W - 14 - 38, r = 6 + t; Box(g, x, mid - 10, 38, 20, 10, Mix(Color.FromArgb(46, 255, 255, 255), Draw.Accent, t));
                float cx = x + 10 + 18 * t; using (var b = new SolidBrush(Mix(Color.FromArgb(215, 215, 220), Color.White, t))) g.FillEllipse(b, (cx - r) * s, (mid - r) * s, 2 * r * s, 2 * r * s);
            }
            if (a.Kind == 2) {   // 分段按鈕
                float x = W - 14 - SegW * a.Opt.Length; Box(g, x - 2, mid - 14, SegW * a.Opt.Length + 4, 28, Draw.Small + 2, Color.FromArgb(26, 255, 255, 255));
                for (int k = 0; k < a.Opt.Length; k++) { if (k == a.Sel) Box(g, x, mid - 12, SegW, 24, Draw.Small, Draw.Accent); else if (i == hover && k == hoverSeg) Box(g, x, mid - 12, SegW, 24, Draw.Small, Color.FromArgb(30, 255, 255, 255));
                    var q = g.MeasureString(a.Opt[k], f3, 9999, fmt); Draw.Text(g, a.Opt[k], f3, k == a.Sel ? Color.White : Draw.Dim, (x + SegW / 2) * s - q.Width / 2, mid * s - q.Height / 2); x += SegW; }
            }
            y += h;
        }
    }
    protected override void OnPaint(PaintEventArgs e) { using (var l = new Panel2.Layer(Width, Height, Paint3)) { var w = e.Graphics.GetHdc(); N.BitBlt(w, 0, 0, Width, Height, l.Dc, 0, 0, 0xCC0020); e.Graphics.ReleaseHdc(w); } }
}

static class Program {
    public const string Ver = "2026.12.31.4";   // 日期 + 當天第幾版
    static float RenderScale = 2;
    // 設定檔：exe 旁已有 settings.ini 就用該資料夾（可攜），否則存到使用者的 AppData
    public static string DataFile(string name) {
        var here = AppDomain.CurrentDomain.BaseDirectory; if (File.Exists(Path.Combine(here, "settings.ini"))) return Path.Combine(here, name);
        var d = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "TaskbarStats"); try { Directory.CreateDirectory(d); } catch { } return Path.Combine(d, name);
    }
    static void Stress() {   // 測試用：各種數值與縮放都畫一遍
        int n = 0; var st = new Stats(); st.Sample(); foreach (var s in new[] { 1f, 1.25f, 1.5f, 2f, 3f }) for (double v = 0; v < 3e8; v = v * 1.013 + 0.5) { st.Up.Add((float)v); st.Down.Add((float)(3e8 - v)); st.Cpu.Add((float)(v / 3e6)); st.Gpu.Add((float)(v % 1)); Bar.Paint2(st, s, false, 0).Dispose(); n++; } Console.WriteLine(n);
    }
    [STAThread] static void Main(string[] a) {
        N.SetProcessDpiAwarenessContext(new IntPtr(-4));
        if (a.Length == 1 && a[0] == "--stress") { Stress(); return; }
        if (a.Length >= 2 && a[0] == "--render") { if (a.Length > 2) RenderScale = float.Parse(a[2]); Lang.Set(a.Length > 3 ? a[3] : "auto");   // 測試用：把每一頁存成圖片
            var st = new Stats(); for (int i = 0; i < 14; i++) { st.Sample(); Thread.Sleep(400); }
            using (var b = new Bitmap((int)(Bar.W * 2), Bar.H * 2)) using (var g = Graphics.FromImage(b)) using (var p = Bar.Paint2(st, 2, false, 0)) { g.Clear(Color.FromArgb(28, 28, 30)); g.DrawImageUnscaled(p, 0, 0); b.Save(Path.Combine(a[1], "bar.png")); }
            using (var c = new Panel2.Collector()) foreach (var pg in new[] { "", "cpu", "gpu", "ram", "net", "disk", "ups", "usb" }) { c.Next(pg, st); Thread.Sleep(1000); Panel2.Shot(Path.Combine(a[1], "p_" + (pg == "" ? "home" : pg) + ".png"), pg, st, c.Next(pg, st), RenderScale); }
            return;
        }
        bool created; Lang.Set("auto"); using (var m = new Mutex(true, "TaskbarStats_single", out created)) { if (!created) return;
            Application.SetUnhandledExceptionMode(UnhandledExceptionMode.CatchException); int errors = 0;   // 個別錯誤只記錄，不跳視窗，下次更新會重畫
            Application.ThreadException += delegate(object o, ThreadExceptionEventArgs e) { if (errors++ < 20) try { File.AppendAllText(DataFile("error.log"), DateTime.Now + "\r\n" + e.Exception + "\r\n\r\n"); } catch { } };
            Application.EnableVisualStyles(); Application.Run(new Bar()); }
    }
}
