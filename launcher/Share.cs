// Export and import of the settings as one .ini to share (the Advanced tab's buttons). The same format as larp's F10
// Share page (crates\larp-hle\src\settings\share.rs): [larp-settings] format and version, [settings] the game's
// settings.ini options, [bindings] bindings.ini's keys, and [launcher] the launcher's own options (F10 leaves that
// section alone). Nothing machine-specific goes in: no folder or path, no monitor or resolution, no memory budget,
// no owned add-ons, nothing for one card (MFG on RTX 40). After larp 1.2.0's settings/share.rs (gamingwithhomie).
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;

namespace Larp
{
    static class Share
    {
        public const string FileName = "larp-settings-export.ini";
        const string Format = "larp-settings";
        const int Version = 1;
        const long MaxBytes = 1 << 20;

        static readonly string[] NotShared = { "display", "resolution", "stream_budget", "card_budget", "dlss_mfg_unlock",
            "mfg_unlocker", "log", "perf_log", "owned", "extra", "bindings", "posfetch" };

        // Whether `key` stays on this machine: by name, or by looking like a folder, a path, a library or a device.
        public static bool Excluded(string key)
        {
            string k = (key ?? "").Trim().ToLowerInvariant();
            if (Array.IndexOf(NotShared, k) >= 0 || k.EndsWith("_dir") || k.EndsWith("_id")) return true;
            foreach (string w in new string[] { "path", "folder", "dll", "device", "guid", "serial", "exe" })
                if (k.Contains(w)) return true;
            return false;
        }

        // The launcher's options that are shared, by key.
        public static Dictionary<string, Opt> LauncherOptions(Store s)
        {
            Dictionary<string, Opt> all = new Dictionary<string, Opt>(StringComparer.OrdinalIgnoreCase);
            List<Opt> list = new List<Opt>(Settings.Options());
            list.AddRange(Settings.Advanced(s));
            list.Add(new Opt("mnk", "Mouse and keys", false, "on", new string[] { "on", "off" }, new string[] { "On", "Off" }, ""));
            foreach (Opt o in list) if (!Excluded(o.Key) && !all.ContainsKey(o.Key)) all[o.Key] = o;
            return all;
        }

        public sealed class Shared
        {
            public readonly List<KeyValuePair<string, string>> Launcher = new List<KeyValuePair<string, string>>();
            public readonly List<KeyValuePair<string, string>> Settings = new List<KeyValuePair<string, string>>();
            public readonly List<KeyValuePair<string, string>> Bindings = new List<KeyValuePair<string, string>>();
        }

        // `key = value` lines of an ini text, without comments and section headers.
        static List<KeyValuePair<string, string>> KeyLines(string text)
        {
            List<KeyValuePair<string, string>> found = new List<KeyValuePair<string, string>>();
            foreach (string line in (text ?? "").Replace("\r\n", "\n").Split('\n'))
            {
                string t = line.Trim().TrimStart('﻿');
                if (t.Length == 0 || t[0] == '#' || t[0] == ';' || t[0] == '[') continue;
                int eq = t.IndexOf('=');
                if (eq <= 0) continue;
                string v = t.Substring(eq + 1);
                int cut = v.IndexOf('#');
                if (cut >= 0) v = v.Substring(0, cut);
                found.Add(new KeyValuePair<string, string>(t.Substring(0, eq).Trim(), v.Trim()));
            }
            return found;
        }

        public static string Render(Dictionary<string, string> launcher, Dictionary<string, string> settings, string bindings)
        {
            StringBuilder b = new StringBuilder();
            b.Append("; larp settings, to share: the launcher's Import, or F10 > Share > Import with this file\r\n");
            b.Append("; beside settings.ini. Nothing machine-specific is in it (folders, resolution, memory budgets).\r\n");
            b.Append("[" + Format + "]\r\nformat = " + Format + "\r\nversion = " + Version + "\r\n\r\n[settings]\r\n");
            foreach (KeyValuePair<string, string> p in settings) if (!Excluded(p.Key)) b.Append(p.Key + " = " + p.Value + "\r\n");
            if (bindings != null)
            {
                b.Append("\r\n[bindings]\r\n");
                foreach (KeyValuePair<string, string> p in KeyLines(bindings)) b.Append(p.Key + " = " + p.Value + "\r\n");
            }
            b.Append("\r\n[launcher]\r\n");
            foreach (KeyValuePair<string, string> p in launcher) if (!Excluded(p.Key)) b.Append(p.Key + " = " + p.Value + "\r\n");
            return b.ToString();
        }

        // The file's sections; null with `error` when it is not a settings file.
        public static Shared Parse(string text, out string error)
        {
            Shared s = new Shared();
            string section = "", format = null;
            int version = -1;
            foreach (string line in (text ?? "").Replace("\r\n", "\n").Split('\n'))
            {
                string t = line.Trim().TrimStart('﻿');
                if (t.Length == 0 || t[0] == ';' || t[0] == '#') continue;
                if (t[0] == '[' && t.EndsWith("]")) { section = t.Substring(1, t.Length - 2).Trim().ToLowerInvariant(); continue; }
                int eq = t.IndexOf('=');
                if (eq <= 0) continue;
                string k = t.Substring(0, eq).Trim(), v = t.Substring(eq + 1);
                int cut = v.IndexOfAny(new char[] { '#', ';' });
                if (cut >= 0) v = v.Substring(0, cut);
                v = v.Trim();
                KeyValuePair<string, string> kv = new KeyValuePair<string, string>(k, v);
                if (section == Format && k.Equals("format", StringComparison.OrdinalIgnoreCase)) format = v;
                else if (section == Format && k.Equals("version", StringComparison.OrdinalIgnoreCase)) int.TryParse(v, out version);
                else if (section == "settings") s.Settings.Add(kv);
                else if (section == "bindings") s.Bindings.Add(kv);
                else if (section == "launcher") s.Launcher.Add(kv);
            }
            error = null;
            if (format != Format) error = "not a larp settings file (no [" + Format + "] format = " + Format + ")";
            else if (version < 0) error = "no version";
            else if (version > Version) error = "made by a newer larp (version " + version + ")";
            return error == null ? s : null;
        }

        // bindings.ini from the package's default (its comments and order) with the shared keys: a default key not
        // shared is left out, a shared key the default lacks goes at the end.
        public static BindingsFile MergeBindings(string path, List<KeyValuePair<string, string>> lines)
        {
            Dictionary<string, List<string>> joined = new Dictionary<string, List<string>>(StringComparer.OrdinalIgnoreCase);
            List<string> order = new List<string>();
            foreach (KeyValuePair<string, string> p in lines)
            {
                if (!joined.ContainsKey(p.Key)) { joined[p.Key] = new List<string>(); order.Add(p.Key); }
                if (p.Value.Length > 0) joined[p.Key].Add(p.Value);
            }
            BindingsFile b = BindingsFile.Defaults(path);
            foreach (KeyValuePair<string, string> p in KeyLines(BindingsFile.Default))
                if (!joined.ContainsKey(p.Key)) b.Set(p.Key, "");
            foreach (string k in order) b.Set(k, string.Join(", ", joined[k].ToArray()));
            return b;
        }

        // Writes the share file at `dest`; the status line's text.
        public static string Export(Store s, string larp, string bindingsPath, string dest)
        {
            Dictionary<string, string> launcher = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            foreach (KeyValuePair<string, Opt> p in LauncherOptions(s)) launcher[p.Key] = s.Get(p.Key, p.Value.Otherwise);
            Dictionary<string, string> settings = larp != null ? GameSettings.Read(GameSettings.PathFor(s, larp)) : new Dictionary<string, string>();
            foreach (KeyValuePair<string, string> p in GameSettings.Wanted(s)) settings[p.Key] = p.Value;
            string bindings = null;
            try { if (File.Exists(bindingsPath)) bindings = File.ReadAllText(bindingsPath, Encoding.UTF8); }
            catch (Exception) { }
            try
            {
                File.WriteAllText(dest, Render(launcher, settings, bindings), new UTF8Encoding(false));
                return "MISSION PASSED: settings exported to " + dest + (bindings == null ? " (no bindings.ini yet, so no keys)." : ".");
            }
            catch (Exception e) { return "Not exported: " + e.Message; }
        }

        // Takes the share file at `src` into the launcher, the game's settings.ini and bindings.ini; the status
        // line's text.
        public static string Import(Store s, string larp, string bindingsPath, string src)
        {
            string text;
            try
            {
                if (new FileInfo(src).Length > MaxBytes) return "Not imported: " + src + " is too large for a settings file.";
                text = File.ReadAllText(src, Encoding.UTF8);
            }
            catch (Exception e) { return "Not imported: " + e.Message; }
            string error;
            Shared shared = Parse(text, out error);
            if (shared == null) return "Not imported: " + error + ".";
            int set = 0, skipped = 0;
            Dictionary<string, Opt> opts = LauncherOptions(s);
            foreach (KeyValuePair<string, string> p in shared.Launcher)
            {
                Opt o;
                if (!opts.TryGetValue(p.Key, out o) || Array.IndexOf(o.Values, p.Value) < 0) { skipped++; continue; }
                if (s.Get(o.Key, o.Otherwise) != p.Value) { s.Set(o.Key, p.Value); set++; }
            }
            s.Save();
            string notes = "";
            if (shared.Settings.Count > 0)
            {
                if (larp == null) notes += " Game settings not taken: larp.exe was not found.";
                else
                {
                    Dictionary<string, string> want = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
                    foreach (KeyValuePair<string, string> p in shared.Settings)
                    {
                        bool word = p.Key.Length > 0 && System.Text.RegularExpressions.Regex.IsMatch(p.Key, "^[A-Za-z0-9_]+$");
                        if (!word || Excluded(p.Key) || p.Value.IndexOfAny(new char[] { '\\', '/', ':' }) >= 0) { skipped++; continue; }
                        want[p.Key] = p.Value;
                    }
                    string path = GameSettings.PathFor(s, larp);
                    try
                    {
                        Directory.CreateDirectory(Path.GetDirectoryName(path));
                        string before = File.Exists(path) ? File.ReadAllText(path, Encoding.UTF8)
                            : "; The compatibility layer's settings for this title (written by the launcher; F10 changes them too).\r\n";
                        File.WriteAllText(path, GameSettings.Put(before, want), new UTF8Encoding(false));
                        set += want.Count;
                        if (GameSettings.Adopt(s, GameSettings.Read(path))) s.Save();
                    }
                    catch (Exception e) { notes += " Game settings not written: " + e.Message; }
                }
            }
            if (shared.Bindings.Count > 0)
            {
                BindingsFile b = MergeBindings(bindingsPath, shared.Bindings);
                string problem = b.Problem();
                if (problem != null) notes += " Keys not taken: larp would not read them (" + problem + ").";
                else
                {
                    try
                    {
                        if (File.Exists(bindingsPath)) File.Copy(bindingsPath, bindingsPath + ".before-import", true);
                        b.Save();
                        notes += " Keys written to " + bindingsPath + " (the old file kept as .before-import).";
                    }
                    catch (Exception e) { notes += " Keys not written: " + e.Message; }
                }
            }
            return "Imported: " + set + " settings" + (skipped > 0 ? ", " + skipped + " skipped" : "") + "." + notes;
        }
    }
}
