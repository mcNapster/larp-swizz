// Updates from a link the publisher controls: the package's update-url.txt names a small signed manifest
// (update.ini, made by scripts\make-update.ps1), which names the new package's zip, its SHA-256 and size. The
// manifest's signature is checked against the public key below before anything is downloaded; the zip's hash
// before anything is written. The player's own files (saves, cache, settings, add-ons) are never written; the
// files replaced are kept in update-backup\ and put back if the install fails. The running launcher is renamed
// out of the way (Windows allows that), the new one started, and the old one deleted at its next start.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Net;
using System.Security.Cryptography;
using System.Text;

namespace Larp
{
    class UpdateInfo
    {
        public Version Version;
        public string Url = "", Sha256 = "", Notes = "";
        public long Size;
    }

    static class Updater
    {
        // The publisher's public key (scripts\make-update.ps1 signs with the private one, kept outside the tree).
        const string PublicKey = "<RSAKeyValue><Modulus>xltxuZ3bY51jD7RD/FbVMK6zOC7L4TYO/t6Wo33XxZRkC9BdL1XmcJtYxLi78ubVmYWHuMCwgPz0wqYf4M2gbsy+nUs7N48LVcwI6Gk+mwZDIubihLAeAdF4xXBFOb9ZYlMgQfQwRNjzJZ2aBq+PRNqTZ7NkKCpruETXPb2noMYtYpZmyYjb7qeig9S7bWl4xMM9i7aFSinGDKHIBPJVDbstU4ABC28viSIyUJ78Z0flQ/JIfFiqCskHC3ON5TI4CJF5gsWFs+C2IlltHa7USVQEhUGGhylC9AvBsQO7F0HOy3sahDoO6Na34zGgn/EJo9rjh5aqW88uB31qA28bEXprgHYXcJw8QTBlQoS4U49b2CRubwOcqZC4Jc1ydyPjKmUgR+htk8YZHPpo2VNOPXkWF6Uh4naReiqqrzUIFXYbHCeBjW9gjkKSe/aAGom5wkBF8ofddbQNRG/NcTp2XEIK7zxo9BDqchJVp5LXiloPgN/no+ZgYPNilYYL9GBp</Modulus><Exponent>AQAB</Exponent></RSAKeyValue>";
        public const string UrlFile = "update-url.txt";
        public const string VersionFile = "version.txt";
        public const string BackupDir = "update-backup";
        // Never written by an update (when they exist): the player's saves, shaders, logs and settings, and what
        // only the player adds (an MFG Unlocker, a trainer). Paths below the package's folder, '/' separated.
        static readonly string[] Keep = {
            "data", "cache", "logs", "save-backups", BackupDir, "options.ini", "bindings.ini", "game-dir.txt",
            UrlFile, "bin/mfg", "bin/dxgi.dll", "bin/menyooStuff",
        };

        // The publisher's manifest link, used where the package has no update-url.txt (or it names none), so a
        // missing or emptied file does not cut a player off from updates. The manifest is signed either way.
        public const string BuiltInFeed = "https://www.dropbox.com/scl/fi/dxynvt8lgav2zw3wv6kfi/update.ini?rlkey=rom2uk4crobyr2eu2sjhjx2ia&dl=1";

        // The manifest's link: update-url.txt's first line that is not empty or a comment; else the built-in one.
        public static string FeedUrl(string root)
        {
            try
            {
                string path = Path.Combine(root, UrlFile);
                if (File.Exists(path))
                {
                    foreach (string raw in File.ReadAllLines(path))
                    {
                        string line = raw.Trim();
                        if (line.Length > 0 && !line.StartsWith("#") && !line.StartsWith(";")) return Direct(line);
                    }
                }
            }
            catch (Exception) { }
            return Direct(BuiltInFeed);
        }

        // A Dropbox share link (dl=0, a page) as its direct download (dl=1); any other link as it is.
        public static string Direct(string url)
        {
            if (!System.Text.RegularExpressions.Regex.IsMatch(url, @"^https://(www\.)?dropbox\.com/", System.Text.RegularExpressions.RegexOptions.IgnoreCase)) return url;
            if (System.Text.RegularExpressions.Regex.IsMatch(url, @"[?&]dl=\d")) return System.Text.RegularExpressions.Regex.Replace(url, @"([?&])dl=\d", "${1}dl=1");
            return url + (url.Contains("?") ? "&" : "?") + "dl=1";
        }

        // The installed package's version (version.txt; 0.0 without one).
        public static Version Installed(string root)
        {
            try
            {
                Version v;
                string path = Path.Combine(root, VersionFile);
                if (File.Exists(path) && Version.TryParse(File.ReadAllText(path).Trim(), out v)) return v;
            }
            catch (Exception) { }
            return new Version(0, 0);
        }

        // The signed text: every line but the signature's, without its line end, joined by "\n".
        public static string Canonical(string text, out string signature)
        {
            signature = null;
            StringBuilder b = new StringBuilder();
            foreach (string raw in text.Replace("\r", "").Split('\n'))
            {
                string key, value;
                if (Pair(raw, out key, out value) && key == "signature") { signature = value; continue; }
                b.Append(raw).Append('\n');
            }
            return b.ToString().TrimEnd('\n');
        }

        static bool Pair(string line, out string key, out string value)
        {
            key = value = null;
            string t = line.Trim();
            int eq = t.IndexOf('=');
            if (eq <= 0 || t.StartsWith(";") || t.StartsWith("#")) return false;
            key = t.Substring(0, eq).Trim().ToLowerInvariant();
            value = t.Substring(eq + 1).Trim();
            return true;
        }

        static RSACryptoServiceProvider Key()
        {
            // PROV_RSA_AES: the provider with SHA-256 signatures.
            RSACryptoServiceProvider rsa = new RSACryptoServiceProvider(new CspParameters(24));
            rsa.PersistKeyInCsp = false;
            rsa.FromXmlString(PublicKey);
            return rsa;
        }

        // The manifest, if its signature is the publisher's; else an exception saying why.
        public static UpdateInfo Parse(string text)
        {
            string signature;
            string signed = Canonical(text, out signature);
            if (signature == null) throw new InvalidDataException("the update file is not signed");
            byte[] sig;
            try { sig = Convert.FromBase64String(signature); }
            catch (FormatException) { throw new InvalidDataException("the update file's signature is damaged"); }
            using (RSACryptoServiceProvider rsa = Key())
                if (!rsa.VerifyData(Encoding.UTF8.GetBytes(signed), "SHA256", sig))
                    throw new InvalidDataException("the update file's signature is not the publisher's");
            UpdateInfo u = new UpdateInfo();
            foreach (string line in signed.Split('\n'))
            {
                string key, value;
                if (!Pair(line, out key, out value)) continue;
                if (key == "version") Version.TryParse(value, out u.Version);
                else if (key == "url") u.Url = value;
                else if (key == "sha256") u.Sha256 = value.ToLowerInvariant();
                else if (key == "size") long.TryParse(value, out u.Size);
                else if (key == "notes") u.Notes = value.Replace(" | ", "\n");
            }
            if (u.Version == null || !u.Url.StartsWith("https://", StringComparison.OrdinalIgnoreCase) || u.Sha256.Length != 64 || u.Size <= 0)
                throw new InvalidDataException("the update file is missing its version, https link, hash or size");
            return u;
        }

        static HttpWebRequest Request(string url, int timeout)
        {
            ServicePointManager.SecurityProtocol |= SecurityProtocolType.Tls12;
            HttpWebRequest r = (HttpWebRequest)WebRequest.Create(url);
            r.Timeout = timeout;
            r.ReadWriteTimeout = timeout;
            r.UserAgent = "larpswizz";
            r.AllowAutoRedirect = true;
            return r;
        }

        // The manifest at the link, checked.
        public static UpdateInfo Fetch(string url)
        {
            using (WebResponse w = Request(url, 15000).GetResponse())
            using (StreamReader s = new StreamReader(w.GetResponseStream(), Encoding.UTF8))
            {
                char[] buffer = new char[65536];
                int n = s.ReadBlock(buffer, 0, buffer.Length);
                return Parse(new string(buffer, 0, n));
            }
        }

        // The zip to `path`, its size and SHA-256 checked; `progress` gets the percentage.
        public static void Download(UpdateInfo u, string path, Action<int> progress)
        {
            Directory.CreateDirectory(Path.GetDirectoryName(path));
            using (SHA256 sha = SHA256.Create())
            {
                long got = 0;
                using (WebResponse w = Request(u.Url, 60000).GetResponse())
                using (Stream from = w.GetResponseStream())
                using (FileStream to = File.Create(path))
                {
                    byte[] buffer = new byte[1 << 20];
                    int n, last = -1;
                    while ((n = from.Read(buffer, 0, buffer.Length)) > 0)
                    {
                        got += n;
                        if (got > u.Size) throw new InvalidDataException("the download is larger than the update file says");
                        to.Write(buffer, 0, n);
                        sha.TransformBlock(buffer, 0, n, null, 0);
                        int pct = (int)(got * 100 / u.Size);
                        if (pct != last) { last = pct; progress(pct); }
                    }
                }
                sha.TransformFinalBlock(new byte[0], 0, 0);
                if (got != u.Size) throw new InvalidDataException("the download is " + got + " bytes, not " + u.Size + " (cut short?)");
                string hex = BitConverter.ToString(sha.Hash).Replace("-", "").ToLowerInvariant();
                if (hex != u.Sha256) throw new InvalidDataException("the download's SHA-256 is not the update file's (damaged or replaced)");
            }
        }

        // Whether `rel` is the player's: a kept file that exists, or anything in a kept folder that exists.
        static bool Kept(string root, string rel)
        {
            foreach (string k in Keep)
            {
                string path = Path.Combine(root, k.Replace('/', Path.DirectorySeparatorChar));
                if (string.Equals(rel, k, StringComparison.OrdinalIgnoreCase) && File.Exists(path)) return true;
                if (rel.StartsWith(k + "/", StringComparison.OrdinalIgnoreCase) && Directory.Exists(path)) return true;
            }
            return false;
        }

        // The package's files below its folder: the zip's names with '/' and without the top folder it may have
        // (larp\). Null when it is not a larp package.
        static List<KeyValuePair<string, ZipArchiveEntry>> Files(ZipArchive zip)
        {
            List<KeyValuePair<string, ZipArchiveEntry>> all = new List<KeyValuePair<string, ZipArchiveEntry>>();
            string prefix = null;
            foreach (ZipArchiveEntry e in zip.Entries)
            {
                string name = e.FullName.Replace('\\', '/');
                if (name.EndsWith("larpswizz.exe", StringComparison.OrdinalIgnoreCase) && name.IndexOf('/') == name.LastIndexOf('/'))
                    prefix = name.Substring(0, name.Length - "larpswizz.exe".Length);
            }
            if (prefix == null) return null;
            foreach (ZipArchiveEntry e in zip.Entries)
            {
                string name = e.FullName.Replace('\\', '/');
                if (!name.StartsWith(prefix, StringComparison.OrdinalIgnoreCase) || name.EndsWith("/")) continue;
                string rel = name.Substring(prefix.Length);
                if (rel.Length == 0 || rel.StartsWith("/") || rel.Contains("..") || rel.Contains(":")) throw new InvalidDataException("the package has a file outside its folder: " + name);
                all.Add(new KeyValuePair<string, ZipArchiveEntry>(rel, e));
            }
            if (!all.Exists(p => string.Equals(p.Key, "bin/larp.exe", StringComparison.OrdinalIgnoreCase))) return null;
            return all;
        }

        // Writes the package in `zipPath` over the one at `root`, but for the player's files (Keep). The files it
        // replaces go to update-backup\ first and come back if a write fails. `launcher` is the running
        // launcher's path: it is renamed to larpswizz.old.exe before its new copy is written. Returns the new
        // launcher's path (to start), or null when the package has none at that place.
        public static string Install(string root, string zipPath, string launcher, Version version, Action<int> progress)
        {
            string backup = Path.Combine(root, BackupDir);
            if (Directory.Exists(backup)) Directory.Delete(backup, true);
            Directory.CreateDirectory(backup);
            List<string> written = new List<string>(), saved = new List<string>();
            string old = launcher != null ? Path.Combine(Path.GetDirectoryName(launcher), "larpswizz.old.exe") : null;
            bool movedLauncher = false;
            string newLauncher = null;
            try
            {
                using (ZipArchive zip = ZipFile.OpenRead(zipPath))
                {
                    List<KeyValuePair<string, ZipArchiveEntry>> files = Files(zip);
                    if (files == null) throw new InvalidDataException("the download is not a larp package (no larpswizz.exe and bin\\larp.exe)");
                    int done = 0;
                    foreach (KeyValuePair<string, ZipArchiveEntry> f in files)
                    {
                        string target = Path.GetFullPath(Path.Combine(root, f.Key.Replace('/', Path.DirectorySeparatorChar)));
                        if (!target.StartsWith(Path.GetFullPath(root), StringComparison.OrdinalIgnoreCase)) throw new InvalidDataException("the package has a file outside its folder: " + f.Key);
                        if (Kept(root, f.Key)) { done++; continue; }
                        bool isLauncher = launcher != null && string.Equals(target, Path.GetFullPath(launcher), StringComparison.OrdinalIgnoreCase);
                        if (File.Exists(target))
                        {
                            string copy = Path.Combine(backup, f.Key.Replace('/', Path.DirectorySeparatorChar));
                            Directory.CreateDirectory(Path.GetDirectoryName(copy));
                            File.Copy(target, copy, true);
                            saved.Add(f.Key);
                        }
                        if (isLauncher)
                        {
                            if (File.Exists(old)) File.Delete(old);
                            File.Move(target, old);
                            movedLauncher = true;
                            newLauncher = target;
                        }
                        Directory.CreateDirectory(Path.GetDirectoryName(target));
                        f.Value.ExtractToFile(target, true);
                        written.Add(f.Key);
                        progress(++done * 100 / files.Count);
                    }
                }
                File.WriteAllText(Path.Combine(root, VersionFile), version.ToString() + "\r\n");
                return newLauncher;
            }
            catch (Exception)
            {
                // Back as it was: the replaced files from the backup, the new ones that replaced nothing removed.
                foreach (string rel in written)
                {
                    string target = Path.Combine(root, rel.Replace('/', Path.DirectorySeparatorChar));
                    try
                    {
                        if (saved.Contains(rel)) { if (!(movedLauncher && target == newLauncher)) File.Copy(Path.Combine(backup, rel.Replace('/', Path.DirectorySeparatorChar)), target, true); }
                        else File.Delete(target);
                    }
                    catch (Exception) { }
                }
                if (movedLauncher)
                    try { if (File.Exists(newLauncher)) File.Delete(newLauncher); File.Move(old, newLauncher); } catch (Exception) { }
                throw;
            }
        }

        // At the start: the launcher an update replaced, deleted (it may still be ending: tried a few times).
        public static void CleanUp(string launcher)
        {
            string old = Path.Combine(Path.GetDirectoryName(launcher), "larpswizz.old.exe");
            for (int i = 0; i < 20 && File.Exists(old); i++)
            {
                try { File.Delete(old); }
                catch (Exception) { System.Threading.Thread.Sleep(250); }
            }
        }

        // Whether the game is running (an update waits for it to close).
        public static bool GameRunning()
        {
            Process[] p = Process.GetProcessesByName("larp");
            foreach (Process x in p) x.Dispose();
            return p.Length > 0;
        }
    }
}
