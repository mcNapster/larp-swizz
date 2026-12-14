using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;

namespace LarpSwizz;

internal class Store
{
	private readonly string path = Path.Combine(Package.Root, "LarpSwizz.ini");

	private readonly Dictionary<string, string> values = new Dictionary<string, string>();

	public Store()
	{
		if (!File.Exists(path))
		{
			return;
		}
		string[] array = File.ReadAllLines(path);
		foreach (string text in array)
		{
			int num = text.IndexOf('=');
			if (num > 0)
			{
				values[text.Substring(0, num).Trim()] = text.Substring(num + 1).Trim();
			}
		}
	}

	public string Get(string key, string fallback)
	{
		if (!values.TryGetValue(key, out var value))
		{
			return fallback;
		}
		return value;
	}

	public void Set(string key, string value)
	{
		values[key] = value;
	}

	public void Save()
	{
		StringBuilder stringBuilder = new StringBuilder("; Larp Swizz launcher\r\n");
		foreach (KeyValuePair<string, string> item in values.OrderBy((KeyValuePair<string, string> p) => p.Key))
		{
			stringBuilder.Append(item.Key).Append(" = ").Append(item.Value)
				.Append("\r\n");
		}
		File.WriteAllText(path, stringBuilder.ToString());
	}
}
