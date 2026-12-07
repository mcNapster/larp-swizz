// The launcher's picture options and the game's settings.ini (data\7952987A\settings.ini), the file larp's F10 menu
// reads and writes. The launcher writes its choices there at START instead of passing them as LARP_ variables:
// a variable fixes an option for the whole run and F10 can no longer change it, while the file is only where the
// run starts from. F10's changes are written back to the same file at once, and the launcher takes them in when it
// opens and when the game ends, so the two never disagree. An option left at "As set in the game (F10 menu)" is
// not written: F10 alone has it.
using System;
using System.Collections.Generic;
using System.IO;
using System.Text;

namespace Larp
{
    static class GameSettings
    {
        // The title's folder in the data folder.
        public const string Title = "7952987A";
        const string Menu = "menu";

        // A launcher option with one settings.ini key: the launcher's values and the file's, in the same order.
        sealed class Pair
        {
            public readonly string Key, IniKey, Otherwise;
            public readonly string[] Ours, Theirs;
            public Pair(string key, string iniKey, string otherwise, string[] ours, string[] theirs)
            {
                Key = key; IniKey = iniKey; Otherwise = otherwise; Ours = ours; Theirs = theirs;
            }
            // Whether the launcher has an "As set in the game" choice for it.
            public bool HasMenu { get { return Otherwise == Menu; } }
        }

        static readonly Pair[] Pairs = {
            new Pair("upscaler", "upscaler", Menu,
                new[] { "dlss", "dlss-rr", "fsr", "off" }, new[] { "dlss", "dlss-rr", "fsr", "off" }),
            new Pair("upscaler_mode", "upscaler_mode", Menu,
                new[] { "1", "0.9", "0.85", "0.8", "0.75", "0.6666667", "0.58", "0.5", "0.3333333" }, new[] { "dlaa", "0.9", "0.85", "0.8", "0.75", "quality", "balanced", "performance", "ultra performance" }),
            new Pair("sharpening", "upscaler_sharpening", Menu,
                new[] { "off", "0.3", "0.5", "0.8" }, new[] { "off", "0.3", "0.5", "0.8" }),
            new Pair("textures", "texture_detail", Menu,
                new[] { "0", "1", "2" }, new[] { "full", "1 level down", "2 levels down" }),
            new Pair("first_person", "first_person", Menu,
                new[] { "off", "on" }, new[] { "off", "on" }),
            new Pair("fps", "frame_rate", "60",
                new[] { "30", "40", "60" }, new[] { "30", "40", "60" }),
            new Pair("dlss_mfg_unlock", "dlss_mfg_unlock", "off",
                new[] { "off", "on" }, new[] { "off", "on" }),
        };

        // Frame generation is one launcher option ("dlss-3x") over two keys.
        const string FramegenKey = "framegen";
        static readonly string[] Framegens = { "off", "dlss-2x", "dlss-3x", "dlss-4x", "fsr-2x", "skodar-2x", "skodar-3x", "skodar-4x" };

        public static string PathFor(Store s, string larp)
        {
            string data = Settings.Folder(s, "data_dir", Path.Combine(Settings.Root(larp), "data"));
            return Path.Combine(Path.Combine(data, Title), "settings.ini");
        }

        // What the launcher's choices put in settings.ini (key to value); options at "As set in the game" give nothing.
        public static Dictionary<string, string> Wanted(Store s)
        {
            Dictionary<string, string> want = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            foreach (Pair p in Pairs)
            {
                int at = Array.IndexOf(p.Ours, s.Get(p.Key, p.Otherwise));
                if (at >= 0) want[p.IniKey] = p.Theirs[at];
            }
            string fg = s.Get(FramegenKey, Menu);
            if (fg == "off") want["frame_generation"] = "off";
            else if (Array.IndexOf(Framegens, fg) > 0)
            {
                string[] parts = fg.Split('-');
                want["frame_generator"] = parts[0];
                want["frame_generation"] = parts[1];
            }
            return want;
        }

        // The file's `key = value` lines (keys in lower case); empty when there is no file.
        public static Dictionary<string, string> Read(string path)
        {
            Dictionary<string, string> found = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            try
            {
                if (!File.Exists(path)) return found;
                foreach (string line in File.ReadAllLines(path, Encoding.UTF8)) Entry(line, found);
            }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
            return found;
        }

        static void Entry(string line, Dictionary<string, string> into)
        {
            string t = line.Trim();
            if (t.Length == 0 || t[0] == ';' || t[0] == '#' || t[0] == '[') return;
            int eq = t.IndexOf('=');
            if (eq <= 0) return;
            into[t.Substring(0, eq).Trim()] = t.Substring(eq + 1).Trim();
        }

        // `text` with each of `values` in place: its line replaced where the key has one (comments and the rest
        // kept), else added at the end.
        public static string Put(string text, Dictionary<string, string> values)
        {
            List<string> lines = new List<string>((text ?? "").Replace("\r\n", "\n").Split('\n'));
            if (lines.Count > 0 && lines[lines.Count - 1].Length == 0) lines.RemoveAt(lines.Count - 1);
            Dictionary<string, bool> done = new Dictionary<string, bool>(StringComparer.OrdinalIgnoreCase);
            for (int i = 0; i < lines.Count; i++)
            {
                Dictionary<string, string> one = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
                Entry(lines[i], one);
                foreach (string key in one.Keys)
                {
                    string v;
                    if (values.TryGetValue(key, out v) && !done.ContainsKey(key))
                    {
                        lines[i] = key + " = " + v;
                        done[key] = true;
                    }
                }
            }
            foreach (KeyValuePair<string, string> p in values)
                if (!done.ContainsKey(p.Key)) lines.Add(p.Key + " = " + p.Value);
            return string.Join("\r\n", lines.ToArray()) + "\r\n";
        }

        // Writes the launcher's choices into the file before a start. False (with `error`) when it could not.
        public static bool Write(Store s, string path, out string error)
        {
            error = null;
            Dictionary<string, string> want = Wanted(s);
            if (want.Count == 0) return true;
            try
            {
                Directory.CreateDirectory(Path.GetDirectoryName(path));
                // A new file: larp writes its full commented one only when there is none, so start from its header
                // line; larp reads the keys wherever they stand.
                string text = File.Exists(path) ? File.ReadAllText(path, Encoding.UTF8)
                    : "; The compatibility layer's settings for this title (written by the launcher; F10 changes them too).\r\n";
                string next = Put(text, want);
                if (next == text) return true;
                string temp = path + ".launcher";
                File.WriteAllText(temp, next, new UTF8Encoding(false));
                if (File.Exists(path)) File.Replace(temp, path, null);
                else File.Move(temp, path);
                return true;
            }
            catch (Exception e)
            {
                error = e.Message;
                return false;
            }
        }

        // Takes F10's changes in the file into the launcher's options. Only options the launcher sets: one at "As set
        // in the game" stays so. A value the launcher has no choice for, or `default`, makes it "As set in the game"
        // where it has that choice (F10's value then stands), and leaves it otherwise. True when something changed.
        public static bool Adopt(Store s, Dictionary<string, string> file)
        {
            bool changed = false;
            foreach (Pair p in Pairs)
            {
                string mine = s.Get(p.Key, p.Otherwise);
                if (mine == Menu) continue;
                string theirs;
                if (!file.TryGetValue(p.IniKey, out theirs)) continue;
                int at = Array.IndexOf(p.Theirs, theirs.ToLowerInvariant());
                string next = at >= 0 ? p.Ours[at] : (p.HasMenu ? Menu : mine);
                if (next != mine) { s.Set(p.Key, next); changed = true; }
            }
            string fg = s.Get(FramegenKey, Menu);
            string gen, count;
            if (fg != Menu && file.TryGetValue("frame_generation", out count))
            {
                count = count.ToLowerInvariant();
                if (!file.TryGetValue("frame_generator", out gen)) gen = fg.Contains("-") ? fg.Split('-')[0] : "dlss";
                gen = gen.ToLowerInvariant();
                string next = count == "off" ? "off" : gen + "-" + count;
                if (Array.IndexOf(Framegens, next) < 0) next = Menu;
                if (next != fg) { s.Set(FramegenKey, next); changed = true; }
            }
            return changed;
        }
    }
}
