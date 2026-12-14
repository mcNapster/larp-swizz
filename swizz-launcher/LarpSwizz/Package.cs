using System;
using System.IO;

namespace LarpSwizz;

internal static class Package
{
	public static readonly string Root = AppDomain.CurrentDomain.BaseDirectory.TrimEnd('\\');

	public static string Bin => Path.Combine(Root, "bin");

	public static string Larp => Path.Combine(Bin, "larp.exe");

	public static string Logs => Path.Combine(Root, "logs");

	public static string Data => Path.Combine(Root, "data");

	public static string Cache => Path.Combine(Root, "cache");

	public static string GameSettings => Path.Combine(Data, "7952987A", "settings.ini");

	public static string Kerosene => Path.Combine(Bin, "xinput1_4.dll");

	public static string KeroseneOff => Path.Combine(Bin, "xinput1_4.dll.off");
}
