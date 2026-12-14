using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Net;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

namespace Larp;

internal static class Updater
{
	private const string PublicKey = "<RSAKeyValue><Modulus>xltxuZ3bY51jD7RD/FbVMK6zOC7L4TYO/t6Wo33XxZRkC9BdL1XmcJtYxLi78ubVmYWHuMCwgPz0wqYf4M2gbsy+nUs7N48LVcwI6Gk+mwZDIubihLAeAdF4xXBFOb9ZYlMgQfQwRNjzJZ2aBq+PRNqTZ7NkKCpruETXPb2noMYtYpZmyYjb7qeig9S7bWl4xMM9i7aFSinGDKHIBPJVDbstU4ABC28viSIyUJ78Z0flQ/JIfFiqCskHC3ON5TI4CJF5gsWFs+C2IlltHa7USVQEhUGGhylC9AvBsQO7F0HOy3sahDoO6Na34zGgn/EJo9rjh5aqW88uB31qA28bEXprgHYXcJw8QTBlQoS4U49b2CRubwOcqZC4Jc1ydyPjKmUgR+htk8YZHPpo2VNOPXkWF6Uh4naReiqqrzUIFXYbHCeBjW9gjkKSe/aAGom5wkBF8ofddbQNRG/NcTp2XEIK7zxo9BDqchJVp5LXiloPgN/no+ZgYPNilYYL9GBp</Modulus><Exponent>AQAB</Exponent></RSAKeyValue>";

	public const string UrlFile = "update-url.txt";

	public const string VersionFile = "version.txt";

	public const string BackupDir = "update-backup";

	public const string BuiltInFeed = "https://www.dropbox.com/scl/fi/dxynvt8lgav2zw3wv6kfi/update.ini?rlkey=rom2uk4crobyr2eu2sjhjx2ia&dl=1";

	private static readonly string[] Keep = new string[13]
	{
		"data", "cache", "logs", "save-backups", "update-backup", "options.ini", "bindings.ini", "game-dir.txt", "update-url.txt", "bin/mfg",
		"bin/dxgi.dll", "bin/menyooStuff", "LarpSwizz.ini"
	};

	public static string FeedUrl(string root)
	{
		try
		{
			string path = Path.Combine(root, "update-url.txt");
			if (File.Exists(path))
			{
				string[] array = File.ReadAllLines(path);
				foreach (string text in array)
				{
					string text2 = text.Trim();
					if (text2.Length > 0 && !text2.StartsWith("#") && !text2.StartsWith(";"))
					{
						return Direct(text2);
					}
				}
			}
		}
		catch (Exception)
		{
		}
		return Direct("https://www.dropbox.com/scl/fi/dxynvt8lgav2zw3wv6kfi/update.ini?rlkey=rom2uk4crobyr2eu2sjhjx2ia&dl=1");
	}

	public static string Direct(string url)
	{
		if (!Regex.IsMatch(url, "^https://(www\\.)?dropbox\\.com/", RegexOptions.IgnoreCase))
		{
			return url;
		}
		if (Regex.IsMatch(url, "[?&]dl=\\d"))
		{
			return Regex.Replace(url, "([?&])dl=\\d", "${1}dl=1");
		}
		return url + (url.Contains("?") ? "&" : "?") + "dl=1";
	}

	public static Version Installed(string root)
	{
		try
		{
			string path = Path.Combine(root, "version.txt");
			if (File.Exists(path) && Version.TryParse(File.ReadAllText(path).Trim(), out var result))
			{
				return result;
			}
		}
		catch (Exception)
		{
		}
		return new Version(0, 0);
	}

	public static string Canonical(string text, out string signature)
	{
		signature = null;
		StringBuilder stringBuilder = new StringBuilder();
		string[] array = text.Replace("\r", "").Split('\n');
		foreach (string text2 in array)
		{
			if (Pair(text2, out var key, out var value) && key == "signature")
			{
				signature = value;
			}
			else
			{
				stringBuilder.Append(text2).Append('\n');
			}
		}
		return stringBuilder.ToString().TrimEnd('\n');
	}

	private static bool Pair(string line, out string key, out string value)
	{
		key = (value = null);
		string text = line.Trim();
		int num = text.IndexOf('=');
		if (num <= 0 || text.StartsWith(";") || text.StartsWith("#"))
		{
			return false;
		}
		key = text.Substring(0, num).Trim().ToLowerInvariant();
		value = text.Substring(num + 1).Trim();
		return true;
	}

	private static RSACryptoServiceProvider Key()
	{
		RSACryptoServiceProvider rSACryptoServiceProvider = new RSACryptoServiceProvider(new CspParameters(24));
		rSACryptoServiceProvider.PersistKeyInCsp = false;
		rSACryptoServiceProvider.FromXmlString("<RSAKeyValue><Modulus>xltxuZ3bY51jD7RD/FbVMK6zOC7L4TYO/t6Wo33XxZRkC9BdL1XmcJtYxLi78ubVmYWHuMCwgPz0wqYf4M2gbsy+nUs7N48LVcwI6Gk+mwZDIubihLAeAdF4xXBFOb9ZYlMgQfQwRNjzJZ2aBq+PRNqTZ7NkKCpruETXPb2noMYtYpZmyYjb7qeig9S7bWl4xMM9i7aFSinGDKHIBPJVDbstU4ABC28viSIyUJ78Z0flQ/JIfFiqCskHC3ON5TI4CJF5gsWFs+C2IlltHa7USVQEhUGGhylC9AvBsQO7F0HOy3sahDoO6Na34zGgn/EJo9rjh5aqW88uB31qA28bEXprgHYXcJw8QTBlQoS4U49b2CRubwOcqZC4Jc1ydyPjKmUgR+htk8YZHPpo2VNOPXkWF6Uh4naReiqqrzUIFXYbHCeBjW9gjkKSe/aAGom5wkBF8ofddbQNRG/NcTp2XEIK7zxo9BDqchJVp5LXiloPgN/no+ZgYPNilYYL9GBp</Modulus><Exponent>AQAB</Exponent></RSAKeyValue>");
		return rSACryptoServiceProvider;
	}

	public static UpdateInfo Parse(string text)
	{
		string signature;
		string text2 = Canonical(text, out signature);
		if (signature == null)
		{
			throw new InvalidDataException("the update file is not signed");
		}
		byte[] signature2;
		try
		{
			signature2 = Convert.FromBase64String(signature);
		}
		catch (FormatException)
		{
			throw new InvalidDataException("the update file's signature is damaged");
		}
		using (RSACryptoServiceProvider rSACryptoServiceProvider = Key())
		{
			if (!rSACryptoServiceProvider.VerifyData(Encoding.UTF8.GetBytes(text2), "SHA256", signature2))
			{
				throw new InvalidDataException("the update file's signature is not the publisher's");
			}
		}
		UpdateInfo updateInfo = new UpdateInfo();
		string[] array = text2.Split('\n');
		foreach (string line in array)
		{
			if (Pair(line, out var key, out var value))
			{
				switch (key)
				{
				case "version":
					Version.TryParse(value, out updateInfo.Version);
					break;
				case "url":
					updateInfo.Url = value;
					break;
				case "sha256":
					updateInfo.Sha256 = value.ToLowerInvariant();
					break;
				case "size":
					long.TryParse(value, out updateInfo.Size);
					break;
				case "notes":
					updateInfo.Notes = value.Replace(" | ", "\n");
					break;
				}
			}
		}
		if (updateInfo.Version == null || !updateInfo.Url.StartsWith("https://", StringComparison.OrdinalIgnoreCase) || updateInfo.Sha256.Length != 64 || updateInfo.Size <= 0)
		{
			throw new InvalidDataException("the update file is missing its version, https link, hash or size");
		}
		return updateInfo;
	}

	private static HttpWebRequest Request(string url, int timeout)
	{
		ServicePointManager.SecurityProtocol |= SecurityProtocolType.Tls12;
		HttpWebRequest httpWebRequest = (HttpWebRequest)WebRequest.Create(url);
		httpWebRequest.Timeout = timeout;
		httpWebRequest.ReadWriteTimeout = timeout;
		httpWebRequest.UserAgent = "larpswizz";
		httpWebRequest.AllowAutoRedirect = true;
		return httpWebRequest;
	}

	public static UpdateInfo Fetch(string url)
	{
		using WebResponse webResponse = Request(url, 15000).GetResponse();
		using StreamReader streamReader = new StreamReader(webResponse.GetResponseStream(), Encoding.UTF8);
		char[] array = new char[65536];
		int length = streamReader.ReadBlock(array, 0, array.Length);
		return Parse(new string(array, 0, length));
	}

	public static void Download(UpdateInfo u, string path, Action<int> progress)
	{
		Directory.CreateDirectory(Path.GetDirectoryName(path));
		using SHA256 sHA = SHA256.Create();
		long num = 0L;
		using (WebResponse webResponse = Request(u.Url, 60000).GetResponse())
		{
			using Stream stream = webResponse.GetResponseStream();
			using FileStream fileStream = File.Create(path);
			byte[] array = new byte[1048576];
			int num2 = -1;
			int num3;
			while ((num3 = stream.Read(array, 0, array.Length)) > 0)
			{
				num += num3;
				if (num > u.Size)
				{
					throw new InvalidDataException("the download is larger than the update file says");
				}
				fileStream.Write(array, 0, num3);
				sHA.TransformBlock(array, 0, num3, null, 0);
				int num4 = (int)(num * 100 / u.Size);
				if (num4 != num2)
				{
					num2 = num4;
					progress(num4);
				}
			}
		}
		sHA.TransformFinalBlock(new byte[0], 0, 0);
		if (num != u.Size)
		{
			throw new InvalidDataException("the download is " + num + " bytes, not " + u.Size + " (cut short?)");
		}
		string text = BitConverter.ToString(sHA.Hash).Replace("-", "").ToLowerInvariant();
		if (text != u.Sha256)
		{
			throw new InvalidDataException("the download's SHA-256 is not the update file's (damaged or replaced)");
		}
	}

	private static bool Kept(string root, string rel)
	{
		string[] keep = Keep;
		foreach (string text in keep)
		{
			string path = Path.Combine(root, text.Replace('/', Path.DirectorySeparatorChar));
			if (string.Equals(rel, text, StringComparison.OrdinalIgnoreCase) && File.Exists(path))
			{
				return true;
			}
			if (rel.StartsWith(text + "/", StringComparison.OrdinalIgnoreCase) && Directory.Exists(path))
			{
				return true;
			}
		}
		return false;
	}

	private static List<KeyValuePair<string, ZipArchiveEntry>> Files(ZipArchive zip)
	{
		List<KeyValuePair<string, ZipArchiveEntry>> list = new List<KeyValuePair<string, ZipArchiveEntry>>();
		string text = null;
		foreach (ZipArchiveEntry entry in zip.Entries)
		{
			string text2 = entry.FullName.Replace('\\', '/');
			if (text2.EndsWith("larpswizz.exe", StringComparison.OrdinalIgnoreCase) && text2.IndexOf('/') == text2.LastIndexOf('/'))
			{
				text = text2.Substring(0, text2.Length - "larpswizz.exe".Length);
			}
		}
		if (text == null)
		{
			return null;
		}
		foreach (ZipArchiveEntry entry2 in zip.Entries)
		{
			string text3 = entry2.FullName.Replace('\\', '/');
			if (text3.StartsWith(text, StringComparison.OrdinalIgnoreCase) && !text3.EndsWith("/"))
			{
				string text4 = text3.Substring(text.Length);
				if (text4.Length == 0 || text4.StartsWith("/") || text4.Contains("..") || text4.Contains(":"))
				{
					throw new InvalidDataException("the package has a file outside its folder: " + text3);
				}
				list.Add(new KeyValuePair<string, ZipArchiveEntry>(text4, entry2));
			}
		}
		if (!list.Exists((KeyValuePair<string, ZipArchiveEntry> p) => string.Equals(p.Key, "bin/larp.exe", StringComparison.OrdinalIgnoreCase)))
		{
			return null;
		}
		return list;
	}

	public static string Install(string root, string zipPath, string launcher, Version version, Action<int> progress)
	{
		string text = Path.Combine(root, "update-backup");
		if (Directory.Exists(text))
		{
			Directory.Delete(text, recursive: true);
		}
		Directory.CreateDirectory(text);
		List<string> list = new List<string>();
		List<string> list2 = new List<string>();
		string text2 = ((launcher != null) ? Path.Combine(Path.GetDirectoryName(launcher), "larpswizz.old.exe") : null);
		bool flag = false;
		string text3 = null;
		try
		{
			using (ZipArchive zip = ZipFile.OpenRead(zipPath))
			{
				List<KeyValuePair<string, ZipArchiveEntry>> list3 = Files(zip);
				if (list3 == null)
				{
					throw new InvalidDataException("the download is not a larp package (no larpswizz.exe and bin\\larp.exe)");
				}
				int num = 0;
				foreach (KeyValuePair<string, ZipArchiveEntry> item in list3)
				{
					string fullPath = Path.GetFullPath(Path.Combine(root, item.Key.Replace('/', Path.DirectorySeparatorChar)));
					if (!fullPath.StartsWith(Path.GetFullPath(root), StringComparison.OrdinalIgnoreCase))
					{
						throw new InvalidDataException("the package has a file outside its folder: " + item.Key);
					}
					if (Kept(root, item.Key))
					{
						num++;
						continue;
					}
					bool flag2 = launcher != null && string.Equals(fullPath, Path.GetFullPath(launcher), StringComparison.OrdinalIgnoreCase);
					if (File.Exists(fullPath))
					{
						string text4 = Path.Combine(text, item.Key.Replace('/', Path.DirectorySeparatorChar));
						Directory.CreateDirectory(Path.GetDirectoryName(text4));
						File.Copy(fullPath, text4, overwrite: true);
						list2.Add(item.Key);
					}
					if (flag2)
					{
						if (File.Exists(text2))
						{
							File.Delete(text2);
						}
						File.Move(fullPath, text2);
						flag = true;
						text3 = fullPath;
					}
					Directory.CreateDirectory(Path.GetDirectoryName(fullPath));
					item.Value.ExtractToFile(fullPath, overwrite: true);
					list.Add(item.Key);
					progress(++num * 100 / list3.Count);
				}
			}
			File.WriteAllText(Path.Combine(root, "version.txt"), version.ToString() + "\r\n");
			return text3;
		}
		catch (Exception)
		{
			foreach (string item2 in list)
			{
				string text5 = Path.Combine(root, item2.Replace('/', Path.DirectorySeparatorChar));
				try
				{
					if (list2.Contains(item2))
					{
						if (!flag || !(text5 == text3))
						{
							File.Copy(Path.Combine(text, item2.Replace('/', Path.DirectorySeparatorChar)), text5, overwrite: true);
						}
					}
					else
					{
						File.Delete(text5);
					}
				}
				catch (Exception)
				{
				}
			}
			if (flag)
			{
				try
				{
					if (File.Exists(text3))
					{
						File.Delete(text3);
					}
					File.Move(text2, text3);
				}
				catch (Exception)
				{
				}
			}
			throw;
		}
	}

	public static void CleanUp(string launcher)
	{
		string path = Path.Combine(Path.GetDirectoryName(launcher), "larpswizz.old.exe");
		for (int i = 0; i < 20; i++)
		{
			if (!File.Exists(path))
			{
				break;
			}
			try
			{
				File.Delete(path);
			}
			catch (Exception)
			{
				Thread.Sleep(250);
			}
		}
	}

	public static bool GameRunning()
	{
		Process[] processesByName = Process.GetProcessesByName("larp");
		Process[] array = processesByName;
		foreach (Process process in array)
		{
			process.Dispose();
		}
		return processesByName.Length > 0;
	}
}
