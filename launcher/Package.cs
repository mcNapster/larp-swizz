// The package's own files in the folder above larp's bin folder, which its .cmd scripts (bin\launch.ps1)
// read too: options.ini (the start's options) and bindings.ini (mouse and keys as a pad). The launcher
// reads and writes them in place, comments kept, so the scripts and the launcher start the game alike.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text;
using System.Windows.Forms;

namespace Larp
{
    // `key = value` lines with comments, edited in place: a value replaced keeps the line's own spacing and
    // any comment after it; a key that is not there is added at the end.
    static class IniLines
    {
        public static List<string> Read(string path)
        {
            return new List<string>(File.ReadAllLines(path, Encoding.UTF8));
        }

        // The file's own line ends kept (the package's are LF); a new file gets CRLF. Not written when unchanged.
        public static void Write(string path, List<string> lines)
        {
            string old = File.Exists(path) ? File.ReadAllText(path, Encoding.UTF8) : null;
            string end = old != null && old.Contains("\n") && !old.Contains("\r\n") ? "\n" : "\r\n";
            string text = string.Join(end, lines.ToArray()) + end;
            if (old == text) return;
            File.WriteAllText(path, text, new UTF8Encoding(false));
        }

        // The line's key and value, comments cut off (false: a comment or blank line, or no `=`).
        public static bool Split(string line, string comments, out string key, out string value)
        {
            key = value = null;
            int cut = line.IndexOfAny(comments.ToCharArray());
            string t = (cut >= 0 ? line.Substring(0, cut) : line).Trim();
            int eq = t.IndexOf('=');
            if (eq <= 0) return false;
            key = t.Substring(0, eq).Trim();
            value = t.Substring(eq + 1).Trim();
            return true;
        }

        // The indices of the lines of `key` (in any case).
        public static List<int> Find(List<string> lines, string key, string comments)
        {
            List<int> at = new List<int>();
            for (int i = 0; i < lines.Count; i++)
            {
                string k, v;
                if (Split(lines[i], comments, out k, out v) && string.Equals(k, key, StringComparison.OrdinalIgnoreCase)) at.Add(i);
            }
            return at;
        }

        // Sets `key` to `value` on its first line and drops any further lines of it; null or "" drops them all.
        public static void Put(List<string> lines, string key, string value, string comments)
        {
            List<int> at = Find(lines, key, comments);
            for (int n = at.Count - 1; n >= (string.IsNullOrEmpty(value) ? 0 : 1); n--) lines.RemoveAt(at[n]);
            if (string.IsNullOrEmpty(value)) return;
            if (at.Count == 0) { lines.Add(key + " = " + value); return; }
            string line = lines[at[0]];
            int eq = line.IndexOf('=');
            int start = eq + 1;
            while (start < line.Length && line[start] == ' ') start++;
            int cut = line.IndexOfAny(comments.ToCharArray(), start);
            string tail = "";
            if (cut >= 0)
            {
                int end = cut;
                while (end > start && line[end - 1] == ' ') end--;
                tail = line.Substring(end);
            }
            lines[at[0]] = line.Substring(0, start) + value + tail;
        }
    }

    // options.ini, as bin\launch.ps1 reads it: these keys only (it stops at any other), `;` or `#` a comment.
    static class PackageOptions
    {
        const string Comments = ";#";
        // The launcher's key, options.ini's key. (frame_generation_backend and dsp_passthrough, which other builds'
        // launch.ps1 know, are not here: this larp reads neither; their lines in options.ini are left as they are.)
        static readonly string[,] Keys = {
            { "fps", "frame_rate" }, { "precompile", "precompile" }, { "pipeline_preload", "pipeline_preload" },
            { "stream_budget", "stream_budget" }, { "card_budget", "card_budget" },
            { "dlss_mfg_unlock", "dlss_mfg_unlock" },
            { "perf_log", "perf_log" }, { "owned", "owned" }, { "driving_camera", "driving_camera" },
        };

        public static string Path_(string root) { return Path.Combine(root, "options.ini"); }

        // The keys the package's bin\launch.ps1 takes (its `$opt = @{ key = ...; }` table; it stops at any other
        // key in options.ini), lower case; null when there is no such script or its table is not found.
        public static List<string> Accepted(string root)
        {
            try
            {
                string script = Path.Combine(Path.Combine(root, "bin"), "launch.ps1");
                if (!File.Exists(script)) return null;
                System.Text.RegularExpressions.Match table = System.Text.RegularExpressions.Regex.Match(File.ReadAllText(script), @"\$opt\s*=\s*@\{([^}]*)\}");
                if (!table.Success) return null;
                List<string> keys = new List<string>();
                foreach (System.Text.RegularExpressions.Match k in System.Text.RegularExpressions.Regex.Matches(table.Groups[1].Value, @"(?:^|;)\s*(\w+)\s*="))
                    keys.Add(k.Groups[1].Value.ToLowerInvariant());
                return keys;
            }
            catch (IOException) { return null; }
            catch (UnauthorizedAccessException) { return null; }
        }

        // options.ini's values into the store: the file wins over launcher.ini (it may have been edited by hand).
        // pipeline_preload = drawn in the file is the launcher's "auto" (drawn, with a full preload after a driver
        // update) unless "drawn" itself was picked here.
        public static void Load(Store s, string root)
        {
            string path = Path_(root);
            if (!File.Exists(path)) return;
            List<string> lines;
            try { lines = IniLines.Read(path); }
            catch (IOException) { return; }
            catch (UnauthorizedAccessException) { return; }
            foreach (string line in lines)
            {
                string k, v;
                if (!IniLines.Split(line, Comments, out k, out v)) continue;
                for (int n = 0; n < Keys.GetLength(0); n++)
                {
                    if (!string.Equals(Keys[n, 1], k, StringComparison.OrdinalIgnoreCase)) continue;
                    string key = Keys[n, 0];
                    if (key != "owned") v = v.ToLowerInvariant();
                    if (key == "pipeline_preload" && v == "drawn" && s.Get(key, "auto") != "drawn") v = "auto";
                    s.Set(key, v);
                }
            }
        }

        // The store's values into options.ini, when the package has one (launch.ps1's defaults stand for the rest).
        // A key already in the file is set in place; one that is not is added only when the package's launch.ps1
        // takes it, since that script stops at a key it does not know (the launcher itself starts the game from
        // launcher.ini, so nothing is lost by leaving it out).
        public static void Write(Store s, string root)
        {
            string path = Path_(root);
            if (!File.Exists(path)) return;
            try
            {
                List<string> lines = IniLines.Read(path);
                List<string> accepted = Accepted(root);
                for (int n = 0; n < Keys.GetLength(0); n++)
                {
                    string key = Keys[n, 0];
                    if (!s.Has(key)) continue;
                    bool present = IniLines.Find(lines, Keys[n, 1], Comments).Count > 0;
                    if (!present && (accepted == null || !accepted.Contains(Keys[n, 1]))) continue;
                    string v = s.Get(key, "");
                    if (key == "pipeline_preload" && v == "auto") v = "drawn";
                    // owned may be empty (no add-ons): kept as an empty line of its own.
                    if (v.Length == 0 && key != "owned") continue;
                    if (v.Length == 0)
                    {
                        List<int> at = IniLines.Find(lines, Keys[n, 1], Comments);
                        if (at.Count > 0) lines[at[0]] = Keys[n, 1] + " =";
                        continue;
                    }
                    IniLines.Put(lines, Keys[n, 1], v, Comments);
                }
                IniLines.Write(path, lines);
            }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
        }
    }

    // Key names as larp's bindings.ini reader takes them (crates\larp-hle\src\modules\gameinput\mnk.rs, key()).
    static class KeyNames
    {
        static readonly string[] Named = { "MOUSE1", "MOUSE2", "MOUSE3", "MOUSE4", "MOUSE5", "WHEELUP", "WHEELDOWN", "BACKSPACE", "TAB",
            "ENTER", "SHIFT", "CTRL", "ALT", "ESC", "SPACE", "LEFT", "UP", "RIGHT", "DOWN", "CAPSLOCK", "CAPS", "LSHIFT", "LCTRL", "NUMADD", "NUMSUBTRACT",
            "NUM0", "NUM1", "NUM2", "NUM3", "NUM4", "NUM5", "NUM6", "NUM7", "NUM8", "NUM9" };

        public static bool Valid(string name)
        {
            string n = (name ?? "").Trim().ToUpperInvariant();
            if (n.Length == 1) return (n[0] >= 'A' && n[0] <= 'Z') || (n[0] >= '0' && n[0] <= '9');
            if (n.StartsWith("0X"))
            {
                int v;
                return int.TryParse(n.Substring(2), NumberStyles.AllowHexSpecifier, CultureInfo.InvariantCulture, out v) && v > 0 && v < 255;
            }
            if (Array.IndexOf(Named, n) >= 0) return true;
            int f;
            return n.Length >= 2 && n[0] == 'F' && int.TryParse(n.Substring(1), NumberStyles.None, CultureInfo.InvariantCulture, out f) && f >= 1 && f <= 24;
        }

        // A Windows virtual key as its bindings.ini name (null: none for it).
        public static string FromVk(int vk)
        {
            if ((vk >= 'A' && vk <= 'Z') || (vk >= '0' && vk <= '9')) return ((char)vk).ToString();
            if (vk >= 0x60 && vk <= 0x69) return "Num" + (vk - 0x60);
            if (vk >= 0x70 && vk <= 0x87) return "F" + (vk - 0x6F);
            switch (vk)
            {
                case 8: return "Backspace";
                case 9: return "Tab";
                case 13: return "Enter";
                case 16: return "Shift";
                case 17: return "Ctrl";
                case 18: return "Alt";
                case 27: return "Esc";
                case 32: return "Space";
                case 37: return "Left";
                case 38: return "Up";
                case 39: return "Right";
                case 40: return "Down";
                case 0x14: return "CapsLock";
                case 0xA0: return "LShift";
                case 0xA2: return "LCtrl";
                case 0x6B: return "NumAdd";
                case 0x6D: return "NumSubtract";
            }
            return vk > 0 && vk < 255 ? "0x" + vk.ToString("X2") : null;
        }

        public static string FromMouse(MouseButtons b)
        {
            switch (b)
            {
                case MouseButtons.Left: return "Mouse1";
                case MouseButtons.Right: return "Mouse2";
                case MouseButtons.Middle: return "Mouse3";
                case MouseButtons.XButton1: return "Mouse4";
                case MouseButtons.XButton2: return "Mouse5";
            }
            return null;
        }

        // "R, Backspace" as its keys.
        public static List<string> Split(string value)
        {
            List<string> keys = new List<string>();
            foreach (string part in (value ?? "").Split(','))
                if (part.Trim().Length > 0) keys.Add(part.Trim());
            return keys;
        }
    }

    // bindings.ini: `#` comments; read by larp once at the start, and all of it is refused (mouse and keys off)
    // when one line does not read, so what is written here is checked as larp checks it.
    class BindingsFile
    {
        const string Comments = "#";
        public static readonly string[] Buttons = { "A", "B", "X", "Y", "LB", "RB", "LS", "RS", "Focus", "Menu", "View", "DpadUp", "DpadDown", "DpadLeft", "DpadRight" };
        public static readonly string[] Axes = { "LT", "RT", "MoveLeft", "MoveRight", "MoveDown", "MoveUp", "LookLeft", "LookRight", "LookDown", "LookUp" };

        public readonly string Path_;
        readonly List<string> lines;

        public BindingsFile(string path, List<string> lines) { Path_ = path; this.lines = lines; }

        // The file, or the default one when it is not there yet (written at the first Save).
        public static BindingsFile Open(string path)
        {
            try { if (File.Exists(path)) return new BindingsFile(path, IniLines.Read(path)); }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
            return Defaults(path);
        }

        public static BindingsFile Defaults(string path)
        {
            return new BindingsFile(path, new List<string>(Default.Replace("\r", "").TrimEnd('\n').Split('\n')));
        }

        // All the lines' values for `key`, joined with ", " (a key may have several lines); null: none.
        public string Get(string key)
        {
            List<string> found = new List<string>();
            foreach (int i in IniLines.Find(lines, key, Comments))
            {
                string k, v;
                IniLines.Split(lines[i], Comments, out k, out v);
                found.Add(v);
            }
            return found.Count == 0 ? null : string.Join(", ", found.ToArray());
        }

        // null or "": the key's lines go (larp refuses an empty one).
        public void Set(string key, string value) { IniLines.Put(lines, key, value, Comments); }

        public string Text() { return string.Join("\r\n", lines.ToArray()) + "\r\n"; }

        public void Save()
        {
            string dir = Path.GetDirectoryName(Path_);
            if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);
            IniLines.Write(Path_, lines);
        }

        static bool Flag(string v) { return Array.IndexOf(new string[] { "1", "on", "true", "yes", "0", "off", "false", "no" }, v.ToLowerInvariant()) >= 0; }

        static bool Number(string v, double low, double high, bool lowOpen)
        {
            double d;
            if (!double.TryParse(v, NumberStyles.Float, CultureInfo.InvariantCulture, out d) || double.IsNaN(d) || double.IsInfinity(d)) return false;
            return (lowOpen ? d > low : d >= low) && d <= high;
        }

        // Keys, or nothing bound ("", none).
        static bool KeyListOrNone(string v)
        {
            if (v.Trim().Length == 0 || v.Trim().Equals("none", StringComparison.OrdinalIgnoreCase)) return true;
            foreach (string part in v.Split(',')) if (!KeyNames.Valid(part)) return false;
            return true;
        }

        static bool KeyOrNone(string v) { return v.Length == 0 || v.Equals("none", StringComparison.OrdinalIgnoreCase) || KeyNames.Valid(v); }

        // The first line larp would refuse, as "line N: text" (null: it reads).
        public string Problem()
        {
            for (int i = 0; i < lines.Count; i++)
            {
                string k, v;
                string line = lines[i];
                int cut = line.IndexOf('#');
                if ((cut >= 0 ? line.Substring(0, cut) : line).Trim().Length == 0) continue;
                bool ok = IniLines.Split(line, Comments, out k, out v) && Reads(k, v);
                if (!ok) return "line " + (i + 1) + ": " + line.Trim();
            }
            return null;
        }

        static bool Reads(string k, string v)
        {
            string key = k.ToLowerInvariant();
            switch (key)
            {
                case "sensitivity": return Number(v, 0, double.MaxValue, true);
                case "aimsensitivity": return Number(v, 0, double.MaxValue, true);
                case "nativeaim": case "menumouse": case "inverty": case "driveauto":
                case "flyauto": case "flymouse": case "lmbmelee": return Flag(v);
                case "dragrange": return Number(v, 20, 5000, false);
                case "adssensitivity": return Number(v, 0.1, 2, false);
                case "leftstickdrag": case "rightstickdrag": return KeyListOrNone(v);
                case "mouselock": case "drivetoggle": return KeyOrNone(v);
                case "prompts": return Array.IndexOf(new string[] { "keys", "keyboard", "on", "1", "pad", "controller", "xbox", "off", "0", "auto" }, v.ToLowerInvariant()) >= 0;
                case "sprintmode": return Array.IndexOf(new string[] { "click", "hold", "holdls", "tap", "tapa", "holda" }, v.ToLowerInvariant()) >= 0;
                case "walkscale": return Number(v, 0.05, 1, false);
            }
            foreach (string part in v.Split(',')) if (!KeyNames.Valid(part)) return false;
            bool layer = key.StartsWith("drive.") || key.StartsWith("fly.");
            string control = key.StartsWith("drive.") ? k.Substring(6) : key.StartsWith("fly.") ? k.Substring(4) : k;
            if (!layer && (key == "walk" || key == "sprint")) return true;
            foreach (string b in Buttons) if (b.Equals(control, StringComparison.OrdinalIgnoreCase)) return true;
            foreach (string a in Axes) if (a.Equals(control, StringComparison.OrdinalIgnoreCase)) return true;
            return false;
        }

        // The package's bindings.ini as shipped (crates\larp-hle\src\modules\gameinput\bindings.ini).
        public const string Default = @"# Edit while the game is closed, or save for your next launch.
# Multiple keys for one button are separated by commas. Mouse1 = left, Mouse2 = right.
# A-Z, 0-9, named keys below, or Windows virtual key codes such as 0xA2.
# WheelUp and WheelDown are the mouse wheel: each notch is one short press (about 70 ms,
# 40 ms apart when queued), e.g. ""DpadUp = Up, WheelUp"". Bound to nothing by default.
# Sensitivity is stick deflection per cursor pixel over an 8 ms polling interval.
# LookUp, LookDown, LookLeft and LookRight push the right stick from keys (the mouse still
# looks), e.g. ""LookUp = I"". Bound to nothing by default.
Sensitivity = 0.135
# NativeAim = 1 aims 1:1 through the game's own camera (raw mouse, no stick acceleration);
# 0 uses the right stick as above. AimSensitivity is radians per mouse count (0.00005 to 0.05).
# InvertY = 1 swaps up and down for the 1:1 aim.
NativeAim = 1
AimSensitivity = 0.0015
InvertY = 0
# MenuMouse = 1 shows the cursor on the game's menus and map: hover selects, left click = A,
# right click = B, wheel = up/down; on the map drag to pan, wheel zooms, click sets a waypoint.
MenuMouse = 1
# Prompts: what the game's button prompts show. keys = your keys from this file as key caps,
# pad = the Xbox buttons (for playing with a controller), auto = keys unless a controller button
# was pressed last when the game first loads its icons (about 8 s after start). The game keeps
# that choice until you quit.
Prompts = keys
# MouseLock: this key locks the mouse out of the game and back (F1 to F24, or none). While
# locked the game ignores the mouse (aim, buttons, wheel, menu cursor) and the cursor can leave
# the window; the keyboard still plays.
MouseLock = F2
MoveUp = W
MoveDown = S
MoveLeft = A
MoveRight = D
# Sprint: held while moving, sprints as SprintMode says: click (LS clicked once as you start
# moving), hold (LS held in), tap (A tapped over and over, GTA V style) or holda (A held).
Sprint = Shift
SprintMode = click
RT = Mouse1
LT = Mouse2
A = Enter
B = R, Backspace
X = Space
Y = F
LB = Tab
RB = Q
LS = Ctrl
RS = Mouse3, C
# Focus: LS and RS pressed in together (the game's Focus) from one key.
Focus = Z
Menu = Esc
View = V
DpadUp = Up
DpadDown = Down
DpadLeft = Left
DpadRight = Right, E
# Walk: held, the movement keys push the stick only WalkScale of the way (0.05 to 1).
Walk = G
WalkScale = 0.5
# Driving keys: on by themselves in the driver's seat of a car, bike or boat (DriveAuto = 1;
# 0 turns that off), and while Caps Lock is on (its light shows it; DriveToggle names another
# key, or none). Drive.<button or axis> = keys works like the lines above; while driving, a key
# bound here does only this (W the throttle, not forward). RT throttle, LT brake/reverse,
# RB handbrake, LS horn. Steering stays on A and D.
DriveAuto = 1
DriveToggle = CapsLock
Drive.RT = W
Drive.LT = S
Drive.RB = Space
Drive.LS = E
# Flying keys: on by themselves in an aircraft's pilot's seat (FlyAuto = 1; 0 turns that off),
# and they win over the driving keys. Fly.<button or axis> = keys as above; while flying, a key
# bound here does only this. The game's aircraft: RT throttle / climb, LT slow / descend,
# X yaw left, B yaw right, RB fire, LS landing gear. W, S, A and D stay on the left stick:
# pitch (W nose down) and roll. NumAdd, NumSubtract and Num0 to Num9 are the number pad (NumLock on).
# FlyMouse = 1: flying, the mouse pitches and rolls (the left stick) instead of looking.
FlyAuto = 1
FlyMouse = 0
Fly.RT = Shift, NumAdd
Fly.LT = Ctrl, NumSubtract
Fly.X = Q, Num7
Fly.B = E, Num9
Fly.RB = Space, Num0
Fly.LS = G
# Puzzle drag: held, the mouse places that stick and it stays where you leave it (slide, drag
# and turn puzzles); let go, it recentres. The camera holds still meanwhile. DragRange is the
# mouse counts from the centre to a full stick (20 to 5000; 400 is about half an inch at 800 DPI).
# A drag key does nothing else.
LeftStickDrag = Mouse4
RightStickDrag = Mouse5
DragRange = 400
# LmbMelee = 1: on foot and unarmed, the left button also punches (X). It never does with a
# weapon in hand, or while the game's weapon is unknown.
LmbMelee = 0
# AdsSensitivity: the aim is this many times as fast while aiming a weapon on foot (LT held);
# 0.1 to 2, 1 = no change.
AdsSensitivity = 1
";
    }
}
