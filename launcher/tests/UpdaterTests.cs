// The updater (Updater.cs): manifests without the publisher's signature are refused, and an install writes the
// package but keeps the player's files, swaps the running launcher out, and backs up what it replaced. Run from
// RecommendedTests.Main by scripts\test-launcher.ps1.
using System;
using System.IO;
using System.IO.Compression;
using System.Text;

namespace Larp
{
    static class UpdaterTests
    {
        static int fails;

        static void Check(bool ok, string what)
        {
            if (ok) return;
            fails++;
            Console.WriteLine("FAIL updater: " + what);
        }

        static bool Refused(string text)
        {
            try { Updater.Parse(text); return false; }
            catch (InvalidDataException) { return true; }
        }

        static void Add(ZipArchive zip, string name, string text)
        {
            using (StreamWriter w = new StreamWriter(zip.CreateEntry(name).Open())) w.Write(text);
        }

        public static int Run()
        {
            const string body = "version = 2026.12.7.1\nurl = https://example.invalid/p.zip\nsha256 = " +
                "0000000000000000000000000000000000000000000000000000000000000000\nsize = 10";
            Check(Refused(body), "an unsigned manifest is refused");
            Check(Refused(body + "\nsignature = AAAA"), "a wrong signature is refused");
            Check(Refused(body + "\nsignature = not base64!"), "a damaged signature is refused");
            string sig;
            Check(Updater.Canonical("a = 1\r\nsignature = xyz\r\nb = 2\r\n", out sig) == "a = 1\nb = 2" && sig == "xyz", "the signed text leaves out the signature line");

            // An install over a package with the player's files.
            string dir = Path.Combine(Path.GetTempPath(), "larp-nerr-updater-test-" + Guid.NewGuid().ToString("N"));
            string root = Path.Combine(dir, "larp");
            Directory.CreateDirectory(Path.Combine(root, "bin", "mfg"));
            Directory.CreateDirectory(Path.Combine(root, "data", "7952987A", "saves"));
            File.WriteAllText(Path.Combine(root, "larp-nerr.exe"), "old launcher");
            File.WriteAllText(Path.Combine(root, "bin", "larp.exe"), "old larp");
            File.WriteAllText(Path.Combine(root, "bin", "mfg", "MFGUnlocker.dll"), "mine");
            File.WriteAllText(Path.Combine(root, "options.ini"), "mine");
            File.WriteAllText(Path.Combine(root, "data", "7952987A", "saves", "s1"), "save");
            string zipPath = Path.Combine(dir, "p.zip");
            using (ZipArchive zip = ZipFile.Open(zipPath, ZipArchiveMode.Create))
            {
                Add(zip, "larp\\larp-nerr.exe", "new launcher");
                Add(zip, "larp\\bin\\larp.exe", "new larp");
                Add(zip, "larp\\bin\\launch.ps1", "new script");
                Add(zip, "larp\\options.ini", "theirs");
                Add(zip, "larp\\bindings.ini", "default keys");
                Add(zip, "larp\\bin\\mfg\\README.txt", "readme");
            }
            try
            {
                string next = Updater.Install(root, zipPath, Path.Combine(root, "larp-nerr.exe"), new Version(2026, 12, 7, 1), p => { });
                Check(next != null && File.ReadAllText(next) == "new launcher", "the new launcher is written and returned");
                Check(File.ReadAllText(Path.Combine(root, "larp-nerr.old.exe")) == "old launcher", "the running launcher is moved aside");
                Check(File.ReadAllText(Path.Combine(root, "bin", "larp.exe")) == "new larp", "larp.exe is replaced");
                Check(File.ReadAllText(Path.Combine(root, "bin", "launch.ps1")) == "new script", "a new file is added");
                Check(File.ReadAllText(Path.Combine(root, "options.ini")) == "mine", "options.ini is kept");
                Check(File.ReadAllText(Path.Combine(root, "bindings.ini")) == "default keys", "a missing bindings.ini is written");
                Check(File.ReadAllText(Path.Combine(root, "bin", "mfg", "MFGUnlocker.dll")) == "mine" && !File.Exists(Path.Combine(root, "bin", "mfg", "README.txt")), "bin\\mfg is left alone");
                Check(File.ReadAllText(Path.Combine(root, "data", "7952987A", "saves", "s1")) == "save", "saves are kept");
                Check(File.ReadAllText(Path.Combine(root, "update-backup", "bin", "larp.exe")) == "old larp", "the replaced larp.exe is backed up");
                Check(Updater.Installed(root) == new Version(2026, 12, 7, 1), "version.txt is the new version");
                Updater.CleanUp(Path.Combine(root, "larp-nerr.exe"));
                Check(!File.Exists(Path.Combine(root, "larp-nerr.old.exe")), "the old launcher is deleted at the next start");
            }
            catch (Exception e) { fails++; Console.WriteLine("FAIL updater: install threw " + e.Message); }
            finally { try { Directory.Delete(dir, true); } catch (Exception) { } }
            return fails;
        }
    }
}
