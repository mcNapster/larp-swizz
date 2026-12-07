// The launcher's picture options in the game's settings.ini (GameSettings.cs): written where F10 keeps them, the
// file's comments and other keys left alone, and F10's changes taken back. Run from RecommendedTests.Main by
// scripts\test-launcher.ps1.
using System;
using System.Collections.Generic;

namespace Larp
{
    static class GameSettingsTests
    {
        static int fails;

        static void Check(bool ok, string what)
        {
            if (ok) return;
            fails++;
            Console.WriteLine("FAIL game settings: " + what);
        }

        static Dictionary<string, string> Parse(string text)
        {
            Dictionary<string, string> d = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            string path = System.IO.Path.GetTempFileName();
            try { System.IO.File.WriteAllText(path, text); d = GameSettings.Read(path); }
            finally { System.IO.File.Delete(path); }
            return d;
        }

        public static int Run()
        {
            // DLSS preset and pipeline wait: start switches, none by default.
            string fakeLarp = System.IO.Path.Combine(System.IO.Path.Combine(System.IO.Path.Combine(System.IO.Path.GetTempPath(), "larp-env-test"), "bin"), "larp.exe");
            Store e = new Store();
            Dictionary<string, string> env = Settings.Environment_(e, fakeLarp, null);
            Check(!env.ContainsKey("LARP_DLSS_PRESET") && !env.ContainsKey("LARP_PIPELINE_WAIT_MS"), "preset and wait unset by default");
            e.Set("dlss_preset", "k");
            e.Set("pipeline_wait", "8");
            env = Settings.Environment_(e, fakeLarp, null);
            Check(env["LARP_DLSS_PRESET"] == "K" && env["LARP_PIPELINE_WAIT_MS"] == "8", "preset K, wait 8");
            e.Set("dlss_preset", "zz");
            e.Set("pipeline_wait", "-3");
            env = Settings.Environment_(e, fakeLarp, null);
            Check(!env.ContainsKey("LARP_DLSS_PRESET") && !env.ContainsKey("LARP_PIPELINE_WAIT_MS"), "bad values ignored");
            // Tiled shadows: larp's form unless Bellic's lane pairs are picked.
            Check(!env.ContainsKey("LARP_TILED_SHADOWS"), "tiled shadows unset by default");
            e.Set("tiled_shadows", "pairs");
            env = Settings.Environment_(e, fakeLarp, null);
            Check(env["LARP_TILED_SHADOWS"] == "pairs", "tiled shadows pairs");
            e.Set("tiled_shadows", "default");
            env = Settings.Environment_(e, fakeLarp, null);
            // Recording threads: larp's defaults unless priority or off is picked.
            Check(!env.ContainsKey("LARP_RECORD_SIDE") && !env.ContainsKey("LARP_RECORD_SIDE_PARTS"), "record side unset by default");
            e.Set("record_side", "priority");
            env = Settings.Environment_(e, fakeLarp, null);
            Check(env["LARP_RECORD_SIDE_PARTS"] == "priority,reserve" && !env.ContainsKey("LARP_RECORD_SIDE"), "record side priority");
            e.Set("record_side", "off");
            env = Settings.Environment_(e, fakeLarp, null);
            Check(env["LARP_RECORD_SIDE"] == "0" && !env.ContainsKey("LARP_RECORD_SIDE_PARTS"), "record side off");
            e.Set("record_side", "auto");
            env = Settings.Environment_(e, fakeLarp, null);
            // Controller button prompts: unset when automatic, else passed on (xbox wins over key caps in larp).
            Check(!env.ContainsKey("LARP_PROMPTS"), "prompts unset by default");
            foreach (string p in new string[] { "xbox", "playstation", "keys" })
            {
                e.Set("pad_prompts", p);
                env = Settings.Environment_(e, fakeLarp, null);
                Check(env.ContainsKey("LARP_PROMPTS") && env["LARP_PROMPTS"] == p, "prompts " + p);
            }
            e.Set("pad_prompts", "auto");
            env = Settings.Environment_(e, fakeLarp, null);
            // The Focus line (LS + RS) is a button larp reads.
            Check(new BindingsFile("x", new List<string> { "Focus = Z" }).Problem() == null, "Focus binding reads");
            // Frame pacing: the game's cap unless Reflex's limiter is picked.
            Check(!env.ContainsKey("LARP_REFLEX_LIMIT"), "Reflex limiter off by default");
            e.Set("frame_pacing", "reflex");
            env = Settings.Environment_(e, fakeLarp, null);
            Check(env.ContainsKey("LARP_REFLEX_LIMIT") && env["LARP_REFLEX_LIMIT"] == "1", "Reflex limiter on");
            e.Set("frame_pacing", "game");
            env = Settings.Environment_(e, fakeLarp, null);
            Check(!env.ContainsKey("LARP_EVEN_PACING"), "even pacing off by default");
            e.Set("even_pacing", "on");
            env = Settings.Environment_(e, fakeLarp, null);
            Check(env.ContainsKey("LARP_EVEN_PACING") && env["LARP_EVEN_PACING"] == "1", "even pacing on");
            e.Set("even_pacing", "off");
            env = Settings.Environment_(e, fakeLarp, null);
            // A long path is shortened in its middle at a separator, keeping its drive and its end.
            Func<string, int> chars = t => t.Length;
            Check(PathText.Shorten(@"C:\a\b", 20, chars) == @"C:\a\b", "short path whole");
            Check(PathText.Shorten(@"C:\Users\someone\Downloads\larp\cache", 20, chars) == "C:\\\u2026\\larp\\cache", "path shortened at a separator");
            Check(PathText.Shorten(@"(default: C:\Users\someone\Downloads\larp\cache)", 22, chars) == "(default: C:\\\u2026\\cache)", "default path keeps its prefix");
            Check(PathText.Shorten(@"C:\x\averyveryverylongfilename.exe", 12, chars).Length <= 12, "too long a last part still fits");
            // PS5 controller: larp's own (automatic) unless turned off or a colour picked.
            Check(!env.ContainsKey("LARP_DS_TRIGGERS") && !env.ContainsKey("LARP_DS_HAPTICS") && !env.ContainsKey("LARP_DS_LIGHTBAR"), "DualSense unset by default");
            e.Set("ds_effects", "off");
            e.Set("ds_haptics", "off");
            e.Set("ds_lightbar", "amber");
            env = Settings.Environment_(e, fakeLarp, null);
            Check(env["LARP_DS_TRIGGERS"] == "0" && env["LARP_DS_HAPTICS"] == "0" && env["LARP_DS_LIGHTBAR"] == "amber", "DualSense off, amber");
            e.Set("ds_lightbar", "purple; rm");
            env = Settings.Environment_(e, fakeLarp, null);
            Check(!env.ContainsKey("LARP_DS_LIGHTBAR"), "unknown light bar ignored");

            Store s = new Store();
            // Nothing set in the launcher: nothing written (F10 alone).
            Check(GameSettings.Wanted(s).Count == 2, "defaults write only the frame rate and MFG on RTX 40, " + GameSettings.Wanted(s).Count);

            s.Set("upscaler", "dlss");
            s.Set("upscaler_mode", "0.6666667");
            s.Set("framegen", "dlss-3x");
            s.Set("textures", "0");
            s.Set("first_person", "on");
            s.Set("fps", "40");
            s.Set("dlss_mfg_unlock", "on");
            Dictionary<string, string> want = GameSettings.Wanted(s);
            Check(want["upscaler"] == "dlss", "upscaler");
            Check(want["upscaler_mode"] == "quality", "upscaler mode by name");
            Check(want["frame_generation"] == "3x" && want["frame_generator"] == "dlss", "frame generation split");
            Check(want["texture_detail"] == "full", "texture detail by name");
            Check(want["first_person"] == "on", "first person");
            Check(want["frame_rate"] == "40" && want["dlss_mfg_unlock"] == "on", "frame rate, MFG");
            Check(!want.ContainsKey("upscaler_sharpening"), "sharpening at F10 is not written");

            string file = "; comment\r\n[picture]\r\n\r\n; Upscaler.\r\nupscaler = fsr\r\nupscaler_mode = default\r\ntaa = 1\r\n";
            string next = GameSettings.Put(file, want);
            Check(next.Contains("; comment\r\n[picture]\r\n\r\n; Upscaler.\r\nupscaler = dlss\r\nupscaler_mode = quality\r\ntaa = 1\r\n"), "lines replaced in place, comments kept: " + next);
            Check(next.Contains("frame_generation = 3x\r\n") && next.Contains("dlss_mfg_unlock = on\r\n"), "missing keys added");
            Check(GameSettings.Put(next, want) == next, "writing again changes nothing");

            // F10 changed things while the game ran.
            Dictionary<string, string> f10 = Parse(next.Replace("upscaler_mode = quality", "upscaler_mode = balanced")
                .Replace("frame_generation = 3x", "frame_generation = 2x").Replace("upscaler = dlss", "upscaler = default"));
            Check(GameSettings.Adopt(s, f10), "a change is taken in");
            Check(s.Get("upscaler_mode", "") == "0.58", "mode taken in");
            Check(s.Get("framegen", "") == "dlss-2x", "frame generation taken in");
            Check(s.Get("upscaler", "") == "menu", "default in F10 hands the option to F10");
            Check(!GameSettings.Adopt(s, f10), "nothing new the second time");

            // A value the launcher has no choice for: F10's stands.
            Check(GameSettings.Adopt(s, Parse("frame_generation = 6x\r\nupscaler_sharpening = 0.1\r\n")) && s.Get("framegen", "") == "menu", "6x hands frame generation to F10");
            // An option at F10 is never taken over.
            Check(!GameSettings.Adopt(s, Parse("upscaler = fsr\r\n")) && s.Get("upscaler", "") == "menu", "an F10 option stays F10's");

            Console.WriteLine(fails == 0 ? "game settings: all pass" : "game settings: " + fails + " failed");
            return fails;
        }
    }
}
