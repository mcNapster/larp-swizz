// The package files' editing (Package.cs): bindings.ini kept readable by larp, options.ini kept as launch.ps1
// reads it. Run from RecommendedTests.Main by scripts\test-launcher.ps1.
using System;
using System.Collections.Generic;
using System.IO;

namespace Larp
{
    static class PackageTests
    {
        static int fails;

        static void Check(bool ok, string what)
        {
            if (ok) return;
            fails++;
            Console.WriteLine("FAIL " + what);
        }

        public static int Run()
        {
            // The default file reads, and a key's lines are edited in place, comments kept.
            BindingsFile b = BindingsFile.Defaults("x.ini");
            Check(b.Problem() == null, "default bindings.ini reads: " + b.Problem());
            b.Set("B", "R, Backspace, F");
            Check(b.Get("B") == "R, Backspace, F", "B set: " + b.Get("B"));
            Check(b.Text().Contains("B = R, Backspace, F\r\nX = Space"), "B stays in its place");
            Check(b.Text().StartsWith("# Edit while the game is closed"), "comments kept");
            // A key not in the file is added; emptied, its line goes (larp refuses an empty one).
            b.Set("LookUp", "I");
            Check(b.Text().EndsWith("LookUp = I\r\n"), "LookUp added at the end");
            b.Set("LookUp", "");
            Check(b.Get("LookUp") == null && b.Problem() == null, "LookUp removed");
            // Several lines of one key: read joined, set into the first.
            BindingsFile two = new BindingsFile("y.ini", new List<string> { "A = Enter # confirm", "Y = F", "A = Space" });
            Check(two.Get("A") == "Enter, Space", "two A lines joined: " + two.Get("A"));
            two.Set("A", "Mouse4");
            Check(two.Text() == "A = Mouse4 # confirm\r\nY = F\r\n", "one A line, its comment kept: " + two.Text());
            // What larp refuses.
            Check(new BindingsFile("z", new List<string> { "A = Foo" }).Problem() == "line 1: A = Foo", "unknown key name refused");
            Check(new BindingsFile("z", new List<string> { "Jump = Space" }).Problem() != null, "unknown button refused");
            Check(new BindingsFile("z", new List<string> { "WalkScale = 2" }).Problem() != null, "WalkScale over 1 refused");
            Check(new BindingsFile("z", new List<string> { "Drive.RT = W", "DriveToggle = none", "MouseLock = F13", "RS = 0xA2, WheelUp" }).Problem() == null, "drive, none, F13, hex and wheel read");

            Check(new BindingsFile("z", new List<string> { "Fly.RT = Shift, NumAdd", "Fly.MoveUp = Num8", "FlyAuto = 0", "FlyMouse = 1", "LeftStickDrag = Mouse4", "RightStickDrag =", "DragRange = 250", "LmbMelee = 1", "AdsSensitivity = 0.5" }).Problem() == null, "fly layer, drag, melee and ADS read");
            Check(new BindingsFile("z", new List<string> { "Fly.Nope = Q" }).Problem() != null, "unknown fly control refused");
            Check(new BindingsFile("z", new List<string> { "AdsSensitivity = 3" }).Problem() != null, "AdsSensitivity over 2 refused");
            Check(new BindingsFile("z", new List<string> { "DragRange = 10" }).Problem() != null, "DragRange under 20 refused");
            Check(KeyNames.FromVk(0x68) == "Num8" && KeyNames.FromVk(0x6B) == "NumAdd" && KeyNames.Valid("numsubtract"), "number pad keys");

            // Share: a rendered file reads back without machine-specific keys; the bindings merge reads in larp.
            Dictionary<string, string> launcherOpts = new Dictionary<string, string> { { "fps", "40" }, { "card_budget", "8192" }, { "cache_dir", "C:\\x" }, { "ds_lightbar", "red" } };
            Dictionary<string, string> gameOpts = new Dictionary<string, string> { { "upscaler", "dlss" }, { "resolution", "2560x1440" }, { "dlss_mfg_unlock", "on" } };
            string shareError;
            Share.Shared shared = Share.Parse(Share.Render(launcherOpts, gameOpts, "# c\r\nB = R, Backspace\r\nFly.RT = Shift\r\n"), out shareError);
            Check(shared != null && shared.Launcher.Count == 2 && shared.Settings.Count == 1 && shared.Settings[0].Key == "upscaler", "share render and parse: " + shareError);
            Check(shared != null && shared.Bindings.Count == 2 && shared.Bindings[1].Key == "Fly.RT", "share bindings section");
            Check(Share.Parse("[settings]\nfps = 40\n", out shareError) == null && Share.Parse("[larp-settings]\nformat = larp-settings\nversion = 7\n", out shareError) == null, "foreign and newer files refused");
            Check(Share.Excluded("data_dir") && Share.Excluded("game_exe") && Share.Excluded("owned") && !Share.Excluded("upscaler"), "share exclusions");
            BindingsFile merged = Share.MergeBindings("m.ini", shared.Bindings);
            Check(merged.Problem() == null && merged.Get("B") == "R, Backspace" && merged.Get("A") == null && merged.Get("Fly.RT") == "Shift", "share bindings merge: " + merged.Problem());
            Check(merged.Text().StartsWith("# Edit while the game is closed"), "share merge keeps the default comments");

            // Keys pressed in the launcher, as larp's names.
            Check(KeyNames.FromVk('A') == "A" && KeyNames.FromVk('7') == "7", "letters and digits");
            Check(KeyNames.FromVk(0x70) == "F1" && KeyNames.FromVk(0x87) == "F24", "F keys");
            Check(KeyNames.FromVk(16) == "Shift" && KeyNames.FromVk(0x14) == "CapsLock" && KeyNames.FromVk(27) == "Esc", "named keys");
            Check(KeyNames.FromVk(0x5B) == "0x5B" && KeyNames.Valid(KeyNames.FromVk(0x5B)), "other keys as hex");
            Check(!KeyNames.Valid("F25") && !KeyNames.Valid("0x00") && !KeyNames.Valid("") && KeyNames.Valid("mouse3"), "Valid as larp's key()");

            // options.ini: read into the store and written back in place.
            string root = Path.Combine(Path.GetTempPath(), "larp-launcher-test-" + Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(root);
            try
            {
                string ini = PackageOptions.Path_(root);
                File.WriteAllText(ini, "; frames\nframe_rate = 40\nstream_budget = 6236 ; MB\npipeline_preload = drawn\nowned = 9PN4LLBR8RCH\n");
                DateTime before = File.GetLastWriteTimeUtc(ini).AddSeconds(-5);
                File.SetLastWriteTimeUtc(ini, before);
                Store s = new Store();
                PackageOptions.Load(s, root);
                Check(s.Get("fps", "") == "40" && s.Get("stream_budget", "") == "6236", "options.ini read");
                Check(s.Get("pipeline_preload", "") == "auto", "drawn read as auto: " + s.Get("pipeline_preload", ""));
                Check(s.Get("owned", "") == "9PN4LLBR8RCH", "owned keeps its case");
                // Read and written back unchanged: the file is not touched.
                PackageOptions.Write(s, root);
                Check(File.GetLastWriteTimeUtc(ini) == before, "options.ini not rewritten when nothing changed");
                s.Set("fps", "60");
                s.Set("perf_log", "full");
                // No launch.ps1 in the package: a key not in the file is not added, one in it is set in place.
                PackageOptions.Write(s, root);
                string text = File.ReadAllText(ini);
                Check(text == "; frames\nframe_rate = 60\nstream_budget = 6236 ; MB\npipeline_preload = drawn\nowned = 9PN4LLBR8RCH\n", "options.ini written in place, LF kept, nothing added: " + text);
                // A launch.ps1 that takes perf_log but not precompile (it stops at a key it does not know):
                // only perf_log is added.
                Directory.CreateDirectory(Path.Combine(root, "bin"));
                File.WriteAllText(Path.Combine(Path.Combine(root, "bin"), "launch.ps1"),
                    "param([switch]$Intro)\n$opt = @{ frame_rate = '60'; stream_budget = 'default'; perf_log = 'off' }\n");
                Check(string.Join(",", PackageOptions.Accepted(root).ToArray()) == "frame_rate,stream_budget,perf_log", "launch.ps1's keys read");
                s.Set("precompile", "off");
                PackageOptions.Write(s, root);
                text = File.ReadAllText(ini);
                Check(text == "; frames\nframe_rate = 60\nstream_budget = 6236 ; MB\npipeline_preload = drawn\nowned = 9PN4LLBR8RCH\nperf_log = full\n", "only the key launch.ps1 takes is added: " + text);
                // drawn picked here stays drawn.
                s.Set("pipeline_preload", "drawn");
                PackageOptions.Load(s, root);
                Check(s.Get("pipeline_preload", "") == "drawn", "drawn picked stays drawn");
            }
            finally { Directory.Delete(root, true); }
            return fails;
        }
    }
}
