using System;

namespace Larp;

internal class UpdateInfo
{
	public Version Version;

	public string Url = "";

	public string Sha256 = "";

	public string Notes = "";

	public long Size;
}
