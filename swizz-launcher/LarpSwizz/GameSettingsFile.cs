using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text.RegularExpressions;

namespace LarpSwizz;

internal class GameSettingsFile
{
	public readonly List<string> Lines = new List<string>();

	public readonly List<Option> Options = new List<Option>();

	private static readonly Regex KeyLine = new Regex("^([a-z0-9_]+)\\s*=\\s*(.*)$");

	public bool Load()
	{
		Lines.Clear();
		Options.Clear();
		if (!File.Exists(Package.GameSettings))
		{
			return false;
		}
		Lines.AddRange(File.ReadAllLines(Package.GameSettings));
		string section = "";
		List<string> list = new List<string>();
		for (int i = 0; i < Lines.Count; i++)
		{
			string text = Lines[i].Trim();
			if (text.StartsWith("[") && text.EndsWith("]"))
			{
				section = text.Trim('[', ']');
				list.Clear();
				continue;
			}
			if (text.StartsWith(";"))
			{
				list.Add(text.TrimStart(';').Trim());
				continue;
			}
			if (text.Length == 0)
			{
				list.Clear();
				continue;
			}
			Match match = KeyLine.Match(text);
			if (!match.Success)
			{
				continue;
			}
			Option option = new Option();
			option.Key = match.Groups[1].Value;
			option.Value = match.Groups[2].Value.Trim();
			option.Line = i;
			option.Section = section;
			string text2 = ((list.Count > 0) ? list[0] : option.Key);
			int num = text2.IndexOf(". ");
			option.Name = ((num > 0) ? text2.Substring(0, num) : text2);
			option.About = string.Join(" ", list.ToArray());
			option.Values = new string[0];
			foreach (string item in list)
			{
				if (item.StartsWith("Values:"))
				{
					string text3 = item.Substring(7);
					int num2 = text3.IndexOf(". ");
					if (num2 >= 0)
					{
						text3 = text3.Substring(0, num2);
					}
					option.Values = (from v in text3.TrimEnd('.').Split(',')
						select v.Trim() into v
						where v.Length > 0
						select v).ToArray();
				}
			}
			Options.Add(option);
			list.Clear();
		}
		return true;
	}

	public void Save()
	{
		foreach (Option option in Options)
		{
			Lines[option.Line] = option.Key + " = " + option.Value;
		}
		File.WriteAllLines(Package.GameSettings, Lines.ToArray());
	}
}
