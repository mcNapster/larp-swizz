// The larp launcher: one window for what is set before the game starts, then it starts
// `larp.exe run "<game.exe>" --execute -- -skipToIIS` with those settings as LARP_* variables and
// writes larp's output to a log file. The look and most of the code are DILIH's launcher's
// (DropItLikeItsHot, launcher\Launcher.cs; Ui.cs here); the settings are larp's own
// (crates\larp-game\src\settings.rs, crates\larp-core\src\config.rs and the variables the layer reads).
//
// larp.exe is looked for beside this program or in a bin folder beside it. With larp.exe in a folder
// named bin (the package's layout) the game runs in the folder above it, with cache\ and data\ there
// by default, as the package's own scripts do.
//
// Built by scripts\build-launcher.ps1 with the C# compiler of the .NET Framework that every
// Windows 10/11 has (C# 5: no newer syntax here).
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;

[assembly: AssemblyTitle("Larp Swizz launcher")]
[assembly: AssemblyProduct("Larp Swizz")]
[assembly: AssemblyDescription("Settings and start for larp")]
[assembly: AssemblyCopyright("GPL-3.0-or-later")]
[assembly: AssemblyVersion("1.2.0.0")]
[assembly: AssemblyFileVersion("1.2.0.0")]

namespace Larp
{
    static class Native
    {
        [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
        [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
        [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
        [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint message, IntPtr wparam, IntPtr lparam);
    }

    // What the PC has, for the low-RAM / small-card warning and the Low-end preset.
    static class Machine
    {
        [StructLayout(LayoutKind.Sequential)]
        class MemoryStatus { public uint Length = 64, Load; public ulong Total, Avail, PageTotal, PageAvail, VirtualTotal, VirtualAvail, Extended; }
        [DllImport("kernel32.dll")] static extern bool GlobalMemoryStatusEx([In, Out] MemoryStatus m);

        // Installed RAM as Windows counts it, in GB (0: not told).
        public static double RamGB()
        {
            MemoryStatus m = new MemoryStatus();
            return GlobalMemoryStatusEx(m) ? m.Total / 1073741824.0 : 0;
        }

        // The card with the most memory of its own: its name and GB, from its driver's registry key (null: none found).
        public static string Card(out double gb)
        {
            string driver;
            return Card(out gb, out driver);
        }

        // Its driver's version too ("": not told): a new driver has an empty shader cache.
        public static string Card(out double gb, out string driver)
        {
            gb = 0;
            driver = "";
            string name = null;
            try
            {
                using (Microsoft.Win32.RegistryKey cls = Microsoft.Win32.Registry.LocalMachine.OpenSubKey(@"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}"))
                    foreach (string sub in cls == null ? new string[0] : cls.GetSubKeyNames())
                    {
                        Microsoft.Win32.RegistryKey k;
                        try { k = cls.OpenSubKey(sub); } catch (System.Security.SecurityException) { continue; }
                        if (k == null) continue;
                        using (k)
                        {
                            object q = k.GetValue("HardwareInformation.qwMemorySize"), d = k.GetValue("HardwareInformation.MemorySize");
                            double bytes = q is long ? (long)q : d is int ? (uint)(int)d : d is byte[] && ((byte[])d).Length >= 4 ? BitConverter.ToUInt32((byte[])d, 0) : 0;
                            if (bytes / 1073741824.0 > gb)
                            {
                                gb = bytes / 1073741824.0;
                                name = (k.GetValue("DriverDesc") ?? "").ToString();
                                driver = (k.GetValue("DriverVersion") ?? "").ToString();
                            }
                        }
                    }
            }
            catch (Exception) { }
            return name;
        }

        // What a full pipeline preload was last done for: the card and its driver.
        public static string DriverSignature()
        {
            double gb;
            string driver;
            string card = Card(out gb, out driver);
            return (card ?? "") + "|" + driver;
        }

        // A plain warning when the PC has less than larp needs to run well ("" when it has enough). Measured on the
        // pans at Jason's house (feat/larp-lowend, 2026-12-05, 1440p DLSS Quality): larp's working set 15-17 GB (22 GB
        // committed), 9.2-9.5 GB of the card's own memory in use.
        public static string Warning()
        {
            double ram = RamGB(), vram;
            string card = Card(out vram);
            List<string> low = new List<string>();
            if (ram > 0 && ram < 20) low.Add(string.Format("{0:0} GB of RAM", ram));
            if (card != null && vram > 0 && vram < 10) low.Add(string.Format("a {0:0} GB card", vram));
            if (low.Count == 0) return "";
            return "This PC has " + string.Join(" and ", low.ToArray()) + ": less than larp needs to run smoothly. Press Low-end for lighter settings, and close other programs (browsers too) while you play.";
        }
    }

    // Settings for this PC, set by themselves (DILIH's launcher, 3ad4fec76 and d8464af6e; its recommended-settings
    // rules, eca53c52e and 4caeda24b, for larp's lists): at the first start and whenever the card, the monitor, the
    // RAM or the processor changed. Only settings nobody chose are set: never set, or still the value set here
    // (kept in "auto_values"); what the player picked in the lists stays, also on new hardware. Never 4K.
    static class Recommended
    {
        // (list key, value) for this PC, and what it is: card, memory, threads, monitor.
        public static List<KeyValuePair<string, string>> For(out string pc)
        {
            double vram, ram = Machine.RamGB();
            string card = Machine.Card(out vram);
            int threads = Environment.ProcessorCount;
            pc = (card != null ? string.Format("{0} ({1:0} GB)", card, vram) : "no card found") + string.Format(", {0:0} GB RAM, {1} threads", Math.Ceiling(ram), threads);
            return For(card, vram, ram, threads, Screen.PrimaryScreen.Bounds.Width, Screen.PrimaryScreen.Bounds.Height);
        }

        // The rules, for a card (null: none found) with `vram` GB, `ram` GB, `threads` and a monitor `height` lines tall.
        public static List<KeyValuePair<string, string>> For(string card, double vram, double ram, int threads, int height)
        {
            return For(card, vram, ram, threads, 0, height);
        }

        // The ultrawide size at 1440 lines for a monitor `width` by `height` (Darner's rule, `native_1440p.rs`
        // `for_monitor`: only a monitor wider than 16:9 with room for 1440 lines keeps its shape), as one of the
        // two shapes known to start: 32:9 (3.2 and wider) gives 5120x1440, 21:9 (from 2.2) 3440x1440; null otherwise.
        public static string Ultrawide(int width, int height)
        {
            if (width <= 0 || height < 1440) return null;
            double shape = (double)width / height;
            if (shape >= 3.2) return "5120x1440";
            if (shape >= 2.2) return "3440x1440";
            return null;
        }

        // As above, with the monitor's width too (0: not known).
        public static List<KeyValuePair<string, string>> For(string card, double vram, double ram, int threads, int width, int height)
        {
            bool small = card != null && vram > 0 && vram < 10;
            List<KeyValuePair<string, string>> picks = new List<KeyValuePair<string, string>>();
            Action<string, string> pick = delegate(string k, string v) { picks.Add(new KeyValuePair<string, string>(k, v)); };
            // Under 10 GB of card memory: the Series S profile and 1080p, the lightest on memory (DILIH's rule);
            // a monitor under 1440 lines gets 1080p too. An ultrawide monitor with 1440 lines or more gets its shape
            // at 1440 lines (Series X, the default console). Otherwise larp's default, 1440p.
            if (small) pick("console", "series-s");
            string wide = small ? null : Ultrawide(width, height);
            pick("resolution", wide ?? (small || (height > 0 && height < 1440) ? "1920x1080" : "2560x1440"));
            if (card != null)
            {
                pick("upscaler", card.IndexOf("RTX", StringComparison.OrdinalIgnoreCase) >= 0 ? "dlss" : "fsr");
                // Under 10 GB: Performance; 10 to 19 GB: Balanced; 20 GB and more: Quality.
                // 20 GB and more (RTX 4090/5090): 80%; at Quality reflections and car paint look waxy (swizz).
                pick("upscaler_mode", small ? "0.5" : vram >= 19.5 ? "0.8" : "0.58");
            }
            if (small) pick("textures", "1");
            // Frame generation only for a game that already renders a steady 30 (eca53c52e): off.
            pick("framegen", "off");
            // 60 needs the memory and the threads for it (DILIH: 30 GB of RAM and 12 threads); else a steady 30.
            pick("fps", ram >= 30 && threads >= 12 ? "60" : "30");
            return picks;
        }

        // What the settings depend on: when it changes (a new card, more RAM), they are set again.
        public static string Signature()
        {
            double vram;
            string card = Machine.Card(out vram);
            return string.Format("{0}|{1:0.#}|{2}|{3:0}|{4}", card, vram, Screen.PrimaryScreen.Bounds.Height, Math.Ceiling(Machine.RamGB()), Environment.ProcessorCount);
        }

        static Dictionary<string, string> AutoValues(Store store)
        {
            Dictionary<string, string> d = new Dictionary<string, string>();
            foreach (string part in store.Get("auto_values", "").Split(','))
            {
                int c = part.IndexOf(':');
                if (c > 0) d[part.Substring(0, c)] = part.Substring(c + 1);
            }
            return d;
        }

        // On a new PC (or the first start): sets the recommendations nobody chose; the status line's text, or null
        // when nothing changed.
        public static string ApplyIfNew(Store store)
        {
            string signature = Signature();
            if (store.Get("hw_signature", "") == signature) return null;
            store.Set("hw_signature", signature);
            string pc;
            List<KeyValuePair<string, string>> picks = For(out pc);
            Dictionary<string, string> auto = AutoValues(store);
            int set = 0, kept = 0;
            foreach (KeyValuePair<string, string> p in picks)
            {
                string was;
                bool free = !store.Has(p.Key) || (auto.TryGetValue(p.Key, out was) && was == store.Get(p.Key, ""));
                if (!free) { if (store.Get(p.Key, "") != p.Value) kept++; continue; }
                if (store.Get(p.Key, "") != p.Value) set++;
                store.Set(p.Key, p.Value);
                auto[p.Key] = p.Value;
            }
            List<string> parts = new List<string>();
            foreach (KeyValuePair<string, string> p in auto) parts.Add(p.Key + ":" + p.Value);
            parts.Sort(StringComparer.Ordinal);
            store.Set("auto_values", string.Join(",", parts.ToArray()));
            store.Save();
            if (set == 0) return null;
            return "MISSION PASSED! Settings tuned for this PC (" + pc + ")" + (kept > 0 ? string.Format("; {0} of your own kept", kept) : "") + ".";
        }
    }


    // LARP_RT_POSITION_FETCH (crates/larp-gpu/src/posfetch.rs, shader_replace.rs), by larp's own rules.
    static class PosFetch
    {
        // The preview runtime in D3D12-sm610\ beside larp.exe, or where larp copies it from (LARP_SM610_SDK, else
        // %LOCALAPPDATA%\dilih\sm610-preview\...), and the 6.10 replacement shaders: the replacement folder's
        // name with -610 (LARP_SHADER_REPLACE, else shader-replace beside larp.exe or two folders up).
        // shortcut: variables given in Further switches are not looked at, only the launcher's own environment.
        public static bool Present(string larp)
        {
            if (larp == null) return false;
            string bin = Path.GetDirectoryName(larp);
            string sdk = Environment.GetEnvironmentVariable("LARP_SM610_SDK");
            string local = Environment.GetEnvironmentVariable("LOCALAPPDATA");
            if (string.IsNullOrEmpty(sdk) && !string.IsNullOrEmpty(local))
                sdk = Path.Combine(local, @"dilih\sm610-preview\agility\build\native\bin\x64");
            foreach (string dll in new string[] { "D3D12Core.dll", "d3d12SDKLayers.dll" })
                if (!File.Exists(Path.Combine(Path.Combine(bin, "D3D12-sm610"), dll))
                    && (string.IsNullOrEmpty(sdk) || !File.Exists(Path.Combine(sdk, dll))))
                    return false;
            string replace = Environment.GetEnvironmentVariable("LARP_SHADER_REPLACE");
            if (replace == "0" || replace == "off" || replace == "none") return false;
            if (string.IsNullOrEmpty(replace))
            {
                replace = Path.Combine(bin, "shader-replace");
                string up = Path.GetDirectoryName(bin);
                up = up == null ? null : Path.GetDirectoryName(up);
                if (!Directory.Exists(replace) && up != null) replace = Path.Combine(up, "shader-replace");
            }
            return Directory.Exists(replace.TrimEnd(Path.DirectorySeparatorChar, '/') + "-610");
        }

        // Windows Developer Mode, which the preview runtime needs (SetSDKVersion is refused without it).
        public static bool DeveloperMode()
        {
            try
            {
                using (Microsoft.Win32.RegistryKey k = Microsoft.Win32.Registry.LocalMachine.OpenSubKey(@"SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock"))
                {
                    object v = k == null ? null : k.GetValue("AllowDevelopmentWithoutDevLicense");
                    return v is int && (int)v == 1;
                }
            }
            catch (Exception) { return false; }
        }
    }
    static class Settings
    {
        // "From the F10 menu": the variable is not set, so the choice saved by the game's own menu (F10, kept in
        // the data folder) applies; a variable set here wins over that menu at every start.
        const string Menu = "menu";
        const string MenuName = "As set in the game (F10 menu)";

        public static Opt[] Options()
        {
            List<string> screens = new List<string>(), screenNames = new List<string>();
            Screen[] all = Screen.AllScreens;
            for (int n = 0; n < all.Length; n++)
            {
                Rectangle b = all[n].Bounds;
                screens.Add(all[n].DeviceName);
                screenNames.Add(string.Format("{0}: {1}x{2} at {3},{4}{5}", n + 1, b.Width, b.Height, b.X, b.Y, all[n].Primary ? " (main)" : ""));
            }
            List<Opt> list = new List<Opt>(new Opt[] {
                new Opt("console", "Console", false, "series-x",
                    new string[] { "series-x", "series-s" },
                    new string[] { "Xbox Series X (default)", "Xbox Series S (lighter)" },
                    "The console the game is told it runs on (larp run --console): its device type and memory. Series S sets the game's lighter settings and a smaller budget for streamed textures."),
                new Opt("resolution", "Resolution", false, "2560x1440",
                    new string[] { "2560x1440", "1920x1080", "1664x936", "1280x720", "3840x2160",
                        "3440x1440", "5120x2160", "5120x1440", "7680x2160", "2560x1600", "2880x1800", "3840x2400" },
                    new string[] { "2560x1440 (default)", "1920x1080", "1664x936", "1280x720", "3840x2160 (4K)",
                        "3440x1440 ultrawide 21:9 (Series X)", "5120x2160 ultrawide 21:9 (Series X, experimental)",
                        "5120x1440 super ultrawide 32:9 (Series X)", "7680x2160 super ultrawide 32:9 (Series X, experimental)",
                        "2560x1600 16:10 (Series X, experimental)", "2880x1800 16:10 (Series X, experimental)", "3840x2400 16:10 (Series X, experimental)" },
                    "The game's output size (LARP_RESOLUTION): its window, its back buffers and the targets sized from them. The game takes it once, at its start, so it is set here and not in the F10 menu. Ultrawide: 3440x1440 (21:9) and 5120x1440 (32:9) are the shapes known to start and play (Darner's findings); the HUD and menus keep their 16:9 shape, centred. They need the Xbox Series X console (with Series S the game gets 2560x1440). Experimental: the wider shapes over 1440 lines (5120x2160, 7680x2160), which did not start in Darner, and the 16:10 ones, taller than 16:9; if the game closes at start, go back to a 1440-line size. The 4K-tall sizes need a card with 16 GB of memory or more."),
                new Opt("display", "Display", false, Screen.PrimaryScreen.DeviceName, screens.ToArray(), screenNames.ToArray(),
                    "The monitor or TV the game is shown on. Once the game's window appears, it is moved there. Choose a resolution of that display's size for a sharp picture (1920x1080 for a 1080p TV)."),
                new Opt("window", "Window", false, "borderless",
                    new string[] { "borderless", "window" },
                    new string[] { "Fullscreen borderless (default)", "With a caption" },
                    "Fullscreen borderless: once the window is on its display, the launcher gives it the Alt+Enter that larp answers by making it a borderless window over that display. Alt+Enter in the game switches back and forth at any time."),
                new Opt("upscaler", "Upscaler", false, Menu,
                    new string[] { Menu, "dlss", "dlss-rr", "fsr", "off" },
                    new string[] { MenuName, "NVIDIA DLSS", "NVIDIA DLSS + Ray Reconstruction", "AMD FSR", "Off (the game's own)" },
                    "What upscales the picture (the game's settings.ini, upscaler; F10 can change it while you play): NVIDIA DLSS (RTX cards; nvngx_dlss.dll in the dlss folder beside larp.exe), AMD FSR (FSR 4 on the AMD cards that have it, else 3.1; the fsr folder beside larp.exe), or the game's own, which renders at two thirds of the output size. dlss-rr: DLSS Ray Reconstruction (nvngx_dlssd.dll in the dlss folder). larp's default: DLSS where the card has it, else FSR. On AMD and Intel cards the DLSS choices give FSR."),
                new Opt("upscaler_mode", "Upscaler quality", false, Menu,
                    new string[] { Menu, "1", "0.9", "0.85", "0.8", "0.75", "0.6666667", "0.58", "0.5", "0.3333333" },
                    new string[] { MenuName, "DLAA (100%)", "90%", "85%", "80% (clean reflections, recommended on RTX 4080/4090)", "75%", "Quality (67%)", "Balanced (58%)", "Performance (50%)", "Ultra performance (33%)" },
                    "The render size while DLSS or FSR upscales, each side as a part of the output's (settings.ini upscaler_mode; F10 can change it while you play). A smaller scene is less work for the card; where the processor is the limit it changes nothing. larp's default: Performance."),
                new Opt("dlss_preset", "DLSS preset", false, "default",
                    new string[] { "default", "k", "l", "j", "f", "0" },
                    new string[] { "M (default)", "K (first transformer model)", "L (transformer, made for Ultra performance)", "J (transformer, a K variant)", "F (older CNN model, lighter)", "NVIDIA's own pick per quality" },
                    "Which DLSS model upscales the picture (LARP_DLSS_PRESET), read when the game starts. M, larp's default, is the newest transformer model and the sharpest at Performance. K is the first transformer model, which some find steadier on foliage and fine detail. L is meant for Ultra performance. F is the older, lighter CNN model. NVIDIA's own pick lets the driver choose per quality mode. Needs nvngx_dlss.dll 310.2 or newer for J to M; a preset the DLL lacks falls back to its default. Has no effect with FSR or the game's own upscaler."),
                new Opt("sharpening", "Sharpening", false, Menu,
                    new string[] { Menu, "off", "0.3", "0.5", "0.8" },
                    new string[] { MenuName, "Off", "Light (0.3)", "Medium (0.5)", "Strong (0.8)" },
                    "Sharpening of the upscaled picture (settings.ini upscaler_sharpening; F10 can change it while you play): FSR's own under FSR, NVIDIA Image Scaling's or AMD CAS's under DLSS (the next row), none with the game's own upscaler."),
                new Opt("sharpen_mode", "DLSS sharpener", false, "nis",
                    new string[] { "nis", "cas" },
                    new string[] { "NVIDIA Image Scaling (default)", "AMD FidelityFX CAS" },
                    "Which sharpener runs on DLSS's picture at the Sharpening row's strength (LARP_SHARPEN_MODE). Off while Sharpening is Off; FSR always uses its own."),
                new Opt("lumasharpen", "Luma sharpen", false, "off",
                    new string[] { "off", "0.4", "0.65", "1.0" },
                    new string[] { "Off (default)", "Light (0.4)", "Medium (0.65)", "Strong (1.0)" },
                    "Sharpening of the finished picture's brightness after the game's colour grading, before the HUD (LARP_LUMASHARPEN; its limit LARP_LUMASHARPEN_CLAMP, 0.035). Works with any upscaler."),
                new Opt("vibrance", "Vibrance", false, "off",
                    new string[] { "off", "0.15", "0.3", "0.5", "-0.3" },
                    new string[] { "Off (default)", "Light (0.15)", "Medium (0.3)", "Strong (0.5)", "Less colour (-0.3)" },
                    "More colour in dull colours than in vivid ones, after the game's colour grading, before the HUD (LARP_VIBRANCE). Greys stay grey."),
                new Opt("framegen", "Frame generation", false, Menu,
                    new string[] { Menu, "off", "dlss-2x", "dlss-3x", "dlss-4x", "fsr-2x", "skodar-2x", "skodar-3x", "skodar-4x" },
                    new string[] { MenuName, "Off", "DLSS, 2x (RTX 40 and 50)", "DLSS, 3x (RTX 50; RTX 40 with MFG on RTX 40)", "DLSS, 4x (RTX 50; RTX 40 with MFG on RTX 40)", "AMD FSR, 2x (any card)", "Skodar, 2x (RTX 40 and 50)", "Skodar, 3x (RTX 50)", "Skodar, 4x (RTX 50)" },
                    "Pictures generated between the game's frames (settings.ini frame_generation and frame_generator; F10 can change it while you play): smoother, not more responsive. Needs DLSS or FSR upscaling. DLSS frame generation goes through NVIDIA Streamline (the Streamline folder above, or a streamline folder beside larp.exe). On AMD and Intel cards the DLSS choices give FSR's. On an RTX 40 card, 3x and 4x need Advanced > MFG on RTX 40 turned on; without it they fall back to 2x. Skodar is DLSS frame generation through Streamline as the larp-framegen build drives it (Streamline's own swap chain and pacing); switching to or from it takes effect at the next start."),
                new Opt("fps", "Frame rate", false, "60",
                    new string[] { "30", "40", "60" },
                    new string[] { "30 fps (the game's own)", "40 fps", "60 fps (default)" },
                    "The frames a second the game aims for (settings.ini frame_rate; F10 can change it while you play): its frame interval and the least step of its game clock."),
                new Opt("textures", "Texture detail", false, Menu,
                    new string[] { Menu, "0", "1", "2" },
                    new string[] { MenuName, "Full", "1 level down (less card memory)", "2 levels down" },
                    "The levels below the game's choice every streamed texture is asked for (settings.ini texture_detail; F10 can change it while you play): for a card whose memory fills."),
                new Opt("first_person", "First-person view", false, Menu,
                    new string[] { Menu, "off", "on" },
                    new string[] { MenuName, "Off", "On" },
                    "The view from the character's eyes, on foot and driving (settings.ini first_person; F7 or F10 switches it while you play). Game build 1.0.2.1 only."),
                new Opt("vignette", "Vignette", false, "off",
                    new string[] { "on", "off" },
                    new string[] { "On (the game's)", "Off (default)" },
                    "The game's darkening toward the screen's edges (LARP_NO_VIGNETTE=1 turns it off). Nothing else in the picture changes."),
                new Opt("dof", "Depth of field", false, "on",
                    new string[] { "on", "off" },
                    new string[] { "On (the game's, default)", "Off (everything in focus)" },
                    "The blur of what is nearer or farther than the camera's focus, in play and in cutscenes (LARP_NO_DOF=1 turns it off: the circle of confusion each depth of field shader works out is made 0). Only those shaders are translated again; from Darner."),
                new Opt("aim_vignette", "Aim and speed vignette", false, "on",
                    new string[] { "on", "off" },
                    new string[] { "On (the game's, default)", "Off" },
                    "The black vignette (and the exposure's shift) while aiming or moving fast (LARP_NO_AIM_VIGNETTE=1 turns it off; game version 1.0.2.1 only, another is left as it is). After ZiZc3's VI-Patch, as Darner ports it."),
                new Opt("lens_flare", "Lens flare", false, "on",
                    new string[] { "on", "off" },
                    new string[] { "On (the game's, default)", "Off" },
                    "The lens flares from the sun and bright lights (LARP_NO_LENS_FLARE=1 applies the photo mode's no-flare setting every frame; game version 1.0.2.1 only). After ZiZc3's VI-Patch, as Darner ports it."),
                new Opt("screen_overlay", "Screen overlay", false, "on",
                    new string[] { "on", "off" },
                    new string[] { "On (the game's, default)", "Off" },
                    "The whole-screen texture the game's colour pass blends over the picture (LARP_NO_SCREEN_OVERLAY=1 leaves it out). From Darner."),
                new Opt("screen_gradient", "Dark edges", false, "on",
                    new string[] { "on", "off" },
                    new string[] { "On (the game's, default)", "Off" },
                    "The screen gradient that darkens the top and bottom of the picture, most at night (LARP_NO_SCREEN_GRADIENT=1 leaves it out, with its copy in the local exposure). After ZiZc3's VI-Patch \"No Dark Edges\", as Darner ports it."),
                new Opt("driving_camera", "Driving camera", false, "on",
                    new string[] { "on", "auto", "off" },
                    new string[] { "Recentres (the game's, default)", "Stays put 1.5 s after the mouse moves", "Never recentres" },
                    "Whether the camera swings back behind a vehicle you drive (LARP_VEHICLE_AUTO_CENTER; options.ini driving_camera). Stays put: the camera stays where the mouse left it for 1.5 s, then centres smoothly, as on PC; a pad alone recentres as the game does. Never: it stays wherever you put it. Game version 1.0.2.1 only. From Gimzzy-Larp, after gamingwithhomie's larp and Darner."),
                new Opt("pad_prompts", "Controller button prompts", false, "auto",
                    new string[] { "auto", "xbox", "playstation", "keys" },
                    new string[] { "Automatic (default)", "Xbox (A, B, X, Y)", "PlayStation (Cross, Circle, Square, Triangle)", "Keyboard keys" },
                    "What the game's button prompts show (LARP_PROMPTS). Xbox: always the Xbox buttons, also with mouse and keyboard on. PlayStation: always PlayStation symbols, for example for a PlayStation pad that Steam Input or DS4Windows shows as an Xbox pad. Keyboard keys: always your keys as key caps. Automatic: PlayStation symbols when a PlayStation pad (DualSense or DualShock 4) is connected when the game starts; otherwise the Controls tab's Button prompts decides (your keys by default while mouse and keyboard is on). The game picks its prompt pictures once, about 8 s after it starts."),
                new Opt("skip_movies", "Skip intro movies", false, "off",
                    new string[] { "off", "intro", "logos" },
                    new string[] { "Off (the game's, default)", "The intro (straight to the menu)", "The intro and the logos" },
                    "Skips the game's start-up movies (LARP_SKIP_INTRO=1 for the intro, LARP_SKIP_BINK=1 for the movies that do not loop before the menu: the logos and the intro). Only the start's movies are skipped: the menu, TVs and the movies in missions always play. By C-GDev, from gamingwithhomie's larp."),
                new Opt("weather_fix", "Weather fix", false, "off",
                    new string[] { "off", "classic" },
                    new string[] { "Off (the game's, default)", "Classic (all weather, no seasons)" },
                    "In this game version the weather gets stuck on the same sunny days. Classic brings back rain, storms and fog: the weather walks through every weather type over time instead of the stuck cycle (seasons and story chapters are not followed). Takes effect at the next start (LARP_WEATHER=classic). Game version 1.0.2.1 only. After ZiZc3's VI-Patch (Weather fix Classic)."),
                new Opt("pad_cursor", "Hide cursor on controller", false, "on",
                    new string[] { "on", "off" },
                    new string[] { "On (default)", "Off (the cursor always shows)" },
                    "In fullscreen, the mouse cursor hides as soon as a controller is used, and shows again when the mouse moves or a key is pressed (LARP_PAD_HIDES_CURSOR=0 turns it off). A window that does not cover the screen keeps its cursor."),
            });
            return list.ToArray();
        }

        // The Advanced tab: the start's own switches, most of them options.ini's (bin\launch.ps1 reads the same).
        public static Opt[] Advanced(Store s)
        {
            string budget = s.Get("stream_budget", "default");
            List<string> budgets = new List<string>(new string[] { "default", "4000", "6236", "8000" });
            List<string> budgetNames = new List<string>(new string[] { "The console's own (default)", "4000 MB", "6236 MB (a Series X's)", "8000 MB" });
            if (!budgets.Contains(budget)) { budgets.Add(budget); budgetNames.Add(budget + " MB (options.ini)"); }
            string card = s.Get("card_budget", "default");
            List<string> cards = new List<string>(new string[] { "default", "8192", "10240", "12288", "16384", "20480" });
            List<string> cardNames = new List<string>(new string[] { "The system's (default)", "8192 MB (12 GB cards)", "10240 MB (16 GB cards)", "12288 MB", "16384 MB (24-32 GB cards)", "20480 MB" });
            if (!cards.Contains(card)) { cards.Add(card); cardNames.Add(card + " MB (options.ini)"); }
            List<Opt> list = new List<Opt>(new Opt[] {
                new Opt("pipeline_preload", "Shader preload", false, "auto",
                    new string[] { "auto", "drawn", "all", "keep" },
                    new string[] { "Full after a driver update (default)", "Only what earlier runs drew", "Full at every start", "Full, kept in memory (10+ GB RAM)" },
                    "What the start builds before the game gets control (LARP_PIPELINE_PRELOAD; options.ini pipeline_preload). Full: every pipeline is built once at the start, so the NVIDIA driver compiles into its cache any it lacks and later runs do not stutter at a first draw; the black screen at the start lasts several minutes the first time. Full after a driver update: Play does that by itself at the first start and again whenever the graphics driver changes, as preload-shaders.cmd does; otherwise only what earlier runs drew. Kept in memory: no first draw waits at all, but it takes over 10 GB of RAM."),
                new Opt("precompile", "Precompile shaders", false, "auto",
                    new string[] { "auto", "off" },
                    new string[] { "Before play, when needed (default)", "Skip" },
                    "Before the game starts, larp.exe precompile translates the game's shaders and makes the pipelines earlier runs used, on every processor, its progress shown on the launcher's loading screen (Skip there ends it: the game then makes what is missing). It does so only when something changed (a new larp, other switches, new pipelines), and a run cut short goes on where it stopped. Skip: the game makes what is missing at its menu and while it plays."),
                new Opt("stream_budget", "Stream budget", false, "default", budgets.ToArray(), budgetNames.ToArray(),
                    "The game's budget for streamed textures and geometry in MB (larp run --stream-budget; options.ini stream_budget). Higher than the console's own works too, as 6236 (a Series X's) when playing as a Series S."),
                new Opt("card_budget", "Card memory budget", false, "default", cards.ToArray(), cardNames.ToArray(),
                    "How much of the graphics card's memory larp lets itself use, in MB (larp run --card-budget; options.ini card_budget). larp keeps streamed textures cached until the card is nearly full, and Windows counts that memory against its commit limit (RAM plus page file), so on a large card committed memory can climb by about 1 GB a minute until it hits the limit with RAM still free. A budget of about half to two thirds of the card's memory keeps it flat. Watch Committed in Task Manager > Performance > Memory to see whether this affects you. Default: the system's budget, close to the whole card."),
                new Opt("dlss_mfg_unlock", "MFG on RTX 40", false, "off",
                    new string[] { "off", "on" },
                    new string[] { "Off (default)", "On" },
                    "DLSS multi frame generation on RTX 40 cards (settings.ini dlss_mfg_unlock, read at the start; options.ini dlss_mfg_unlock): lets Frame generation offer 3x and 4x with DLSS. NVIDIA's model is changed in memory only; if its version does not match, nothing is changed and 2x stays. RTX 40 has no hardware frame pacing for more than 2x, so pacing and latency may be worse than at 2x."),
                new Opt("pipeline_wait", "Pipeline wait budget", false, "0",
                    new string[] { "0", "4", "8", "16" },
                    new string[] { "Off (0, default)", "4 ms", "8 ms", "16 ms" },
                    "How long a frame may wait for a shader pipeline still being built before that draw is skipped once (LARP_PIPELINE_WAIT_MS). Off: larp's normal handling (an ordinary draw is skipped while its pipeline is built; a lasting one waits). A budget can trade a brief missing object for fewer hitches while driving, or the reverse; try 8 if new areas stutter."),
                new Opt("tiled_shadows", "Tiled shadows", false, "default",
                    new string[] { "default", "pairs" },
                    new string[] { "larp's form (default)", "Bellic's lane pairs" },
                    "How seven of the game's tiled shadow shaders are translated for a 32-lane card (LARP_TILED_SHADOWS=pairs). Two forks disagree on which leaves 16 x 16 blocky tiles in shadows: try each in the same spot and keep the cleaner one. Changing it retranslates those shaders once at the next start."),
                new Opt("frame_pacing", "Frame pacing", false, "game",
                    new string[] { "game", "reflex" },
                    new string[] { "The game's frame-rate cap (default)", "Reflex frame limiter" },
                    "How the game's own frames are held to the frame-rate cap (LARP_REFLEX_LIMIT). Reflex frame limiter: NVIDIA's Reflex paces each frame's start to the cap (the Frame rate setting, also as F10 changes it), which is what NVIDIA asks for with frame generation: the generated frames between are shown more evenly, most of all at 3x and up on RTX 40 cards, whose pacing is done in software. NVIDIA cards. For the smoothest result keep the cap times the frame generation multiple under your display's refresh rate (on a 144 Hz G-Sync display: 30 fps x 4 or 40 fps x 3 = 120). The game's cap: as before."),
                new Opt("even_pacing", "Even frame starts", false, "off",
                    new string[] { "off", "on" },
                    new string[] { "Off (default)", "On" },
                    "With the game's frame-rate cap: a frame never starts sooner than one frame time after the last one, even to catch up after a late frame (LARP_EVEN_PACING). Without it a 45 ms frame at a 30 fps cap is followed by one only 14 ms later, which frame generation shows as a judder. Try it with frame generation at 3x and up. From Zelbrad/VIda-LARP, as larp-frontier ports it; not yet measured."),
                new Opt("record_side", "Recording threads", false, "auto",
                    new string[] { "auto", "priority", "off" },
                    new string[] { "Own fast cores (default)", "Fast cores and higher priority", "Off" },
                    "Where the game's render and recording threads (the ones that prepare each frame for the graphics card) run (LARP_RECORD_SIDE, from cnf-extras by MackarelGhost). Own fast cores: on a CPU with separate fast and slow cores (Intel 12th gen and newer, Core Ultra), these threads get fast cores of their own and the game's job workers spread over the rest; cnf-extras measured 31% fewer hitches and far fewer 30 ms+ spikes this way. On a CPU whose cores are all alike (most AMD Ryzen, older Intel) it changes nothing. Fast cores and higher priority: also raises those threads to the job workers' priority. That works on any CPU but was never measured: try it only if you see hitches, and switch back if it gets worse. Off: the game sets its own priorities and cores as before."),
                new Opt("ds_effects", "PS5 controller effects", false, "auto",
                    new string[] { "auto", "off" },
                    new string[] { "With a PS5 / PS4 pad (default)", "Off" },
                    "With a DualSense (or DualShock 4) connected, even after the game starts: the game's PS5 adaptive triggers, the light bar it sets (police lights and more), the R2 throttle notch in cars and the PS5 rumble (LARP_DS_TRIGGERS). Triggers are let go and motors stopped when the game ends. Off: none of them. Game version 1.0.2.1."),
                new Opt("ds_haptics", "PS5 controller haptics", false, "auto",
                    new string[] { "auto", "off" },
                    new string[] { "Over USB (default)", "Off" },
                    "A DualSense on a USB cable plays the game's PS5 haptics on its actuators (LARP_DS_HAPTICS); its speaker stays silent. Off: none. Game version 1.0.2.1."),
                new Opt("ds_lightbar", "PS5 light bar", false, "game",
                    new string[] { "game", "off", "red", "amber", "magenta", "white" },
                    new string[] { "As the game sets it (default)", "Off", "Red", "Amber", "Magenta", "White" },
                    "The DualSense light bar's colour (LARP_DS_LIGHTBAR): as the game sets it, off, or one fixed colour."),
                new Opt("priority", "Process priority", false, "normal",
                    new string[] { "normal", "above", "high" },
                    new string[] { "Normal", "Above normal", "High" },
                    "The priority Windows gives larp's process. Higher can steady frame times when other programs are busy."),
                new Opt("perf_log", "Timing reports", false, "off",
                    new string[] { "off", "on", "full" },
                    new string[] { "Off (default)", "On", "Full (also GPU times; a little slower)" },
                    "Timing reports in the log (where the frame time goes), for finding what holds the frame rate (LARP_LOG_DEBUG, and LARP_CARD_TIMES for Full; options.ini perf_log)."),
                new Opt("log", "Log", false, "info",
                    new string[] { "info", "warn" },
                    new string[] { "Full (for bug reports)", "Warnings only" },
                    "What a run writes to its log file (LARP_LOG). The last 8 logs are kept."),
            });
            // Only where larp would find the preview runtime and the 6.10 shaders (never in the tester package).
            if (PosFetch.Present(LarpExe()))
            {
                Opt fetch = new Opt("posfetch", "RT position fetch", false, "off",
                    new string[] { "off", "on" },
                    new string[] { "Off (default)", "On" },
                    "Ray tracing reads hit positions from the card's structures (LARP_RT_POSITION_FETCH=1): +~3 fps on RTX 50 (preview feature; dev only). Needs the Agility 1.722.0-preview runtime, the 6.10 replacement shaders and Windows Developer Mode.");
                fetch.Tip = "+~3 fps on RTX 50 (preview feature; dev only)";
                if (!PosFetch.DeveloperMode()) fetch.Disabled = "needs Windows Developer Mode";
                list.Add(fetch);
            }
            return list.ToArray();
        }

        // The upscaler the Low-end preset picks for this PC's card: DLSS on RTX cards, else FSR.
        public static string LowEndUpscaler()
        {
            double vram;
            string card = Machine.Card(out vram) ?? "";
            return card.IndexOf("RTX", StringComparison.OrdinalIgnoreCase) >= 0 ? "dlss" : "fsr";
        }

        // The Low-end preset: DLSS (RTX cards) or FSR at Performance, textures a level down, 30 fps, no frame
        // generation. Returns what it set, for the status line.
        public static string LowEnd(Store s)
        {
            string upscaler = LowEndUpscaler();
            s.Set("upscaler", upscaler);
            s.Set("upscaler_mode", "0.5");
            s.Set("textures", "1");
            s.Set("fps", "30");
            s.Set("framegen", "off");
            s.Save();
            return "Low-end settings: " + (upscaler == "dlss" ? "DLSS" : "FSR") + " Performance, textures 1 level down, 30 fps, no frame generation.";
        }

        // larp.exe beside this program, or in a bin folder beside it (null: none).
        public static string LarpExe()
        {
            string here = Path.GetDirectoryName(Application.ExecutablePath);
            foreach (string p in new string[] { Path.Combine(here, "larp.exe"), Path.Combine(here, Path.Combine("bin", "larp.exe")) })
                if (File.Exists(p)) return p;
            return null;
        }

        // Where a run works and keeps cache\ and data\ by default: the folder above larp.exe's bin folder, else
        // larp.exe's own folder.
        public static string Root(string larp)
        {
            string dir = Path.GetDirectoryName(larp);
            return string.Equals(Path.GetFileName(dir), "bin", StringComparison.OrdinalIgnoreCase) ? Path.GetDirectoryName(dir) : dir;
        }

        // A folder chosen in the launcher, if it is still there, else `otherwise`.
        public static string Folder(Store s, string key, string otherwise)
        {
            string dir = s.Get(key, "");
            return dir.Length > 0 && Directory.Exists(dir) ? dir : otherwise;
        }

        // The bindings.ini mouse and keys are read from: the file chosen in the launcher, else the package's (beside
        // options.ini, as launch.ps1 has it), also when it is not there yet (the Controls tab writes it).
        public static string BindingsPath(Store s, string larp)
        {
            string chosen = s.Get("bindings", "");
            if (chosen.Length > 0 && File.Exists(chosen)) return chosen;
            return Path.Combine(larp != null ? Root(larp) : Path.GetDirectoryName(Application.ExecutablePath), "bindings.ini");
        }

        // The package's game-dir.txt (configure.cmd writes it): the game's folder, for its scripts.
        public static string GameDirFile(string larp) { return Path.Combine(Root(larp), "game-dir.txt"); }

        // The game in game-dir.txt's folder (null: none there).
        public static string GameFromPackage(string larp)
        {
            try
            {
                string file = GameDirFile(larp);
                if (!File.Exists(file)) return null;
                string[] lines = File.ReadAllLines(file);
                if (lines.Length == 0) return null;
                string exe = Path.Combine(lines[0].Trim(), "game_scarlett_master.exe");
                return File.Exists(exe) ? exe : null;
            }
            catch (Exception) { return null; }
        }

        // The title's own five output sizes (16:9); the others are the display modes larp lists in place of one of
        // them, which it does only for the Series X console (apps\larp run.rs, display_mode).
        static readonly string[] TitleSizes = { "3840x2160", "2560x1440", "1920x1080", "1664x936", "1280x720" };

        // LARP_RESOLUTION for this start: the chosen size, or 2560x1440 for an ultrawide or 16:10 one with Series S.
        public static string Resolution(Store s)
        {
            string r = s.Get("resolution", "2560x1440");
            if (s.Get("console", "series-x") == "series-s" && Array.IndexOf(TitleSizes, r) < 0) return "2560x1440";
            return r;
        }

        // `preload`: LARP_PIPELINE_PRELOAD for this start (null: as set, "auto" being drawn).
        public static Dictionary<string, string> Environment_(Store s, string larp, string preload)
        {
            Dictionary<string, string> env = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);
            string root = Root(larp), bin = Path.GetDirectoryName(larp);
            env["LARP_CACHE_DIR"] = Folder(s, "cache_dir", Path.Combine(root, "cache"));
            env["LARP_DATA_DIR"] = Folder(s, "data_dir", Path.Combine(root, "data"));
            // NVIDIA's and AMD's runtime files, never shipped in the repository: in dlss\ and fsr\ beside larp.exe.
            if (Directory.Exists(Path.Combine(bin, "dlss"))) env["LARP_DLSS_PATH"] = Path.Combine(bin, "dlss");
            if (Directory.Exists(Path.Combine(bin, "fsr"))) env["LARP_FSR_PATH"] = Path.Combine(bin, "fsr");
            // DLSS frame generation always goes through Streamline here: larp looks in this folder, else in a
            // streamline folder beside larp.exe.
            string streamline = Folder(s, "streamline_dir", "");
            if (streamline.Length > 0) env["LARP_STREAMLINE_DIR"] = streamline;
            string bindings = BindingsPath(s, larp);
            if (s.Get("mnk", "on") == "on" && File.Exists(bindings)) env["LARP_MNK_BINDINGS"] = bindings;
            string mode = preload ?? s.Get("pipeline_preload", "auto");
            env["LARP_PIPELINE_PRELOAD"] = mode == "auto" ? "drawn" : mode;
            string owned = s.Get("owned", "").Trim();
            if (owned.Length > 0) env["LARP_OWNED"] = owned;
            string perf = s.Get("perf_log", "off");
            if (perf == "on" || perf == "full") env["LARP_LOG_DEBUG"] = "1";
            if (perf == "full") env["LARP_CARD_TIMES"] = "1";
            env["LARP_RESOLUTION"] = Resolution(s);
            // Upscaler, its quality and sharpening, frame generation, the frame rate, texture detail and MFG on RTX 40
            // go into the game's settings.ini at START (GameSettings.cs), not here: a variable would lock them in F10.
            if (s.Get("sharpen_mode", "nis") == "cas") env["LARP_SHARPEN_MODE"] = "cas";
            string preset = s.Get("dlss_preset", "default");
            if (preset != "default" && System.Text.RegularExpressions.Regex.IsMatch(preset, "^([a-o]|0)$")) env["LARP_DLSS_PRESET"] = preset.ToUpperInvariant();
            int waitMs;
            if (int.TryParse(s.Get("pipeline_wait", "0"), out waitMs) && waitMs > 0 && waitMs <= 100) env["LARP_PIPELINE_WAIT_MS"] = waitMs.ToString();
            if (s.Get("tiled_shadows", "default") == "pairs") env["LARP_TILED_SHADOWS"] = "pairs";
            string recordSide = s.Get("record_side", "auto");
            if (s.Get("frame_pacing", "game") == "reflex") env["LARP_REFLEX_LIMIT"] = "1";
            if (s.Get("even_pacing", "off") == "on") env["LARP_EVEN_PACING"] = "1";
            if (recordSide == "off") env["LARP_RECORD_SIDE"] = "0";
            else if (recordSide == "priority") env["LARP_RECORD_SIDE_PARTS"] = "priority,reserve";
            if (s.Get("ds_effects", "auto") == "off") env["LARP_DS_TRIGGERS"] = "0";
            if (s.Get("ds_haptics", "auto") == "off") env["LARP_DS_HAPTICS"] = "0";
            string light = s.Get("ds_lightbar", "game");
            if (Array.IndexOf(new string[] { "off", "red", "amber", "magenta", "white" }, light) >= 0) env["LARP_DS_LIGHTBAR"] = light;
            string v = s.Get("lumasharpen", "off");
            if (v != "off") env["LARP_LUMASHARPEN"] = v;
            v = s.Get("vibrance", "off");
            if (v != "off") env["LARP_VIBRANCE"] = v;
            if (s.Get("vignette", "off") == "off") env["LARP_NO_VIGNETTE"] = "1";
            if (s.Get("dof", "on") == "off") env["LARP_NO_DOF"] = "1";
            if (s.Get("aim_vignette", "on") == "off") env["LARP_NO_AIM_VIGNETTE"] = "1";
            if (s.Get("lens_flare", "on") == "off") env["LARP_NO_LENS_FLARE"] = "1";
            if (s.Get("screen_overlay", "on") == "off") env["LARP_NO_SCREEN_OVERLAY"] = "1";
            if (s.Get("screen_gradient", "on") == "off") env["LARP_NO_SCREEN_GRADIENT"] = "1";
            if (s.Get("pad_cursor", "on") == "off") env["LARP_PAD_HIDES_CURSOR"] = "0";
            v = s.Get("pad_prompts", "auto");
            if (v == "playstation" || v == "xbox" || v == "keys") env["LARP_PROMPTS"] = v;
            v = s.Get("skip_movies", "off");
            if (v == "intro") env["LARP_SKIP_INTRO"] = "1";
            else if (v == "logos") env["LARP_SKIP_BINK"] = "1";
            if (s.Get("weather_fix", "off") == "classic") env["LARP_WEATHER"] = "classic";
            v = s.Get("driving_camera", "on");
            if (v == "auto" || v == "off") env["LARP_VEHICLE_AUTO_CENTER"] = v;
            if (s.Get("posfetch", "off") == "on" && PosFetch.Present(larp) && PosFetch.DeveloperMode()) env["LARP_RT_POSITION_FETCH"] = "1";
            if (s.Get("log", "info") == "warn") env["LARP_LOG"] = "warn";
            foreach (string raw in s.Get("extra", "").Split('\n'))
            {
                string line = raw.Trim();
                int eq = line.IndexOf('=');
                if (eq <= 0 || line.StartsWith("#")) continue;
                string name = line.Substring(0, eq).Trim().ToUpperInvariant();
                if (!name.StartsWith("LARP_")) name = "LARP_" + name;
                env[name] = line.Substring(eq + 1).Trim();
            }
            return env;
        }
    }

    class MainForm : ScaledForm
    {
        readonly Store store = Store.Load();
        readonly string here = Path.GetDirectoryName(Application.ExecutablePath);
        readonly TextBox gameBox, cacheBox, dataBox, streamlineBox, bindingsBox, extraBox;
        readonly Label status;
        Button updates;
        readonly Button play;
        readonly OptionsPanel panel, advanced;
        readonly ControlsPage keysPage;
        readonly LoadingScreen loading;
        readonly System.Windows.Forms.Timer watch = new System.Windows.Forms.Timer();

        Process game;
        StreamWriter log;
        string logPath = "";
        IntPtr window = IntPtr.Zero;
        DateTime windowSeen;
        int placed;        // 0: not yet, 1: moved, 2: Alt+Enter given (or not wanted)
        bool quitting;     // closed while the game runs: end with it
        // This start builds every pipeline (LARP_PIPELINE_PRELOAD=all, by "Full after a driver update"): the driver
        // it was for, recorded once larp says every pipeline was made (a window closed during the black screen
        // ends with code 0 too, so the exit code does not tell).
        string preloadFor;
        volatile bool preloadReached;
        const string PreloadFinished = "pipelines: every queued one is made";
        // Started by the desktop shortcut (`--play`): no settings window, the game at once with the settings
        // saved here. The loading screen shows until the game's window does, the launcher then stays hidden and
        // ends with the game. When the start cannot go on, or the game fails, the launcher itself shows (Unquick).
        bool quick;

        public MainForm(bool fromShortcut)
        {
            Text = "Larp Swizz";
            FormBorderStyle = FormBorderStyle.FixedSingle;
            MaximizeBox = false;
            StartPosition = FormStartPosition.CenterScreen;
            BackColor = Theme.Back;
            AutoScaleMode = AutoScaleMode.None;
            // The sidebar (menu, tools, Play) at the left, the page in the middle, the help at the right.
            const int m = 20, sideW = 214, pad = 18, leftW = 536, gap = 14, helpW = 280, w = leftW - 2 * pad, top = 118;
            const int cx = m + sideW + gap, full = sideW + gap + leftW + gap + helpW;
            Theme.Header(this, m, 14, full, "Larp Swizz", "GTA VI on PC before GTA VI on PC?!");
            Button logs = SideTool("Logs");
            Button zipLogs = SideTool("Zip logs");
            zipLogs.Click += delegate { ZipLogs(); };
            logs.Click += delegate { Directory.CreateDirectory(Store.LogDir); Process.Start("explorer.exe", "\"" + Store.LogDir + "\""); };
            Button shortcut = SideTool("Desktop shortcut");
            Button heap = SideTool("Shader heap");
            Button lowEnd = SideTool("Low-end preset");
            Button precompile = SideTool("Precompile shaders");
            updates = SideTool("Updates");
            updates.Click += delegate { CheckUpdates(false); };
            precompile.Click += delegate
            {
                if (Confirm("Precompile shaders", "Precompile all of the game's shaders now?\n\n"
                        + "This translates the game's shaders and builds every pipeline earlier runs used, on every processor core. "
                        + "It can take several minutes or more, and the PC is busy meanwhile.\n\n"
                        + "You can stop it at any time: the next one goes on where this one stopped. "
                        + "With Precompile shaders at its default (GARAGE), START already does what is needed before each play.", "Precompile"))
                    Precompile(false, null);
            };
            // The package's options.ini and game-dir.txt (beside bin\): what its scripts read, read and kept here too.
            string larpExe = Settings.LarpExe();
            if (larpExe != null)
            {
                string root = Settings.Root(larpExe);
                PackageOptions.Load(store, root);
                if (!File.Exists(store.Get("game_exe", "")))
                {
                    string found = Settings.GameFromPackage(larpExe);
                    if (found != null) store.Set("game_exe", found);
                }
                store.Save();
                store.Saved += delegate { PackageOptions.Write(store, root); };
            }
            int pageTop = top;
            SideNav tabs = new SideNav(new string[] { "THE GAME", "CONTROLS", "GARAGE" });

            // ---- Game: folders and the picture ----
            Panel gamePage = Page();
            Section folders = new Section("Safehouse");
            gameBox = PathRow(folders, "Game", pad, 38, w, PickGame);
            cacheBox = PathRow(folders, "Cache folder", pad, 38 + 34, w, delegate { PickFolder("cache_dir", "A folder for larp's caches (translated shaders and pipelines: several GB). Cancel to go back to the default."); });
            dataBox = PathRow(folders, "Data folder", pad, 38 + 68, w, delegate { PickFolder("data_dir", "The folder of the game's saves and settings (the F10 menu's too). Cancel to go back to the default."); });
            streamlineBox = PathRow(folders, "Streamline folder", pad, 38 + 102, w, PickStreamline);
            folders.SetBounds(0, 0, leftW, 38 + 102 + 28 + 18);
            Section rows = new Section("Graphics");
            // F10's changes since the last start, before the lists show the launcher's choices.
            string larpAtOpen = Settings.LarpExe();
            if (larpAtOpen != null && GameSettings.Adopt(store, GameSettings.Read(GameSettings.PathFor(store, larpAtOpen)))) store.Save();
            panel = new OptionsPanel(store, w, Settings.Options());
            panel.Location = new Point(pad, 38);
            rows.Controls.Add(panel);
            rows.SetBounds(0, folders.Bottom + gap, leftW, 38 + panel.Height + 18);
            gamePage.Controls.AddRange(new Control[] { folders, rows });
            int pageH = rows.Bottom;

            // ---- Advanced: the start's own switches ----
            Panel advancedPage = Page();
            Section adv = new Section("Garage: tuning");
            advanced = new OptionsPanel(store, w, Settings.Advanced(store), panel.Help);
            advanced.Location = new Point(pad, 38);
            int y = 38 + advanced.Height + (OptionsPanel.RowPitch - 28);
            Label ownedLabel = Theme.Label("Owned add-ons", Theme.Body, Theme.Text);
            ownedLabel.Location = new Point(pad, y + 5);
            FieldBox ownedField = new FieldBox(false);
            ownedField.SetBounds(pad + OptionsPanel.LabelWidth, y, w - OptionsPanel.LabelWidth, 28);
            TextBox ownedBox = ownedField.Box;
            ownedBox.Text = store.Get("owned", "");
            ownedBox.Enter += delegate { panel.Help.Set("Owned add-ons", "Store ids of add-ons you own on your Xbox account, separated by commas, whose licences the game then sees as valid (LARP_OWNED; options.ini owned). 9PN4LLBR8RCH: the GTA VI Ultimate Edition Upgrade."); };
            ownedBox.Leave += delegate { store.Set("owned", ownedBox.Text.Replace(" ", "")); store.Save(); };
            y += OptionsPanel.RowPitch;
            Label extraLabel = Theme.Label("Further switches", Theme.Body, Theme.Text);
            extraLabel.Location = new Point(pad, y + 5);
            FieldBox extraField = new FieldBox(true);
            extraBox = extraField.Box;
            extraBox.ScrollBars = ScrollBars.Vertical;
            extraBox.Font = Theme.Mono;
            extraField.SetBounds(pad + OptionsPanel.LabelWidth, y, w - OptionsPanel.LabelWidth, 50);
            extraBox.Text = store.Get("extra", "").Replace("\n", "\r\n");
            extraBox.Enter += delegate { panel.Help.Set("Further switches", "One NAME=value a line, for example REFLEX=boost (LARP_ is put in front). They override the lists."); };
            extraBox.Leave += delegate { store.Set("extra", extraBox.Text.Replace("\r", "")); store.Save(); };
            y += 50 + 10;
            Label shareLabel = Theme.Label("Share settings", Theme.Body, Theme.Text);
            shareLabel.Location = new Point(pad, y + 5);
            Button exportButton = Theme.Button("Export...", false);
            exportButton.SetBounds(pad + OptionsPanel.LabelWidth, y, 110, 28);
            Button importButton = Theme.Button("Import...", false);
            importButton.SetBounds(pad + OptionsPanel.LabelWidth + 116, y, 110, 28);
            string shareAbout = "One file with your picture settings, keys and these options, to send to a friend or keep (" + Share.FileName
                + "). Nothing machine-specific goes in: no folders, monitor, resolution, memory budgets, owned add-ons or MFG on RTX 40. "
                + "In the game, F10 > Share exports and imports the same file beside settings.ini.";
            exportButton.Enter += delegate { panel.Help.Set("Share settings", shareAbout); };
            importButton.Enter += delegate { panel.Help.Set("Share settings", shareAbout); };
            exportButton.Click += delegate
            {
                panel.Help.Set("Share settings", shareAbout);
                using (SaveFileDialog d = new SaveFileDialog())
                {
                    d.Title = "Export settings";
                    d.FileName = Share.FileName;
                    d.Filter = "Settings (*.ini)|*.ini|All files (*.*)|*.*";
                    if (d.ShowDialog(this) != DialogResult.OK) return;
                    string larp = Settings.LarpExe();
                    status.Text = Share.Export(store, larp, Settings.BindingsPath(store, larp), d.FileName);
                }
            };
            importButton.Click += delegate
            {
                panel.Help.Set("Share settings", shareAbout);
                using (OpenFileDialog d = new OpenFileDialog())
                {
                    d.Title = "Import settings";
                    d.Filter = "Settings (*.ini)|*.ini|All files (*.*)|*.*";
                    if (d.ShowDialog(this) != DialogResult.OK) return;
                    if (!AskBox.Ask(this, "Import settings", "Take the settings in " + Path.GetFileName(d.FileName) + "?\n\n"
                            + "Your picture settings, keys and options change to the file's. Your bindings.ini is kept as bindings.ini.before-import.", "Import")) return;
                    string larp = Settings.LarpExe();
                    string bindings = Settings.BindingsPath(store, larp);
                    status.Text = Share.Import(store, larp, bindings, d.FileName);
                    panel.Fill();
                    advanced.Fill();
                    if (keysPage != null) keysPage.Load(bindings);
                }
            };
            adv.Controls.AddRange(new Control[] { advanced, ownedLabel, ownedField, extraLabel, extraField, shareLabel, exportButton, importButton });
            adv.SetBounds(0, 0, leftW, y + 28 + 18);
            advancedPage.Controls.Add(adv);
            pageH = Math.Max(pageH, adv.Bottom);

            // ---- Controls: bindings.ini ----
            Panel controlsPage = Page();
            Section keysSection = new Section("Controls");
            OptionsPanel mnk = new OptionsPanel(store, w - 2 * 90, new Opt[] {
                new Opt("mnk", "Mouse and keys", false, "on", new string[] { "on", "off" }, new string[] { "On (default)", "Off (a controller only)" },
                    "On: larp plays the game with the mouse and keyboard as a controller, as the rows below bind them (LARP_MNK_BINDINGS). Off: a controller only. A controller works with either.") }, panel.Help);
            mnk.Location = new Point(pad, 38);
            Button defaults = Theme.Button("Defaults", false);
            defaults.SetBounds(pad + w - 2 * 84 - 6, 38, 84, 28);
            Button open = Theme.Button("Open file", false);
            open.SetBounds(pad + w - 84, 38, 84, 28);
            bindingsBox = PathRow(keysSection, "File", pad, 38 + 34, w, PickBindings);
            keysPage = new ControlsPage(panel.Help, w);
            keysPage.ProblemLabel.SetBounds(pad, 38 + 68, w, 32);
            int keysTop = 38 + 68;
            Action placeKeys = delegate
            {
                int t = keysTop + (keysPage.ProblemLabel.Visible ? 36 : 0);
                keysPage.SetBounds(pad, t, w + 8, pageH - t - 12);
            };
            keysPage.ProblemLabel.VisibleChanged += delegate { placeKeys(); };
            placeKeys();
            keysPage.Said += delegate(string text) { status.Text = text; };
            defaults.Click += delegate
            {
                if (!AskBox.Ask(this, "Controls", "Put back the default keys and mouse settings?\n\n"
                        + "This rewrites " + keysPage.Path_ + " with the package's defaults. The keys you have now are not kept.", "Reset keys")) return;
                try { keysPage.Reset(); status.Text = "Back to stock: default keys written to " + keysPage.Path_ + "."; }
                catch (Exception e) { status.Text = "bindings.ini could not be written: " + e.Message; }
                ShowPaths();
            };
            open.Click += delegate
            {
                if (!File.Exists(keysPage.Path_)) { status.Text = "No bindings.ini yet: change a key, or press Defaults, to make it."; return; }
                try { Process.Start("notepad.exe", "\"" + keysPage.Path_ + "\""); } catch (Exception e) { status.Text = e.Message; }
            };
            keysSection.Controls.AddRange(new Control[] { mnk, defaults, open, keysPage.ProblemLabel, keysPage });
            keysSection.SetBounds(0, 0, leftW, pageH);
            controlsPage.Controls.Add(keysSection);

            Panel[] pages = { gamePage, controlsPage, advancedPage };
            string[][] about = {
                new string[] { "Welcome to Leonida", "Point it at your copy of the game and set up the picture. Select a setting to read what it does. Hit START: shaders get precompiled when needed, a full shader preload runs after a driver update, and you're in." },
                new string[] { "Your controls", "Bind it your way. Click a box, then press a key or click it with a mouse button; right-click clears it. Up to three keys an action, saved to bindings.ini straight away (larp reads it when the game starts)." },
                new string[] { "Garage", "Tune it up. The switches under the hood: most are options.ini's, which the package's .cmd scripts read too, so what you change here changes there." },
            };
            foreach (Panel p in pages) { p.SetBounds(cx, pageTop, leftW, pageH); p.Visible = false; }
            gamePage.Visible = true;
            tabs.Picked += delegate(int i)
            {
                for (int n = 0; n < pages.Length; n++) pages[n].Visible = n == i;
                panel.Help.Set(about[i][0], about[i][1]);
            };
            panel.Help.Place(cx + leftW + gap, top, helpW, pageH);
            panel.Help.Set(about[0][0], about[0][1]);

            // ---- the sidebar: the menu, the tools, and Play at its foot ----
            Section sidebar = new Section("");
            sidebar.SetBounds(m, top, sideW, pageH);
            tabs.SetBounds(12, 14, sideW - 24, 3 * SideNav.ItemHeight);
            Label toolsLabel = Theme.Label("CONTACTS", Theme.Caption, Theme.Accent2);
            toolsLabel.Location = new Point(26, tabs.Bottom + 22);
            int ty = toolsLabel.Bottom + 8;
            foreach (Button b in new Button[] { precompile, lowEnd, heap, shortcut, logs, zipLogs, updates })
            {
                b.SetBounds(12, ty, sideW - 24, 34);
                ty += 38;
            }
            play = Theme.Button("START", true);
            ((FlatButton)play).PlayMark = true;
            play.Font = Theme.Hero;
            play.SetBounds(12, pageH - 14 - 66, sideW - 24, 66);
            play.Click += delegate { Play(); };
            sidebar.Controls.AddRange(new Control[] { tabs, toolsLabel, precompile, lowEnd, heap, shortcut, logs, zipLogs, updates, play });
            zipLogs.Enter += delegate { panel.Help.Set("Zip logs", "Puts the latest game and launcher logs, options.ini, bindings.ini and the game's settings.ini into one zip in the logs folder, with your Windows user name, PC name and profile folder taken out, ready to send with a bug report. Your saves are not included."); };
            y = pageTop + pageH + 10;
            Button quit = Theme.Button("Close", ButtonKind.Ghost);
            quit.SetBounds(m + full - 80, y + 4, 80, 32);
            quit.Click += delegate { Close(); };
            status = new Label();
            status.Font = Theme.Small; status.ForeColor = Theme.Accent2; status.UseMnemonic = false;
            status.TextAlign = ContentAlignment.MiddleLeft; status.AutoEllipsis = true;
            status.SetBounds(m + 6, y, quit.Left - 12 - m, 40);
            ToolTip whole = new ToolTip();
            status.TextChanged += delegate { whole.SetToolTip(status, status.Text); };
            shortcut.Click += delegate { status.Text = MakeShortcut(DesktopShortcut) ? "Shortcut dropped on the desktop: it starts the game straight away with the settings saved here. Respect +" : "WASTED: the shortcut could not be made."; };
            shortcut.Enter += delegate { panel.Help.Set("Desktop shortcut", "Puts a shortcut on the desktop that starts the game straight away, without this window: it precompiles shaders when needed (on the loading screen) and then plays, with the settings saved here at that moment. Change a setting here later and the shortcut uses it. To open this launcher instead, run larpswizz.exe itself, or hold Shift while opening the shortcut."); };
            heap.Click += delegate { ShaderHeap(); };
            lowEnd.Click += delegate
            {
                if (!Confirm("Low-end preset", "Switch to the low-end settings?\n\nThis replaces five of your settings:\n\n"
                        + "    Upscaler:  " + (Settings.LowEndUpscaler() == "dlss" ? "NVIDIA DLSS" : "AMD FSR") + "\n"
                        + "    Upscaler quality:  Performance (50%)\n"
                        + "    Texture detail:  1 level down\n"
                        + "    Frame rate:  30 fps\n"
                        + "    Frame generation:  Off\n\n"
                        + "What they are now is not kept: to go back, set each again in the lists.", "Apply preset"))
                    return;
                status.Text = Settings.LowEnd(store);
                panel.Fill();
                advanced.Fill();
            };
            lowEnd.Enter += delegate { panel.Help.Set("Low-end", "For a PC with 16 GB of RAM, a card with 8 GB or a 6-core processor: sets DLSS (RTX cards) or FSR at Performance, textures one level down, 30 fps and no frame generation. Each can be changed again in the lists."); };
            heap.Enter += delegate { panel.Help.Set("Shader heap", "NVIDIA cards: larp puts the driver's larger shader heap into its driver profile at every start, but writing the profile needs administrator rights once. This runs larp.exe nvprofile, and asks for those rights only if it needs them."); };
            updates.Enter += delegate { panel.Help.Set("Updates", "Checks the update link in update-url.txt for a new version of this package (larp and this launcher). An update is checked against the publisher's signature and hash before anything is written. Your saves, shader cache, logs, options.ini, bindings.ini and anything you added yourself are kept. The files it replaces are kept in update-backup."); };
            Controls.AddRange(new Control[] { sidebar, gamePage, controlsPage, advancedPage, panel.Help, status, quit });
            // Over all of it while larp precompiles (ShowLoading): its Skip ends larp, and what follows goes on.
            loading = new LoadingScreen();
            loading.Skipped += delegate
            {
                if (precompiling == null) return;
                skipping = true;
                try { precompiling.Kill(); } catch (Exception) { }
            };
            Controls.Add(loading);
            ClientSize = new Size(full + 2 * m, y + 40 + 14);
            // Taller than the screen holds (a 1080p screen with its taskbar): the window scrolls.
            int room = Screen.PrimaryScreen.WorkingArea.Height - (Height - ClientSize.Height);
            if (ClientSize.Height > room)
            {
                AutoScroll = true;
                ClientSize = new Size(ClientSize.Width + SystemInformation.VerticalScrollBarWidth, room);
            }
            AcceptButton = play;
            ActiveControl = play;
            watch.Interval = 250;
            watch.Tick += delegate { Watch(); };
            FormClosing += delegate(object sender, FormClosingEventArgs e)
            {
                store.Set("extra", extraBox.Text.Replace("\r", ""));
                store.Save();
                // larp writes to this launcher's pipe: the launcher stays (hidden) until the game ends.
                if (game != null) { e.Cancel = true; quitting = true; Hide(); }
                // A precompile has no window of its own any more: it ends with the launcher (the next one goes on).
                else if (precompiling != null)
                {
                    leaving = true;
                    try { precompiling.Kill(); } catch (Exception) { }
                }
            };
            ShowPaths();
            LoadKeys();
            // The shortcut's start, where there is something to start: the loading screen from the first frame.
            quick = fromShortcut && Settings.LarpExe() != null && File.Exists(store.Get("game_exe", ""));
            if (quick) ShowLoading("Starting the game", null);
            Shown += delegate
            {
                if (Settings.LarpExe() == null) status.Text = "BUSTED: larp.exe is not beside this launcher (nor in a bin folder beside it).";
                else if (!File.Exists(store.Get("game_exe", ""))) PickGame();
                string set = Recommended.ApplyIfNew(store);
                if (set != null) panel.Fill();
                string warning = Machine.Warning();
                if (status.Text.Length == 0) status.Text = set != null && warning.Length > 0 ? set + " " + warning : set ?? warning;
                if (quick)
                {
                    loading.Bounds = ClientRectangle;
                    Play();
                }
                else CheckUpdates(true);
            };
        }

        // The shortcut's start cannot go on (or the game failed): the launcher itself, with why on its status line.
        void Unquick()
        {
            if (!quick) return;
            quick = false;
            HideLoading();
            if (!Visible) Show();
        }

        // Asked before what takes long or replaces settings: true when the button reading `yes` was pressed.
        // Cancel is the button Enter presses.
        bool Confirm(string title, string question, string yes)
        {
            return AskBox.Ask(this, title, question, yes);
        }

        TextBox PathRow(Control host, string label, int x, int y, int w, Action pick)
        {
            Label l = Theme.Label(label, Theme.Body, Theme.Text);
            l.Location = new Point(x, y + 5);
            FieldBox field = new FieldBox(false);
            field.Box.ReadOnly = true;
            field.SetBounds(x + OptionsPanel.LabelWidth, y, w - OptionsPanel.LabelWidth - 92, 28);
            Button b = Theme.Button("Change...", false);
            b.SetBounds(x + w - 84, y, 84, 28);
            b.Click += delegate { pick(); };
            host.Controls.AddRange(new Control[] { l, field, b });
            return field.Box;
        }

        void ShowPaths()
        {
            string larp = Settings.LarpExe();
            string root = larp != null ? Settings.Root(larp) : here;
            string exe = store.Get("game_exe", "");
            PathText.Show(gameBox, exe.Length > 0 ? exe : "(not set)");
            PathText.Show(cacheBox, Settings.Folder(store, "cache_dir", "(default: " + Path.Combine(root, "cache") + ")"));
            PathText.Show(dataBox, Settings.Folder(store, "data_dir", "(default: " + Path.Combine(root, "data") + ")"));
            PathText.Show(streamlineBox, Settings.Folder(store, "streamline_dir", "(default: beside larp.exe)"));
            string bindings = Settings.BindingsPath(store, larp);
            PathText.Show(bindingsBox, bindings, File.Exists(bindings) ? "" : " (made at START)");
        }

        // A tab's page: the window's colour, the cards on it.
        static Panel Page()
        {
            Panel p = new Panel();
            p.BackColor = Theme.Back;
            return p;
        }

        // A tool in the sidebar: a ghost pill, its text at the left.
        static Button SideTool(string text)
        {
            Button b = Theme.Button(text, ButtonKind.Ghost);
            ((FlatButton)b).LeftText = true;
            return b;
        }

        void LoadKeys()
        {
            keysPage.Load(Settings.BindingsPath(store, Settings.LarpExe()));
        }

        // The game's executable itself (larp is given the file: game.exe or game_scarlett_master.exe).
        void PickGame()
        {
            using (OpenFileDialog d = new OpenFileDialog())
            {
                d.Title = "Your own copy of the game: its .exe";
                d.Filter = "Programs (*.exe)|*.exe";
                string now = store.Get("game_exe", "");
                if (now.Length > 0 && Directory.Exists(Path.GetDirectoryName(now))) d.InitialDirectory = Path.GetDirectoryName(now);
                if (d.ShowDialog(this) != DialogResult.OK) return;
                store.Set("game_exe", d.FileName);
                store.Save();
                // The package's scripts find the game by its folder (game-dir.txt): kept the same.
                string larp = Settings.LarpExe();
                if (larp != null && string.Equals(Path.GetFileName(d.FileName), "game_scarlett_master.exe", StringComparison.OrdinalIgnoreCase)
                    && (File.Exists(Settings.GameDirFile(larp)) || File.Exists(Path.Combine(Path.GetDirectoryName(larp), "launch.ps1"))))
                {
                    // With a BOM, as configure.ps1 writes it: Windows PowerShell reads a file without one as ANSI.
                    try { File.WriteAllText(Settings.GameDirFile(larp), Path.GetDirectoryName(d.FileName) + "\r\n", new UTF8Encoding(true)); }
                    catch (Exception) { }
                }
                ShowPaths();
            }
        }

        // Cancel: back to the default.
        void PickFolder(string key, string about)
        {
            using (FolderBrowserDialog d = new FolderBrowserDialog())
            {
                d.Description = about;
                d.ShowNewFolderButton = true;
                store.Set(key, d.ShowDialog(this) == DialogResult.OK ? Path.GetFullPath(d.SelectedPath) : "");
                store.Save();
                ShowPaths();
            }
        }

        // The folder of sl.interposer.dll: the folder given, or below it (an SDK's bin\x64).
        static string InterposerFolder(string folder, int depth)
        {
            try
            {
                if (File.Exists(Path.Combine(folder, "sl.interposer.dll"))) return folder;
                if (depth == 0) return null;
                foreach (string sub in Directory.GetDirectories(folder))
                {
                    string name = Path.GetFileName(sub).ToLowerInvariant();
                    if (name == "development" || name == "arm64" || name == "x86") continue;   // unsigned or other builds
                    string found = InterposerFolder(sub, depth - 1);
                    if (found != null) return found;
                }
            }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
            return null;
        }

        // Cancel: larp's own place (a streamline folder beside larp.exe).
        void PickStreamline()
        {
            using (FolderBrowserDialog d = new FolderBrowserDialog())
            {
                d.Description = "The folder of NVIDIA's Streamline SDK (its bin\\x64 holds sl.interposer.dll), for DLSS frame generation. Cancel for larp's default: a streamline folder beside larp.exe.";
                d.ShowNewFolderButton = false;
                string found = "";
                if (d.ShowDialog(this) == DialogResult.OK)
                {
                    found = InterposerFolder(d.SelectedPath, 3);
                    if (found == null)
                    {
                        AskBox.Tell(this, "Streamline folder", "No sl.interposer.dll in that folder or below it.");
                        return;
                    }
                }
                store.Set("streamline_dir", found);
                store.Save();
                ShowPaths();
            }
        }

        // Another bindings.ini than the package's. Cancel: back to the package's.
        void PickBindings()
        {
            using (OpenFileDialog d = new OpenFileDialog())
            {
                d.Title = "A mouse and keyboard bindings file (bindings.ini). Cancel: the package's own.";
                d.Filter = "Bindings (*.ini)|*.ini|All files (*.*)|*.*";
                store.Set("bindings", d.ShowDialog(this) == DialogResult.OK ? d.FileName : "");
                store.Save();
                ShowPaths();
                LoadKeys();
            }
        }

        static string DesktopShortcut
        {
            get { return Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "larpswizz.lnk"); }
        }

        // A shortcut at `path` that starts the game at once (`--play`, MainForm's quick start).
        bool MakeShortcut(string path)
        {
            try
            {
                IShellLinkW link = (IShellLinkW)new ShellLinkObject();
                link.SetPath(Application.ExecutablePath);
                link.SetArguments("--play");
                link.SetWorkingDirectory(here);
                link.SetDescription("Play with Larp Swizz's saved settings (hold Shift for the launcher)");
                ((System.Runtime.InteropServices.ComTypes.IPersistFile)link).Save(path, false);
                return true;
            }
            catch (Exception) { return false; }
        }

        // `larp zip-logs`: the logs in one zip with the user's names taken out; its path is the last line it prints.
        void ZipLogs()
        {
            string larp = Settings.LarpExe();
            if (larp == null) { status.Text = "Zip logs: larp.exe is not beside this launcher."; return; }
            try
            {
                ProcessStartInfo i = new ProcessStartInfo(larp, "zip-logs");
                i.UseShellExecute = false; i.CreateNoWindow = true; i.RedirectStandardOutput = true;
                i.WorkingDirectory = Settings.Root(larp);
                string last = "";
                using (Process p = Process.Start(i))
                {
                    string line;
                    while ((line = p.StandardOutput.ReadLine()) != null) if (line.Trim().Length > 0) last = line.Trim();
                    p.WaitForExit(30000);
                    if (p.ExitCode != 0 || !File.Exists(last)) { status.Text = "Zip logs: not made (" + last + ")."; return; }
                }
                status.Text = "Logs zipped (your names taken out): " + last;
                Process.Start("explorer.exe", "/select,\"" + last + "\"");
            }
            catch (Exception e) { status.Text = "Zip logs: " + e.Message; }
        }

        // ---- updates (Updater.cs) ----

        bool updating;

        // Asks the update link for a newer package. `quiet` (at the start): only a found update is said, on the
        // status line and the Updates button; otherwise every outcome is said and a found one offered.
        void CheckUpdates(bool quiet)
        {
            if (updating) return;
            string larp = Settings.LarpExe();
            if (larp == null) { if (!quiet) status.Text = "Updates: larp.exe is not beside this launcher."; return; }
            string root = Settings.Root(larp);
            string url = Updater.FeedUrl(root);
            if (url == null)
            {
                if (!quiet) AskBox.Tell(this, "Updates", "No update link is set for this package (" + Updater.UrlFile + " beside options.ini).");
                return;
            }
            Version have = Updater.Installed(root);
            if (!quiet) status.Text = "Updates: checking...";
            System.Threading.Thread t = new System.Threading.Thread(delegate()
            {
                UpdateInfo u = null; string error = null;
                try { u = Updater.Fetch(url); }
                catch (Exception e) { error = e.Message; }
                try
                {
                    BeginInvoke((Action)delegate
                    {
                        if (error != null)
                        {
                            if (!quiet) { status.Text = "Updates: could not check (" + error + ")."; AskBox.Tell(this, "Updates", "Could not check for updates:\n\n" + error); }
                            return;
                        }
                        if (u.Version <= have)
                        {
                            if (!quiet) { status.Text = "Updates: you have the latest (" + have + ")."; AskBox.Tell(this, "Updates", "You have the latest version (" + have + ")."); }
                            return;
                        }
                        updates.Text = "Update ready!";
                        status.Text = "Update " + u.Version + " is ready: press Update ready! in the sidebar.";
                        if (quiet) return;
                        string notes = u.Notes.Length > 0 ? "\n\nWhat's new:\n" + u.Notes : "";
                        if (Confirm("Update", "Version " + u.Version + " is ready (you have " + (have.Major == 0 ? "an older one" : have.ToString()) + "). "
                                + "Download " + (u.Size / (1024 * 1024)) + " MB and install it now?" + notes + "\n\n"
                                + "Your saves, shader cache, settings and keybinds are kept. The launcher restarts when it is done.", "Install"))
                            InstallUpdate(root, u);
                    });
                }
                catch (InvalidOperationException) { }    // the window closed meanwhile
            });
            t.IsBackground = true;
            t.Start();
        }

        void InstallUpdate(string root, UpdateInfo u)
        {
            if (game != null || precompiling != null || Updater.GameRunning())
            {
                AskBox.Tell(this, "Update", "Close the game (and let any precompile finish) first, then press the button again.");
                return;
            }
            updating = true;
            play.Enabled = updates.Enabled = false;
            string zip = Path.Combine(Path.GetTempPath(), "larpswizz-update", "package-" + u.Version + ".zip");
            string launcher = Application.ExecutablePath;
            System.Threading.Thread t = new System.Threading.Thread(delegate()
            {
                string error = null, next = null;
                try
                {
                    Updater.Download(u, zip, pct => BeginInvoke((Action)delegate { status.Text = "Update " + u.Version + ": downloading " + pct + "%"; }));
                    next = Updater.Install(root, zip, launcher, u.Version, pct => BeginInvoke((Action)delegate { status.Text = "Update " + u.Version + ": installing " + pct + "%"; }));
                }
                catch (Exception e) { error = e.Message; }
                try { File.Delete(zip); } catch (Exception) { }
                BeginInvoke((Action)delegate
                {
                    updating = false;
                    play.Enabled = updates.Enabled = true;
                    if (error != null)
                    {
                        status.Text = "Update failed: " + error;
                        AskBox.Tell(this, "Update", "The update was not installed; nothing was changed.\n\n" + error);
                        return;
                    }
                    status.Text = "MISSION PASSED: updated to " + u.Version + ".";
                    store.Save();
                    string start = next ?? launcher;
                    try
                    {
                        Process.Start(new ProcessStartInfo(start, "--updated") { WorkingDirectory = Path.GetDirectoryName(start) });
                        Close();
                    }
                    catch (Exception)
                    {
                        AskBox.Tell(this, "Update", "Updated to " + u.Version + ". Start larpswizz.exe again to use the new launcher.");
                    }
                });
            });
            t.IsBackground = true;
            t.Start();
        }

        // `larp nvprofile`: exit 0 set, 1 failed, 2 needs administrator rights, 3 nothing to do here.
        void ShaderHeap()
        {
            string larp = Settings.LarpExe();
            if (larp == null) { status.Text = "BUSTED: larp.exe is not beside this launcher."; return; }
            int code = RunNvprofile(larp, false);
            // 2: needs administrator rights. 1 (or -1, it did not run or finish): some drivers refuse a user's
            // write with another status than "needs administrator", so the elevated try is offered for it too.
            if (code == 2 || code == 1 || code == -1)
            {
                string why = code == 2 ? "needs administrator rights once" : "could not be written as you (code " + code + "); it may need administrator rights";
                if (!AskBox.Ask(this, "Shader heap", "Writing larp's NVIDIA driver profile (the larger shader heap) " + why + ".\n\nWindows will ask for them. Go on?", "Go on"))
                {
                    status.Text = "Shader heap: not set (administrator rights declined).";
                    return;
                }
                code = RunNvprofile(larp, true);
            }
            string said = code == 0 ? "The shader heap is set in larp's NVIDIA driver profile. It applies from the next start of the game."
                : code == 3 ? "Nothing to do here: this PC has no NVIDIA driver settings (not an NVIDIA card)."
                : code == -1 ? "Not set: the administrator prompt was cancelled, or larp.exe did not finish."
                : "Not set (code " + code + "). Set it by hand with NVIDIA Profile Inspector: larp.exe's profile, setting 0x001ABC0F, add 0x40000000.";
            if (code == 0 || code == 3) store.Set("heap_checked", "1");
            store.Save();
            status.Text = "Shader heap: " + said;
            AskBox.Tell(this, "Shader heap", said);
        }

        // Once per PC, at the first Play: larp's NVIDIA profile (the larger shader heap) is set without asking
        // where it can be; where it needs administrator rights the player is asked once (a 3090 without it lost
        // its device, 2026-12-06). Nothing on other cards (exit 3).
        void HeapOnce()
        {
            if (store.Get("heap_checked", "") == "1") return;
            string larp = Settings.LarpExe();
            if (larp == null) return;
            int code = RunNvprofile(larp, false);
            if ((code == 2 || code == 1) && AskBox.Ask(this, "Shader heap", "larp works best on NVIDIA cards with its driver profile (a larger shader heap).\n\n" +
                    "Setting it needs administrator rights once; Windows will ask. Set it now?", "Set it now"))
                code = RunNvprofile(larp, true);
            if (code == 0 || code == 3 || code == 2 || code == 1) { store.Set("heap_checked", "1"); store.Save(); }
        }

        static int RunNvprofile(string larp, bool elevated)
        {
            try
            {
                ProcessStartInfo i = new ProcessStartInfo(larp, "nvprofile");
                i.UseShellExecute = elevated; i.CreateNoWindow = true; i.WindowStyle = ProcessWindowStyle.Hidden;
                if (elevated) i.Verb = "runas";
                using (Process p = Process.Start(i)) { p.WaitForExit(60000); return p.HasExited ? p.ExitCode : -1; }
            }
            catch (System.ComponentModel.Win32Exception) { return -1; }
        }

        // ---- precompiling ----

        Process precompiling;
        bool skipping;     // Skip was pressed on the loading screen: larp is ended, what follows goes on
        bool leaving;      // the window is closing: larp is ended, nothing follows

        // The loading screen over the whole window; what is under it takes no keys meanwhile.
        void ShowLoading(string first, string skipText)
        {
            foreach (Control c in Controls) if (c != loading) c.Enabled = false;
            loading.Bounds = ClientRectangle;
            loading.Begin(first, skipText);
        }

        void HideLoading()
        {
            loading.End();
            foreach (Control c in Controls) if (c != loading) c.Enabled = true;
        }

        // `larp precompile` with the game's switches, without a console window: its progress bar (its error
        // stream) is read here and shown on the loading screen, and what it says is kept in logs\precompile.log.
        // Then `then` (null: nothing). With `ifNeeded` it returns at once when nothing changed since the last one.
        void Precompile(bool ifNeeded, Action then)
        {
            if (game != null || precompiling != null) return;
            store.Set("extra", extraBox.Text.Replace("\r", ""));
            store.Save();
            string larp = Settings.LarpExe();
            if (larp == null) { status.Text = "BUSTED: larp.exe is not beside this launcher (nor in a bin folder beside it)."; Unquick(); return; }
            string exe = store.Get("game_exe", "");
            Dictionary<string, string> env = Settings.Environment_(store, larp, null);
            StringBuilder args = new StringBuilder("precompile");
            if (ifNeeded) args.Append(" --if-needed");
            // The game's own shaders: read here and translated, nothing of them leaves this PC.
            if (File.Exists(exe))
                foreach (string name in new string[] { "shaders.rpf", Path.GetFileName(exe), "XboxBvhBuilder.dll", "amd_fidelityfx_upscaler_xbox.dll" })
                {
                    string f = Path.Combine(Path.GetDirectoryName(exe), name);
                    if (File.Exists(f)) args.Append(" \"").Append(f).Append("\"");
                }
            StreamWriter told = null;
            try
            {
                Directory.CreateDirectory(env["LARP_CACHE_DIR"]);
                Directory.CreateDirectory(Store.LogDir);
                ProcessStartInfo i = new ProcessStartInfo(larp, args.ToString());
                i.UseShellExecute = false; i.CreateNoWindow = true;
                i.RedirectStandardOutput = true; i.RedirectStandardError = true;
                i.StandardOutputEncoding = Encoding.UTF8; i.StandardErrorEncoding = Encoding.UTF8;
                i.WorkingDirectory = Settings.Root(larp);
                List<string> inherited = new List<string>();
                foreach (System.Collections.DictionaryEntry e in i.EnvironmentVariables)
                    if (e.Key.ToString().StartsWith("LARP_", StringComparison.OrdinalIgnoreCase)) inherited.Add(e.Key.ToString());
                foreach (string k in inherited) i.EnvironmentVariables.Remove(k);
                foreach (KeyValuePair<string, string> p in env) i.EnvironmentVariables[p.Key] = p.Value;
                Process p2 = new Process();
                p2.StartInfo = i;
                p2.EnableRaisingEvents = true;
                told = new StreamWriter(Path.Combine(Store.LogDir, "precompile.log"), false, new UTF8Encoding(false));
                told.AutoFlush = true;
                told.WriteLine("> larp.exe " + args);
                StreamWriter kept = told;
                // One line of larp's, from either stream, on that stream's thread: kept, and shown.
                Action<string> said = delegate(string line)
                {
                    line = line.Trim();
                    if (line.Length == 0) return;
                    PrecompileProgress bar = PrecompileProgress.Parse(line);
                    // Of the bar's readings (two a second) only each part's last is kept.
                    if (bar == null || bar.Done >= bar.Total)
                        lock (kept) { try { kept.WriteLine(line); } catch (ObjectDisposedException) { } }
                    try
                    {
                        BeginInvoke((MethodInvoker)delegate
                        {
                            if (precompiling != p2) return;
                            if (bar != null) loading.Progress(bar); else loading.Said(line);
                        });
                    }
                    catch (InvalidOperationException) { }
                };
                // larp ends each reading of its bar with a carriage return, not a line end: its error stream is
                // read by the character. A reading is shown as soon as it is whole (it ends in three spaces).
                Thread reader = new Thread(delegate()
                {
                    try
                    {
                        StringBuilder part = new StringBuilder();
                        char[] buffer = new char[512];
                        int n;
                        while ((n = p2.StandardError.Read(buffer, 0, buffer.Length)) > 0)
                        {
                            for (int k = 0; k < n; k++)
                            {
                                if (buffer[k] != '\r' && buffer[k] != '\n') { part.Append(buffer[k]); continue; }
                                if (part.Length > 0) said(part.ToString());
                                part.Length = 0;
                            }
                            string now = part.ToString();
                            if (now.EndsWith("   ", StringComparison.Ordinal) && PrecompileProgress.Parse(now) != null)
                            {
                                said(now);
                                part.Length = 0;
                            }
                        }
                        if (part.Length > 0) said(part.ToString());
                    }
                    catch (IOException) { }
                    catch (ObjectDisposedException) { }
                    catch (InvalidOperationException) { }
                });
                reader.IsBackground = true;
                p2.OutputDataReceived += delegate(object sender, DataReceivedEventArgs e) { if (e.Data != null) said(e.Data); };
                p2.Exited += delegate
                {
                    try
                    {
                        BeginInvoke((MethodInvoker)delegate
                        {
                            int code = -1;
                            try { code = p2.ExitCode; } catch (InvalidOperationException) { }
                            reader.Join(500);
                            lock (kept) { kept.Dispose(); }
                            p2.Dispose();
                            precompiling = null;
                            bool skipped = skipping;
                            skipping = false;
                            if (leaving) return;
                            // The shortcut's start goes straight on to the game: the loading screen stays.
                            if (quick && then != null) ShowLoading("Starting the game", null); else HideLoading();
                            play.Enabled = true;
                            status.Text = skipped ? (then != null ? "Precompile skipped: the game makes what is missing at its menu and while it plays."
                                    : "Precompile stopped: the next one goes on where this one stopped.")
                                : code == 0 ? "MISSION PASSED. Shaders precompiled."
                                : "Precompile ended with code " + code + " (the game makes what is missing itself). Log: precompile.log";
                            if (then != null) then();
                        });
                    }
                    catch (InvalidOperationException) { }
                };
                p2.Start();
                precompiling = p2;
                p2.BeginOutputReadLine();
                reader.Start();
                play.Enabled = false;
                status.Text = "LOADING... Precompiling shaders.";
                ShowLoading(ifNeeded ? "Checking what changed since last time" : "Getting ready", then != null ? "SKIP" : "STOP");
            }
            catch (Exception e)
            {
                if (told != null) told.Dispose();
                status.Text = "WASTED: larp precompile could not be started: " + e.Message;
                if (then != null) then();
            }
        }

        // ---- starting ----

        // One click: the shader heap (once), the precompile when something changed, then the game, with a full
        // pipeline preload in the same start when one is due.
        void Play()
        {
            if (game != null || precompiling != null) return;
            EnsureBindings();
            HeapOnce();
            if (store.Get("precompile", "auto") == "auto" && File.Exists(store.Get("game_exe", ""))) Precompile(true, Launch);
            else Launch();
        }

        // With mouse and keys on and no bindings.ini yet, the keys the Controls page shows are written, so the game
        // plays with them (without the file larp falls back to its fixed keyboard table, which is not those keys).
        void EnsureBindings()
        {
            if (store.Get("mnk", "on") != "on") return;
            string path = Settings.BindingsPath(store, Settings.LarpExe());
            if (File.Exists(path)) return;
            try
            {
                BindingsFile.Defaults(path).Save();
                LoadKeys();
                ShowPaths();
            }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
        }

        // LARP_PIPELINE_PRELOAD for this start: with "Full after a driver update", all at the first start and after
        // the card or its driver changed (as preload-shaders.cmd, by hand, did), else drawn.
        string PreloadMode(out bool due)
        {
            string mode = store.Get("pipeline_preload", "auto");
            due = mode == "auto" && store.Get("preload_done", "") != Machine.DriverSignature();
            return due ? "all" : mode == "auto" ? "drawn" : mode;
        }

        // Takes F10's changes in settings.ini into the launcher's options and shows them.
        void AdoptGameSettings(string path)
        {
            if (!GameSettings.Adopt(store, GameSettings.Read(path))) return;
            store.Save();
            if (panel != null) panel.Fill();
            if (advanced != null) advanced.Fill();
        }

        void Launch()
        {
            if (game != null) return;
            store.Set("extra", extraBox.Text.Replace("\r", ""));
            store.Save();
            string larp = Settings.LarpExe();
            if (larp == null) { status.Text = "BUSTED: larp.exe is not beside this launcher (nor in a bin folder beside it)."; Unquick(); return; }
            string exe = store.Get("game_exe", "");
            if (!File.Exists(exe)) { Unquick(); PickGame(); exe = store.Get("game_exe", ""); if (!File.Exists(exe)) return; }
            bool due;
            string preload = PreloadMode(out due);
            Dictionary<string, string> env = Settings.Environment_(store, larp, preload);
            // The picture options go into the game's settings.ini, where F10 can still change them while it runs.
            string settingsPath = GameSettings.PathFor(store, larp), settingsError;
            AdoptGameSettings(settingsPath);
            bool settingsWritten = GameSettings.Write(store, settingsPath, out settingsError);
            // The preload's end is told by an info line: kept in a preload run even with Log at warnings only.
            string level;
            if (due && env.TryGetValue("LARP_LOG", out level) && level == "warn") env.Remove("LARP_LOG");
            preloadReached = false;
            string console = store.Get("console", "series-x");
            string budget = store.Get("stream_budget", "default");
            string cardBudget = store.Get("card_budget", "default");
            try
            {
                Directory.CreateDirectory(env["LARP_CACHE_DIR"]);
                Directory.CreateDirectory(env["LARP_DATA_DIR"]);
                Directory.CreateDirectory(Store.LogDir);
                // The last 8 logs are kept.
                string[] old = Directory.GetFiles(Store.LogDir, "larp-*.log");
                Array.Sort(old, StringComparer.Ordinal);
                for (int n = 0; n < old.Length - 7; n++) { try { File.Delete(old[n]); } catch (IOException) { } }
                logPath = Path.Combine(Store.LogDir, "larp-" + DateTime.Now.ToString("yyyyMMdd-HHmmss") + ".log");
                log = new StreamWriter(logPath, false, new UTF8Encoding(false));
                log.AutoFlush = true;
                string arguments = "run \"" + exe + "\" --console " + console
                    + (System.Text.RegularExpressions.Regex.IsMatch(budget, "^[1-9][0-9]{0,6}$") ? " --stream-budget " + budget : "")
                    + (System.Text.RegularExpressions.Regex.IsMatch(cardBudget, "^[1-9][0-9]{0,6}$") ? " --card-budget " + cardBudget : "")
                    + " --execute -- -skipToIIS";
                List<string> parts = new List<string>();
                foreach (KeyValuePair<string, string> p in env) parts.Add(p.Key + "=" + p.Value);
                parts.Sort(StringComparer.Ordinal);
                log.WriteLine("# launcher " + Application.ProductVersion + "; display=" + store.Get("display", "") + " " + store.Get("window", "borderless") + "; " + string.Join(" ", parts.ToArray()));
                log.WriteLine("> larp.exe " + arguments);
                Process p2 = new Process();
                ProcessStartInfo i = new ProcessStartInfo(larp, arguments);
                i.UseShellExecute = false; i.CreateNoWindow = true;
                i.RedirectStandardOutput = true; i.RedirectStandardError = true;
                i.StandardOutputEncoding = Encoding.UTF8; i.StandardErrorEncoding = Encoding.UTF8;
                i.WorkingDirectory = Settings.Root(larp);
                // Only these switches: none taken over from the session this was started in.
                List<string> inherited = new List<string>();
                foreach (System.Collections.DictionaryEntry e in i.EnvironmentVariables)
                    if (e.Key.ToString().StartsWith("LARP_", StringComparison.OrdinalIgnoreCase)) inherited.Add(e.Key.ToString());
                foreach (string k in inherited) i.EnvironmentVariables.Remove(k);
                foreach (KeyValuePair<string, string> p in env) i.EnvironmentVariables[p.Key] = p.Value;
                p2.StartInfo = i;
                StreamWriter w = log;
                DataReceivedEventHandler on = delegate(object sender, DataReceivedEventArgs e)
                {
                    if (e.Data == null) return;
                    if (due && e.Data.Contains(PreloadFinished)) preloadReached = true;
                    lock (w) { try { w.WriteLine(e.Data); } catch (ObjectDisposedException) { } }
                };
                p2.OutputDataReceived += on;
                p2.ErrorDataReceived += on;
                p2.Start();
                p2.BeginOutputReadLine(); p2.BeginErrorReadLine();
                game = p2;
                try
                {
                    string pr = store.Get("priority", "normal");
                    game.PriorityClass = pr == "high" ? ProcessPriorityClass.High : pr == "above" ? ProcessPriorityClass.AboveNormal : ProcessPriorityClass.Normal;
                }
                catch (Exception) { }
                window = IntPtr.Zero;
                placed = 0;
                play.Enabled = false;
                preloadFor = due ? Machine.DriverSignature() : null;
                string problem = store.Get("mnk", "on") == "on" ? keysPage.Problem() : null;
                status.Text = (due ? "LOADING... Full shader preload this start (first start or a new driver): a black screen for several minutes, then the game. "
                        : "LOADING... Larp Swizz is starting (the first start compiles shaders, about 15-20 minutes). ")
                    + (problem != null ? "Mouse and keys are off: bindings.ini " + problem + ". " : "")
                    + (settingsWritten ? "" : "The picture settings could not be written to settings.ini (" + settingsError + "): the game starts with F10's. ")
                    + "Log: " + logPath;
                watch.Start();
            }
            catch (Exception e)
            {
                Ended("WASTED: larp could not be started: " + e.Message, false);
            }
        }

        // The game is over (or never started). `well`: it showed its window and ended with code 0.
        void Ended(string text, bool well)
        {
            watch.Stop();
            if (game != null) { try { game.Dispose(); } catch (Exception) { } game = null; }
            if (preloadFor != null && preloadReached)
            {
                store.Set("preload_done", preloadFor);
                store.Save();
            }
            preloadFor = null;
            if (log != null) { lock (log) { log.Dispose(); } log = null; }
            window = IntPtr.Zero;
            // What was changed in F10 while it ran shows here now.
            string larpExe = Settings.LarpExe();
            if (larpExe != null) AdoptGameSettings(GameSettings.PathFor(store, larpExe));
            // Closed while the game ran, or the shortcut's game played and was closed: the launcher goes too.
            if (quitting || (quick && well)) { Application.Exit(); return; }
            Unquick();
            play.Enabled = true;
            status.Text = text;
            WindowState = FormWindowState.Normal;
            Activate();
        }

        // The last "Error: ..." line larp wrote, with a space in front; "" if none.
        string LastError()
        {
            try
            {
                game.WaitForExit();   // its output read to the end
                string found = "";
                using (FileStream f = new FileStream(logPath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
                using (StreamReader r = new StreamReader(f))
                {
                    string line;
                    while ((line = r.ReadLine()) != null)
                        if (line.StartsWith("Error: ", StringComparison.Ordinal)) found = line.Substring(7);
                }
                return found.Length > 0 ? " " + found : "";
            }
            catch (Exception) { return ""; }
        }

        // ---- while the game runs (every 250 ms) ----

        void Watch()
        {
            if (game == null) return;
            if (game.HasExited)
            {
                int code = 0;
                try { code = game.ExitCode; } catch (InvalidOperationException) { }
                Ended((code == 0 ? "MISSION PASSED. " : "WASTED. ") + "larp ended (code " + code + ")." + (code != 0 ? LastError() : "") + " Log: " + Path.GetFileName(logPath),
                    code == 0 && window != IntPtr.Zero);
                return;
            }
            if (window == IntPtr.Zero)
            {
                game.Refresh();
                if (game.MainWindowHandle == IntPtr.Zero) return;
                window = game.MainWindowHandle;
                windowSeen = DateTime.Now;
                // The game shows: the launcher out of the way (the shortcut's start: gone until the game ends).
                if (quick) { HideLoading(); Hide(); }
                else WindowState = FormWindowState.Minimized;
                return;
            }
            // As the owner's TV script did: 2 s after the window appears it is restored and moved onto the chosen
            // display, at that display's size; a second later Alt+Enter, which larp answers with a borderless window
            // over the display the window is on (larp_gpu::host alt_enter).
            double since = (DateTime.Now - windowSeen).TotalSeconds;
            if (placed == 0 && since >= 2)
            {
                placed = 1;
                Screen target = null;
                foreach (Screen s in Screen.AllScreens) if (s.DeviceName == store.Get("display", Screen.PrimaryScreen.DeviceName)) target = s;
                if (target != null && Screen.FromHandle(window).DeviceName != target.DeviceName)
                {
                    Native.ShowWindow(window, 9);   // SW_RESTORE
                    Rectangle b = target.Bounds;
                    Native.SetWindowPos(window, IntPtr.Zero, b.X, b.Y, b.Width, b.Height, 0x0040);   // SWP_SHOWWINDOW
                }
            }
            else if (placed == 1 && since >= 3)
            {
                placed = 2;
                // WM_SYSKEYDOWN, VK_RETURN, with the Alt bit (29) and Enter's scan code.
                if (store.Get("window", "borderless") == "borderless")
                    Native.PostMessage(window, 0x0104, (IntPtr)0x0D, (IntPtr)(1 | (0x1C << 16) | (1 << 29)));
            }
        }
    }

    static class Program
    {
        [STAThread]
        static void Main(string[] args)
        {
            Native.SetProcessDPIAware();
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            // `--play` (the desktop shortcut): the game at once, without the settings window. Shift held: the
            // launcher after all.
            bool play = Array.IndexOf(args, "--play") >= 0 && (Control.ModifierKeys & Keys.Shift) == 0;
            bool first;
            using (Mutex one = new Mutex(true, "LarpNerrLauncher-7c2e", out first))
            {
                // Started by an update: the old launcher is closing; wait for it.
                if (!first && Array.IndexOf(args, "--updated") >= 0)
                {
                    try { first = one.WaitOne(30000); }
                    catch (AbandonedMutexException) { first = true; }
                }
                try { Updater.CleanUp(Application.ExecutablePath); } catch (Exception) { }
                if (!first)
                {
                    AskBox.Tell(null, "Already running", "Larp Swizz is running already: its launcher, or the game it started.");
                    return;
                }
                Application.Run(new MainForm(play));
            }
        }
    }
}
