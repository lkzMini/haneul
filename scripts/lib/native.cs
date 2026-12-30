// Helper for snapshot.ps1 and restore.ps1, compiled by Windows PowerShell 5.1 (C# 5 only).
// Registry values are read and written raw (type number + bytes), so nothing is normalised on the way.
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text;

namespace Haneul {
    public class RawValue {
        public int Type;
        public byte[] Data;
    }

    public static class Reg {
        static readonly IntPtr HKCU = new IntPtr(unchecked((int)0x80000001));
        const int KEY_READ = 0x20019;

        [DllImport("advapi32.dll", CharSet = CharSet.Unicode)]
        static extern int RegOpenKeyExW(IntPtr root, string path, int options, int access, out IntPtr key);
        [DllImport("advapi32.dll")]
        static extern int RegCloseKey(IntPtr key);
        [DllImport("advapi32.dll", CharSet = CharSet.Unicode)]
        static extern int RegQueryValueExW(IntPtr key, string name, IntPtr reserved, out int type, byte[] data, ref int size);
        [DllImport("advapi32.dll", CharSet = CharSet.Unicode)]
        static extern int RegSetKeyValueW(IntPtr root, string path, string name, int type, byte[] data, int size);
        [DllImport("advapi32.dll", CharSet = CharSet.Unicode)]
        static extern int RegDeleteKeyValueW(IntPtr root, string path, string name);

        /// null when the key or the value is absent; any other problem throws, so "unreadable" never looks like "absent".
        public static RawValue Read(string path, string name) {
            IntPtr key;
            int e = RegOpenKeyExW(HKCU, path, 0, KEY_READ, out key);
            if (e == 2 || e == 3) return null;
            if (e != 0) throw new Win32Exception(e);
            try {
                for (int attempt = 0; attempt < 5; attempt++) {
                    int type, size = 0;
                    e = RegQueryValueExW(key, name, IntPtr.Zero, out type, null, ref size);
                    if (e == 2) return null;
                    if (e != 0) throw new Win32Exception(e);
                    byte[] data = new byte[size];
                    if (size == 0) return new RawValue { Type = type, Data = data };
                    e = RegQueryValueExW(key, name, IntPtr.Zero, out type, data, ref size);
                    if (e == 234) continue; // It grew in between.
                    if (e == 2) return null;
                    if (e != 0) throw new Win32Exception(e);
                    if (size != data.Length) Array.Resize(ref data, size);
                    return new RawValue { Type = type, Data = data };
                }
                throw new InvalidOperationException("The value keeps changing");
            } finally {
                RegCloseKey(key);
            }
        }
        public static void Write(string path, string name, int type, byte[] data) {
            int e = RegSetKeyValueW(HKCU, path, name, type, data, data.Length);
            if (e != 0) throw new Win32Exception(e);
        }
        public static void DeleteValue(string path, string name) {
            int e = RegDeleteKeyValueW(HKCU, path, name);
            if (e != 0 && e != 2 && e != 3) throw new Win32Exception(e);
        }
    }

    /// Finds and replaces one top-level member of a JSON object and leaves every other character of the file alone.
    public static class Json {
        class Member { public string Name; public int Start, ValueStart, End; }

        static int Space(string s, int i) {
            while (i < s.Length && (s[i] == ' ' || s[i] == '\t' || s[i] == '\r' || s[i] == '\n')) i++;
            return i;
        }
        static Exception Bad(int i) { return new FormatException("Not plain JSON near character " + i); }
        static int Text(string s, int i) {
            if (i >= s.Length || s[i] != '"') throw Bad(i);
            for (i++; i < s.Length; i++) {
                if (s[i] == '\\') i++;
                else if (s[i] == '"') return i + 1;
            }
            throw Bad(i);
        }
        static int Value(string s, int i) {
            if (i >= s.Length) throw Bad(i);
            if (s[i] == '"') return Text(s, i);
            if (s[i] == '{') { int end; Members(s, i, out end); return end; }
            if (s[i] == '[') {
                i = Space(s, i + 1);
                if (i < s.Length && s[i] == ']') return i + 1;
                while (true) {
                    i = Space(s, Value(s, i));
                    if (i < s.Length && s[i] == ']') return i + 1;
                    if (i >= s.Length || s[i] != ',') throw Bad(i);
                    i = Space(s, i + 1);
                }
            }
            int from = i;
            while (i < s.Length && (char.IsLetterOrDigit(s[i]) || s[i] == '-' || s[i] == '+' || s[i] == '.')) i++;
            if (i == from) throw Bad(i);
            return i;
        }
        static List<Member> Members(string s, int i, out int end) {
            var all = new List<Member>();
            if (i >= s.Length || s[i] != '{') throw Bad(i);
            i = Space(s, i + 1);
            if (i < s.Length && s[i] == '}') { end = i + 1; return all; }
            while (true) {
                var m = new Member { Start = i };
                i = Text(s, i);
                m.Name = s.Substring(m.Start + 1, i - m.Start - 2);
                i = Space(s, i);
                if (i >= s.Length || s[i] != ':') throw Bad(i);
                m.ValueStart = Space(s, i + 1);
                m.End = i = Value(s, m.ValueStart);
                all.Add(m);
                i = Space(s, i);
                if (i < s.Length && s[i] == '}') { end = i + 1; return all; }
                if (i >= s.Length || s[i] != ',') throw Bad(i);
                i = Space(s, i + 1);
            }
        }
        static List<Member> Top(string s, out int end) {
            var all = Members(s, Space(s, 0), out end);
            if (Space(s, end) != s.Length) throw Bad(end);
            return all;
        }
        public static int Count(string s) { int end; return Top(s, out end).Count; }
        /// The text of the value, or null when there is no such member.
        public static string Get(string s, string name) {
            int end;
            var m = Top(s, out end).Find(x => x.Name == name);
            return m == null ? null : s.Substring(m.ValueStart, m.End - m.ValueStart);
        }
        /// The value without the white space that means nothing, for comparing.
        public static string Tight(string s) {
            var b = new StringBuilder();
            for (int i = 0; i < s.Length; i++) {
                if (s[i] == '"') { int e = Text(s, i); b.Append(s, i, e - i); i = e - 1; }
                else if (Space(s, i) == i) b.Append(s[i]);
            }
            return b.ToString();
        }
        /// `raw` null removes the member.
        public static string Set(string s, string name, string raw) {
            int end;
            var all = Top(s, out end);
            int n = all.FindIndex(x => x.Name == name);
            if (n >= 0 && raw != null) return s.Substring(0, all[n].ValueStart) + raw + s.Substring(all[n].End);
            if (n >= 0) {
                int from = n > 0 ? all[n - 1].End : all[n].Start;
                int to = n > 0 || all.Count == 1 ? all[n].End : all[n + 1].Start;
                return s.Substring(0, from) + s.Substring(to);
            }
            if (raw == null) return s;
            string own = "\n  \"" + name + "\": " + raw;
            if (all.Count > 0) { int at = all[all.Count - 1].End; return s.Substring(0, at) + "," + own + s.Substring(at); }
            int open = Space(s, 0);
            return s.Substring(0, open) + "{" + own + "\n}" + s.Substring(end);
        }
    }

    /// The taskbar windows of Explorer, and the power plan.
    public static class Live {
        [StructLayout(LayoutKind.Sequential)]
        struct RECT { public int L, T, R, B; }
        [StructLayout(LayoutKind.Sequential)]
        struct APPBARDATA { public int cbSize; public IntPtr hWnd; public uint uCallbackMessage; public uint uEdge; public RECT rc; public IntPtr lParam; }

        [DllImport("shell32.dll")]
        static extern UIntPtr SHAppBarMessage(uint message, ref APPBARDATA data);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        static extern IntPtr FindWindowExW(IntPtr parent, IntPtr after, string cls, string title);
        [DllImport("user32.dll")]
        static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
        [DllImport("user32.dll")]
        static extern bool IsWindowVisible(IntPtr h);
        [DllImport("user32.dll")]
        static extern bool IsWindow(IntPtr h);
        [DllImport("user32.dll")]
        static extern bool ShowWindowAsync(IntPtr h, int how);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        static extern IntPtr GetPropW(IntPtr h, string name);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        static extern bool SetPropW(IntPtr h, string name, IntPtr value);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        static extern IntPtr RemovePropW(IntPtr h, string name);
        [DllImport("user32.dll", EntryPoint = "GetWindowLongW")]
        static extern int GetWindowLong(IntPtr h, int index);
        [DllImport("user32.dll", EntryPoint = "SetWindowLongW")]
        static extern int SetWindowLong(IntPtr h, int index, int value);
        [DllImport("user32.dll")]
        static extern bool SetLayeredWindowAttributes(IntPtr h, uint key, byte alpha, uint flags);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        static extern IntPtr SendMessageTimeoutW(IntPtr h, uint m, IntPtr w, string l, uint flags, uint ms, out IntPtr result);
        [DllImport("powrprof.dll")]
        static extern uint PowerGetActiveScheme(IntPtr root, out IntPtr scheme);
        [DllImport("powrprof.dll")]
        static extern uint PowerSetActiveScheme(IntPtr root, ref Guid scheme);
        [DllImport("powrprof.dll")]
        static extern uint PowerGetUserConfiguredACPowerMode(out Guid mode);
        [DllImport("powrprof.dll")]
        static extern uint PowerGetUserConfiguredDCPowerMode(out Guid mode);
        [DllImport("powrprof.dll")]
        static extern uint PowerSetUserConfiguredACPowerMode(ref Guid mode);
        [DllImport("powrprof.dll")]
        static extern uint PowerSetUserConfiguredDCPowerMode(ref Guid mode);
        [DllImport("kernel32.dll")]
        static extern IntPtr LocalFree(IntPtr p);

        // The marks both programs leave on a taskbar while it is hidden begin with their name.
        static readonly string[] Apps = { "Smooth", "Haneul" };
        const int GWL_EXSTYLE = -20, WS_EX_LAYERED = 0x80000;

        static List<IntPtr> Bars() {
            var all = new List<IntPtr>();
            foreach (string cls in new[] { "Shell_TrayWnd", "Shell_SecondaryTrayWnd" }) {
                IntPtr h = IntPtr.Zero;
                while ((h = FindWindowExW(IntPtr.Zero, h, cls, null)) != IntPtr.Zero) {
                    int pid;
                    GetWindowThreadProcessId(h, out pid);
                    try {
                        using (var p = System.Diagnostics.Process.GetProcessById(pid))
                            if (p.ProcessName.Equals("explorer", StringComparison.OrdinalIgnoreCase)) all.Add(h);
                    } catch (ArgumentException) { }
                }
            }
            return all;
        }
        static APPBARDATA Data(IntPtr h) {
            var d = new APPBARDATA();
            d.cbSize = Marshal.SizeOf(typeof(APPBARDATA));
            d.hWnd = h;
            return d;
        }
        /// null without a taskbar. Bit 1 = hides itself, bit 2 = always on top.
        public static string TaskbarState() {
            if (Bars().Count == 0) return null;
            var d = Data(IntPtr.Zero);
            return SHAppBarMessage(4, ref d).ToString();
        }
        public static void SetTaskbarState(int state) {
            var bars = Bars();
            if (bars.Count == 0) throw new InvalidOperationException("Explorer has no taskbar now");
            var d = Data(bars[0]);
            d.lParam = new IntPtr(state);
            SHAppBarMessage(10, ref d);
        }
        /// "normal", or "hidden" when one is invisible or still carries a mark of Smooth or Haneul.
        public static string TaskbarWindows() {
            var bars = Bars();
            if (bars.Count == 0) return null;
            foreach (var h in bars) {
                if (!IsWindowVisible(h)) return "hidden";
                foreach (string app in Apps)
                    if (GetPropW(h, app + ".Clear") != IntPtr.Zero || GetPropW(h, app + ".Tasks") != IntPtr.Zero) return "hidden";
            }
            return "normal";
        }
        /// What `solid`, `restore` and `return_tasks` do in Smooth.
        public static void ShowTaskbars() {
            foreach (var h in Bars()) {
                foreach (string app in Apps) {
                    IntPtr real = GetPropW(h, app + ".Tasks");
                    if (real != IntPtr.Zero) {
                        if (IsWindow(real)) SetPropW(h, "TaskbandHWND", real);
                        RemovePropW(h, app + ".Tasks");
                    }
                    IntPtr was = GetPropW(h, app + ".Clear");
                    if (was != IntPtr.Zero) {
                        SetLayeredWindowAttributes(h, 0, 255, 2);
                        if (was.ToInt64() == 1) SetWindowLong(h, GWL_EXSTYLE, GetWindowLong(h, GWL_EXSTYLE) & ~WS_EX_LAYERED);
                        RemovePropW(h, app + ".Clear");
                    }
                }
                ShowWindowAsync(h, 8);
            }
        }
        /// Tells programs that colours may have changed, as Windows does itself.
        public static void TellColours() {
            IntPtr r;
            SendMessageTimeoutW(new IntPtr(0xffff), 0x1A, IntPtr.Zero, "ImmersiveColorSet", 2, 1000, out r);
        }
        static void Check(uint e) { if (e != 0) throw new Win32Exception((int)e); }
        public static string PowerPlan() {
            IntPtr p;
            Check(PowerGetActiveScheme(IntPtr.Zero, out p));
            try { return ((Guid)Marshal.PtrToStructure(p, typeof(Guid))).ToString(); } finally { LocalFree(p); }
        }
        public static void SetPowerPlan(string id) { var g = new Guid(id); Check(PowerSetActiveScheme(IntPtr.Zero, ref g)); }
        /// null where Windows does not have it.
        public static string PowerMode(bool mains) {
            Guid g;
            try { return (mains ? PowerGetUserConfiguredACPowerMode(out g) : PowerGetUserConfiguredDCPowerMode(out g)) == 0 ? g.ToString() : null; }
            catch (EntryPointNotFoundException) { return null; }
        }
        public static void SetPowerMode(bool mains, string id) {
            var g = new Guid(id);
            Check(mains ? PowerSetUserConfiguredACPowerMode(ref g) : PowerSetUserConfiguredDCPowerMode(ref g));
        }
    }
}
