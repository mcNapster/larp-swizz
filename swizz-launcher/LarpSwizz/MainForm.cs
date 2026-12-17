using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows.Forms;
using Larp;
using Microsoft.Win32;

namespace LarpSwizz;

internal class MainForm : Form
{
	private const string Unlock = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\AppModelUnlock";

	public bool Quiet;

	private readonly Store store = new Store();

	private readonly GameSettingsFile game = new GameSettingsFile();

	private readonly Panel pages = new Panel();

	private readonly Dictionary<string, Panel> pageOf = new Dictionary<string, Panel>();

	private readonly TabRail rail = new TabRail();

	private readonly HelpBox help = new HelpBox();

	private readonly Label status = Look.Label("", Look.Body, Look.Cyan);

	private Button start;

	private TextBox gameBox;

	private TextBox ownedBox;

	private TextBox extraBox;

	private ComboBox resolutionBox;

	private ComboBox windowBox;

	private ComboBox consoleBox;

	private ComboBox presetBox;

	private ComboBox sharpenBox;

	private ComboBox hdrBox;

	private CheckBox developerBox;

	private CheckBox rrSpecBox;

	private CheckBox reactiveBox;

	private CheckBox reactiveShowBox;

	private bool developerSetting;

	private CheckBox weatherBox;

	private CheckBox dpiBox;

	private CheckBox keroseneBox;

	private CheckBox hitchBox;

	private CheckBox bindFastBox;

	private CheckBox closeBox;

	private CheckBox precompileBox;

	private Panel overlay;

	private Label overlayTitle;

	private Label overlayLine;

	private ProgressBar overlayBar;

	private Process precompile;

	private bool skipped;

	private readonly Dictionary<string, ComboBox> optionBoxes = new Dictionary<string, ComboBox>();

	private Button updates;

	private bool updating;

	private static readonly Regex Bar = new Regex("^\\s*(\\S+)\\s+\\[[#.]*\\]\\s+(\\d+)/(\\d+)\\s+(\\d+)/s\\s+ETA\\s+(\\d+):(\\d\\d):(\\d\\d)");

	protected override bool ShowWithoutActivation => Quiet;

	public MainForm()
	{
		Text = "Larp Swizz";
		BackColor = Look.Back;
		ForeColor = Look.Text;
		Font = Look.Body;
		base.ClientSize = new Size(1040, 780);
		MinimumSize = new Size(900, 600);
		base.StartPosition = FormStartPosition.CenterScreen;
		DoubleBuffered = true;
		try
		{
			base.Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath);
		}
		catch
		{
		}
		Panel value = new HeaderPanel
		{
			Dock = DockStyle.Top,
			Height = 96
		};
		Panel panel = new Panel
		{
			Dock = DockStyle.Top,
			Height = 60,
			BackColor = Look.Back,
			Padding = new Padding(22, 12, 22, 4)
		};
		rail.Dock = DockStyle.Fill;
		panel.Controls.Add(rail);
		Panel bottom = new Panel();
		bottom.Dock = DockStyle.Bottom;
		bottom.Height = 96;
		bottom.BackColor = Look.Panel;
		help.SetBounds(22, 10, 560, 58);
		status.Location = new Point(24, 72);
		bottom.Controls.Add(help);
		bottom.Controls.Add(status);
		bottom.Resize += delegate
		{
			help.Width = Math.Max(200, bottom.Width - 22 - 230);
		};
		start = Look.Button("START", strong: true);
		start.Size = new Size(176, 50);
		start.Anchor = AnchorStyles.Top | AnchorStyles.Right;
		start.Location = new Point(bottom.Width - 190, 14);
		bottom.Controls.Add(start);
		bottom.Resize += delegate
		{
			start.Left = bottom.Width - 190;
		};
		start.Click += delegate
		{
			Start();
		};
		pages.Dock = DockStyle.Fill;
		pages.BackColor = Look.Back;
		pages.Padding = new Padding(22, 16, 22, 10);
		base.Controls.Add(pages);
		base.Controls.Add(panel);
		base.Controls.Add(bottom);
		base.Controls.Add(value);
		rail.Names.AddRange(new string[5] { "Play", "Graphics", "Swizz", "Tools", "About" });
		rail.Picked += delegate(string page)
		{
			Show(page);
		};
		BuildPlay();
		BuildGraphics();
		WireHdr();
		BuildSwizz();
		BuildTools();
		BuildAbout();
		BuildOverlay();
		string[] commandLineArgs = System.Environment.GetCommandLineArgs();
		int num2 = Array.IndexOf(commandLineArgs, "--page");
		Show((num2 > 0 && num2 + 1 < commandLineArgs.Length && pageOf.ContainsKey(commandLineArgs[num2 + 1])) ? commandLineArgs[num2 + 1] : "Play");
		base.FormClosing += delegate
		{
			if (!Quiet)
			{
				SaveChoices();
			}
		};
		base.Shown += delegate
		{
			if (!Quiet)
			{
				CheckUpdates(quiet: true);
			}
		};
		if (!File.Exists(Package.Larp))
		{
			SetStatus("larp.exe was not found in the bin folder beside this launcher.", bad: true);
		}
	}

	private void Show(string name)
	{
		foreach (Panel value in pageOf.Values)
		{
			value.Visible = false;
		}
		pageOf[name].Visible = true;
		rail.Selected = name;
		rail.Invalidate();
		help.Set("", "");
	}

	private Panel Page(string name, string title)
	{
		Panel panel = new Panel();
		panel.Dock = DockStyle.Fill;
		panel.AutoScroll = true;
		panel.BackColor = Look.Back;
		Look.DarkScroll(panel);
		Label caption = Look.Label("LARP SWIZZ SETTINGS", Look.Small, Look.Cyan);
		caption.Location = new Point(1, 0);
		panel.Controls.Add(caption);
		Label label = Look.Label(title, Look.Big, Look.Text);
		label.Location = new Point(0, 14);
		panel.Controls.Add(label);
		pages.Controls.Add(panel);
		pageOf[name] = panel;
		return panel;
	}

	private void Help(Control c, string title, string text)
	{
		c.Enter += delegate
		{
			help.Set(title, text);
		};
		c.MouseEnter += delegate
		{
			help.Set(title, text);
		};
	}

	// A row: the name on the left, the control at the row's right end, a line under it.
	private int Row(Panel p, int y, string label, Control c, int width)
	{
		Label label2 = Look.Label(label.ToUpperInvariant(), Look.RowFont, Look.Text);
		label2.Location = new Point(0, y + 11);
		int h = (c is ComboBox) ? 32 : 26;
		if (c is ComboBox)
		{
			width = Math.Max(width, (c is Picker) ? 300 : 260);
		}
		c.SetBounds(Look.RowW - width, y + (44 - h) / 2, width, h);
		Panel line = new Panel();
		line.BackColor = Look.Rule;
		line.SetBounds(0, y + 43, Look.RowW, 1);
		p.Controls.Add(label2);
		p.Controls.Add(c);
		p.Controls.Add(line);
		return y + 44;
	}

	// HDR: the game's settings.ini key `hdr` (the same as F10's HDR row).
	private static bool ReadHdr()
	{
		try
		{
			if (!File.Exists(Package.GameSettings))
			{
				return false;
			}
			foreach (string line in File.ReadAllLines(Package.GameSettings))
			{
				string t = line.Trim();
				if (t.StartsWith("hdr") && t.Contains("="))
				{
					string key = t.Substring(0, t.IndexOf('=')).Trim();
					if (key == "hdr")
					{
						string v = t.Substring(t.IndexOf('=') + 1).Split(';', '#')[0].Trim().ToLowerInvariant();
						return v == "on" || v == "1";
					}
				}
			}
		}
		catch
		{
		}
		return false;
	}

	// The graphics page's hdr row follows the play page's and back.
	private void WireHdr()
	{
		if (optionBoxes.TryGetValue("hdr", out var g))
		{
			g.SelectedIndexChanged += delegate
			{
				string v = (string)g.SelectedItem;
				int i = ((v == "on") ? 1 : 0);
				if (hdrBox.SelectedIndex != i)
				{
					hdrBox.SelectedIndex = i;
				}
			};
		}
	}

	// Writes the play page's HDR choice: into the hdr option where the file has one, else a line
	// under [picture] (a settings file made before the option existed), only when it is on.
	private void SaveHdr(bool afterSave)
	{
		string v = ((hdrBox.SelectedIndex == 1) ? "on" : "off");
		Option o = game.Options.FirstOrDefault((Option x) => x.Key == "hdr");
		if (!afterSave)
		{
			if (o != null && o.Value != v && !(o.Value == "default" && v == "off"))
			{
				o.Value = v;
			}
			return;
		}
		if (o != null || v == "off" || !File.Exists(Package.GameSettings))
		{
			return;
		}
		List<string> lines = new List<string>(File.ReadAllLines(Package.GameSettings));
		if (lines.Any((string l) => l.Trim().StartsWith("hdr ") || l.Trim().StartsWith("hdr=")))
		{
			return;
		}
		int at = lines.FindIndex((string l) => l.Trim() == "[picture]");
		if (at < 0)
		{
			lines.Add("[picture]");
			lines.Add("hdr = on");
		}
		else
		{
			lines.Insert(at + 1, "hdr = on");
		}
		File.WriteAllLines(Package.GameSettings, lines.ToArray());
	}

	private void BuildPlay()
	{
		Panel panel = Page("Play", "Play");
		int y = 48;
		gameBox = Look.Box();
		gameBox.Text = store.Get("game_exe", GuessGame());
		Button button = Look.Button("Change", strong: false);
		y = Row(panel, y, "Game", gameBox, 380);
		button.SetBounds(Look.RowW + 8, y - 35, 90, 26);
		panel.Controls.Add(button);
		button.Click += delegate
		{
			OpenFileDialog openFileDialog = new OpenFileDialog
			{
				Filter = "The game|game_scarlett_master.exe|Programs|*.exe"
			};
			if (openFileDialog.ShowDialog(this) == DialogResult.OK)
			{
				gameBox.Text = openFileDialog.FileName;
				SaveChoices();
			}
		};
		Help(gameBox, "Game", "Your own copy of the game: its game_scarlett_master.exe. Nothing of it is changed or copied anywhere.");
		resolutionBox = Look.Combo();
		List<string> list = new List<string>();
		list.Add("5120x2160");
		list.Add("3840x2160");
		list.Add("3840x2400");
		list.Add("7680x2160");
		list.Add("5120x1440");
		list.Add("3440x1440");
		list.Add("2880x1800");
		list.Add("2560x1600");
		list.Add("2560x1440");
		list.Add("1920x1080");
		list.Add("1664x936");
		list.Add("1280x720");
		List<string> list2 = list;
		string text = ScreenSize();
		list2.Remove(text);
		list2.Insert(0, text);
		foreach (string item2 in list2)
		{
			resolutionBox.Items.Add((item2 == text) ? (item2 + "  (your screen)") : item2);
		}
		string item = store.Get("resolution", text);
		int num = list2.IndexOf(item);
		if (num < 0)
		{
			resolutionBox.Items.Add(item);
			num = resolutionBox.Items.Count - 1;
		}
		resolutionBox.SelectedIndex = num;
		y = Row(panel, y, "Resolution", resolutionBox, 200);
		Help(resolutionBox, "Resolution", "The picture's size. Your screen's own size is the sharpest; a smaller one is faster. DLSS renders smaller and upscales to it either way.");
		windowBox = Look.Combo();
		windowBox.Items.AddRange(new object[2] { "Fullscreen (borderless)", "Window" });
		windowBox.SelectedIndex = ((!(store.Get("window", "window") == "fullscreen")) ? 1 : 0);
		y = Row(panel, y, "Display", windowBox, 200);
		Help(windowBox, "Display", "Fullscreen: the game covers your screen without a frame from the start (borderless, so Alt+Tab is instant). Window: a normal window. Alt+Enter switches between them in the game.");
		consoleBox = Look.Combo();
		consoleBox.Items.AddRange(new object[2] { "series-x", "series-s" });
		consoleBox.SelectedItem = store.Get("console", "series-x");
		if (consoleBox.SelectedIndex < 0)
		{
			consoleBox.SelectedIndex = 0;
		}
		y = Row(panel, y, "Console", consoleBox, 160);
		Help(consoleBox, "Console", "Which Xbox the game believes it runs on. Series X: the full picture. Series S: smaller budgets, for cards with 8 GB or less.");
		presetBox = Look.Combo();
		presetBox.Items.AddRange(new object[5] { "M", "L", "K", "J", "default" });
		presetBox.SelectedItem = store.Get("dlss_preset", "K");
		if (presetBox.SelectedIndex < 0)
		{
			presetBox.SelectedIndex = 0;
		}
		y = Row(panel, y, "DLSS preset", presetBox, 160);
		Help(presetBox, "DLSS preset", "NVIDIA's DLSS model. M: DLSS 4.5, NVIDIA's pick for Quality to Performance and DLAA (needs FP8: RTX 40/50 run it best). L: DLSS 4.5 for Ultra Performance. K: DLSS 4, a little faster, a little softer in motion.");
		sharpenBox = Look.Combo();
		sharpenBox.Items.AddRange(new object[2] { "NIS (NVIDIA)", "CAS (AMD)" });
		sharpenBox.SelectedIndex = ((store.Get("sharpen_mode", "nis") == "cas") ? 1 : 0);
		y = Row(panel, y, "DLSS sharpener", sharpenBox, 160);
		Help(sharpenBox, "DLSS sharpener", "Which sharpener runs on DLSS's picture, at the strength of Upscaler sharpening on the Graphics page (off there: none). NIS: NVIDIA Image Scaling. CAS: AMD's contrast-adaptive sharpening, gentler on fine detail and edges. Under FSR, FSR's own RCAS sharpens instead.");
		hdrBox = Look.Combo();
		hdrBox.Items.AddRange(new object[2] { "Off", "On" });
		hdrBox.SelectedIndex = (ReadHdr() ? 1 : 0);
		y = Row(panel, y, "HDR", hdrBox, 160);
		Help(hdrBox, "HDR", "HDR10 output on an HDR screen: the game's own HDR picture. Windows must have Use HDR on for your screen (Settings > System > Display); with it off the game stays SDR. The same as HDR in F10 (Picture), read when the game starts.");
		hdrBox.SelectedIndexChanged += delegate
		{
			if (optionBoxes.TryGetValue("hdr", out var g))
			{
				string v = ((hdrBox.SelectedIndex == 1) ? "on" : "off");
				if (g.Items.Contains(v) && (string)g.SelectedItem != v)
				{
					g.SelectedItem = v;
				}
			}
		};
		closeBox = Look.Check("Close this launcher when the game starts");
		closeBox.Checked = store.Get("close_on_start", "on") == "on";
		closeBox.Location = new Point(0, y);
		panel.Controls.Add(closeBox);
		y += 44;
		Label label = Look.Label("Picture and frame-rate options are on the Graphics page. F10 in the game shows the same options, F9 the performance panel.", Look.Small, Look.Dim);
		label.MaximumSize = new Size(640, 0);
		label.Location = new Point(0, y + 10);
		panel.Controls.Add(label);
	}

	[DllImport("user32.dll")]
	private static extern IntPtr GetDC(IntPtr window);

	[DllImport("user32.dll")]
	private static extern int ReleaseDC(IntPtr window, IntPtr dc);

	[DllImport("gdi32.dll")]
	private static extern int GetDeviceCaps(IntPtr dc, int what);

	private static string ScreenSize()
	{
		IntPtr dC = GetDC(IntPtr.Zero);
		int num = GetDeviceCaps(dC, 118);
		int num2 = GetDeviceCaps(dC, 117);
		ReleaseDC(IntPtr.Zero, dC);
		if (num <= 0 || num2 <= 0)
		{
			Rectangle bounds = Screen.PrimaryScreen.Bounds;
			num = bounds.Width;
			num2 = bounds.Height;
		}
		return num + "x" + num2;
	}

	private string Resolution()
	{
		string text = ((resolutionBox.SelectedItem == null) ? "" : resolutionBox.SelectedItem.ToString());
		int num = text.IndexOf(' ');
		if (num <= 0)
		{
			return text;
		}
		return text.Substring(0, num);
	}

	private static string GuessGame()
	{
		string path = Path.Combine(Package.Root, "game-dir.txt");
		if (File.Exists(path))
		{
			string path2 = File.ReadAllText(path).Trim();
			string text = Path.Combine(path2, "game_scarlett_master.exe");
			if (File.Exists(text))
			{
				return text;
			}
		}
		return "";
	}

	private void BuildGraphics()
	{
		Panel panel = Page("Graphics", "Graphics");
		if (!game.Load())
		{
			Label label = Look.Label("The game's settings file is made on the first start (data\\7952987A\\settings.ini). Start the game once, then this page lists every option.", Look.Body, Look.Dim);
			label.MaximumSize = new Size(640, 0);
			label.Location = new Point(0, 48);
			panel.Controls.Add(label);
			return;
		}
		int num = 48;
		string text = null;
		foreach (Option option in game.Options)
		{
			if (option.Section != text)
			{
				text = option.Section;
				Label label2 = Look.Label((text.Length == 0) ? "General" : (char.ToUpper(text[0]) + text.Substring(1)), Look.Head, Look.Cyan);
				label2.Location = new Point(0, num + 6);
				panel.Controls.Add(label2);
				num += 38;
			}
			List<string> list = new List<string>(option.Values);
			if (!list.Contains(option.Value))
			{
				list.Insert(0, option.Value);
			}
			if (list.Count == 0)
			{
				list.Add(option.Value);
			}
			ComboBox c = Picker.Numeric(list.ToArray()) ? new Picker { AsSlider = true } : Look.Combo();
			c.Items.AddRange(list.ToArray());
			c.SelectedItem = option.Value;
			Option opt = option;
			c.SelectedIndexChanged += delegate
			{
				opt.Value = (string)c.SelectedItem;
			};
			Help(c, option.Name, option.About);
			num = Row(panel, num, (option.Name.Length > 34) ? (option.Name.Substring(0, 33) + "…") : option.Name, c, 220);
			optionBoxes[option.Key] = c;
		}
		Button button = Look.Button("All to game default", strong: false);
		button.SetBounds(220, num + 8, 220, 30);
		panel.Controls.Add(button);
		button.Click += delegate
		{
			if (MessageBox.Show(this, "Set every option to default (the game's own value)?", "Larp Swizz", MessageBoxButtons.YesNo) != DialogResult.Yes)
			{
				return;
			}
			foreach (Option option2 in game.Options)
			{
				if (option2.Values.Contains("default"))
				{
					option2.Value = "default";
					optionBoxes[option2.Key].SelectedItem = "default";
				}
			}
		};
	}

	private void BuildSwizz()
	{
		Panel panel = Page("Swizz", "Swizz");
		int num = 50;
		developerBox = Look.Check("Windows Developer Mode (lets the build stop the driver's background shader work)");
		developerBox.Checked = (developerSetting = DeveloperMode());
		developerBox.Location = new Point(0, num);
		panel.Controls.Add(developerBox);
		num += 44;
		Help(developerBox, "Developer Mode", "A Windows setting (Settings, System, For developers). With it on, larp turns off the graphics driver's background shader recompiling, one cause of random hitches. Changing it asks Windows for permission once.");
		developerBox.CheckedChanged += delegate
		{
			if (developerSetting != developerBox.Checked)
			{
				if (SetDeveloperMode(developerBox.Checked))
				{
					developerSetting = developerBox.Checked;
				}
				developerSetting = DeveloperMode();
				developerBox.Checked = developerSetting;
				SetStatus("Windows Developer Mode is " + (developerSetting ? "on." : "off."), bad: false);
			}
		};
		keroseneBox = Look.Check("Kerosene menu (F5): teleports, time, weather, trainer");
		keroseneBox.Checked = File.Exists(Package.Kerosene);
		keroseneBox.Enabled = File.Exists(Package.Kerosene) || File.Exists(Package.KeroseneOff);
		if (!keroseneBox.Enabled)
		{
			keroseneBox.Text += " (not installed)";
		}
		keroseneBox.Location = new Point(0, num);
		panel.Controls.Add(keroseneBox);
		num += 44;
		Help(keroseneBox, "Kerosene", "The Kerosene mod menu (built from source). Off: its loader file in bin is renamed so the game starts without it.");
		bindFastBox = Look.Check("Bind-fast (less CPU work per draw)");
		bindFastBox.Checked = store.Get("bind_fast", "on") == "on";
		bindFastBox.Location = new Point(0, num);
		panel.Controls.Add(bindFastBox);
		num += 44;
		Help(bindFastBox, "Bind-fast", "A pipeline's bindings are noted once per list instead of checked at every draw (LARP_BIND_FAST, from SHADDER and larp-dilih).");
		hitchBox = Look.Check("Hitch logger (every frame over 50 ms in the log, with what it waited on)");
		hitchBox.Checked = store.Get("hitch_log", "off") == "on";
		hitchBox.Location = new Point(0, num);
		panel.Controls.Add(hitchBox);
		num += 44;
		Help(hitchBox, "Hitch logger", "Writes a line to logs\\play.log for each frame of 50 ms or more: textures, pipelines, the card or the game's own work. Costs next to nothing.");
		weatherBox = Look.Check("Weather fix: rain, storms and seasons come back (sov87)");
		weatherBox.Checked = store.Get("weather_fix", "on") == "on";
		weatherBox.Location = new Point(0, num);
		panel.Controls.Add(weatherBox);
		num += 44;
		Help(weatherBox, "Weather fix", "sov87's dynamic weather fix (as GimzzyLarp ships it): weather a mission or script left stuck is released, missing seasonal weather types are mapped, and the season follows the story. Game build 1.0.2.1 only; nothing is changed if the game's code differs. Off: LARP_WEATHER_FIX=0.");
		dpiBox = Look.Check("Sharp window at Windows scaling: real pixels, no stretching (test)");
		dpiBox.Checked = store.Get("dpi_aware", "off") == "on";
		dpiBox.Location = new Point(0, num);
		panel.Controls.Add(dpiBox);
		num += 44;
		Help(dpiBox, "Sharp window", "With Windows display scaling above 100 % (yours is 125 %), Windows stretches the game's window as a picture: softer, and never shown straight to the screen. On: the window uses the screen's real pixels, so it is sharp but looks smaller; choose a bigger resolution on the Play page to match. Borderless fullscreen then covers your whole screen at its real size. LARP_DPI_AWARE=1.");
		rrSpecBox = Look.Check("Ray Reconstruction: reflections by view angle (test)");
		rrSpecBox.Checked = store.Get("rr_spec_envbrdf", "off") == "on";
		rrSpecBox.Location = new Point(0, num);
		panel.Controls.Add(rrSpecBox);
		num += 44;
		Help(rrSpecBox, "RR reflections by view angle", "Only with the upscaler on dlss-rr. Gives Ray Reconstruction the surface's reflectance at the angle you see it from, as NVIDIA's guide asks, instead of the head-on value. Should even out contrast on roads, floors, walls and water seen at an angle. LARP_RR_SPEC_ENVBRDF.");
		reactiveBox = Look.Check("Particle mask for DLSS and FSR: smoke, fire, spray without blobs (test)");
		reactiveBox.Checked = store.Get("auto_reactive", "off") == "on";
		reactiveBox.Location = new Point(0, num);
		panel.Controls.Add(reactiveBox);
		num += 44;
		Help(reactiveBox, "Particle mask", "The game gives the upscaler (DLSS or FSR) no mask for its see-through particles, so it blends smoke, fire and water spray with old frames into blobs. This makes one: the picture before the particles is compared with the picture after. LARP_DLSS_AUTO_REACTIVE.");
		reactiveShowBox = Look.Check("Show the particle mask (magenta tint, for checking)");
		reactiveShowBox.Checked = store.Get("auto_reactive_show", "off") == "on";
		reactiveShowBox.Location = new Point(24, num);
		panel.Controls.Add(reactiveShowBox);
		num += 44;
		Help(reactiveShowBox, "Show the mask", "Tints what the particle mask covers in magenta, to see that it takes the smoke and spray and leaves roads, cars and buildings. Turn it off to play. LARP_DLSS_REACTIVE_SHOW.");
		precompileBox = Look.Check("Prepare shaders and pipelines before the game starts, when needed");
		precompileBox.Checked = store.Get("precompile", "on") == "on";
		precompileBox.Location = new Point(0, num);
		panel.Controls.Add(precompileBox);
		num += 52;
		Help(precompileBox, "Prepare shaders", "larp.exe precompile --if-needed: after a new build or driver it translates the game's shaders and makes every pipeline ahead, on all processors, so the game has no first-use hitches. Skipped when nothing changed.");
		ownedBox = Look.Box();
		ownedBox.Text = store.Get("owned", "");
		Label label = Look.Label("Owned add-ons", Look.Body, Look.Text);
		label.Location = new Point(0, num + 4);
		ownedBox.SetBounds(220, num, 300, 26);
		panel.Controls.Add(label);
		panel.Controls.Add(ownedBox);
		num += 44;
		Help(ownedBox, "Owned add-ons", "Store ids of add-ons on your Xbox account, separated by commas (LARP_OWNED). 9PN4LLBR8RCH: the Ultimate Edition upgrade.");
	}

	private void BuildTools()
	{
		Panel panel = Page("Tools", "Tools");
		int y = 50;
		Button button = ToolButton(panel, ref y, "Prepare shaders now", "Runs the shader and pipeline preparation by itself (only what changed).");
		button.Click += delegate
		{
			SaveChoices();
			RunPrecompile(null);
		};
		Button button2 = ToolButton(panel, ref y, "Open the logs folder", "The game's output of the last start is logs\\play.log.");
		button2.Click += delegate
		{
			Directory.CreateDirectory(Package.Logs);
			Process.Start("explorer.exe", "\"" + Package.Logs + "\"");
		};
		Button button3 = ToolButton(panel, ref y, "Zip logs for a bug report", "Packs the logs and the settings into one zip on your desktop, with your Windows user name taken out of every line.");
		button3.Click += delegate
		{
			ZipLogs();
		};
		Button button4 = ToolButton(panel, ref y, "Open the Larp Swizz folder", "Where this launcher, bin, data and logs are.");
		button4.Click += delegate
		{
			Process.Start("explorer.exe", "\"" + Package.Root + "\"");
		};
		Button button5 = ToolButton(panel, ref y, "Desktop shortcut", "Puts a shortcut to this launcher on your desktop.");
		button5.Click += delegate
		{
			MakeShortcut();
		};
		updates = ToolButton(panel, ref y, "Check for updates", "A newer Larp Swizz, checked against the publisher's signature first. Saves, shaders, settings and keybinds are kept.");
		updates.Click += delegate
		{
			CheckUpdates(quiet: false);
		};
		Label label = Look.Label("Extra settings for tests (LARP_NAME=value; ...)", Look.Body, Look.Text);
		label.Location = new Point(0, y + 10);
		panel.Controls.Add(label);
		y += 38;
		extraBox = Look.Box();
		extraBox.Text = store.Get("extra_env", "");
		extraBox.SetBounds(0, y, 600, 26);
		panel.Controls.Add(extraBox);
		y += 34;
		Help(extraBox, "Extra settings", "Larp's own switches for a test run, as NAME=value separated by semicolons, e.g. LARP_CARD_TIMES=1. Only LARP_ names are taken. Leave empty to play normally.");
	}

	private void CheckUpdates(bool quiet)
	{
		if (updating)
		{
			return;
		}
		string root = Package.Root;
		string url = Updater.FeedUrl(root);
		if (url == null)
		{
			if (!quiet)
			{
				SetStatus("No update link is set for this package.", bad: true);
			}
			return;
		}
		Version have = Updater.Installed(root);
		if (!quiet)
		{
			SetStatus("Updates: checking...", bad: false);
		}
		Thread thread = new Thread((ThreadStart)delegate
		{
			UpdateInfo u = null;
			string error = null;
			try
			{
				u = Updater.Fetch(url);
			}
			catch (Exception ex)
			{
				error = ex.Message;
			}
			try
			{
				BeginInvoke((Action)delegate
				{
					if (error != null)
					{
						if (!quiet)
						{
							SetStatus("Updates: could not check (" + error + ").", bad: true);
						}
					}
					else if (u.Version <= have)
					{
						if (!quiet)
						{
							SetStatus(string.Concat("Updates: you have the latest (", have, ")."), bad: false);
						}
					}
					else
					{
						updates.Text = "Update ready!";
						SetStatus(string.Concat("Update ", u.Version, " is ready: Tools > Update ready!"), bad: false);
						if (!quiet)
						{
							string text = ((u.Notes.Length > 0) ? ("\r\n\r\nWhat's new:\r\n" + u.Notes) : "");
							if (MessageBox.Show(this, string.Concat("Version ", u.Version, " is ready (you have ", (have.Major == 0) ? "an older one" : have.ToString(), "). Download ", u.Size / 1048576, " MB and install it now?", text, "\r\n\r\nYour saves, shader cache, settings and keybinds are kept. The launcher restarts when it is done."), "Larp Swizz update", MessageBoxButtons.YesNo) == DialogResult.Yes)
							{
								InstallUpdate(root, u);
							}
						}
					}
				});
			}
			catch (InvalidOperationException)
			{
			}
		});
		thread.IsBackground = true;
		thread.Start();
	}

	private void InstallUpdate(string root, UpdateInfo u)
	{
		if (precompile != null || Updater.GameRunning())
		{
			SetStatus("Close the game (and let the shader preparation finish) first, then press the button again.", bad: true);
			return;
		}
		updating = true;
		Button button = start;
		bool enabled = (updates.Enabled = false);
		button.Enabled = enabled;
		string zip = Path.Combine(Path.GetTempPath(), "larpswizz-update", string.Concat("package-", u.Version, ".zip"));
		string launcher = Application.ExecutablePath;
		Thread thread = new Thread((ThreadStart)delegate
		{
			string error = null;
			string next = null;
			try
			{
				Updater.Download(u, zip, delegate(int pct)
				{
					BeginInvoke((Action)delegate
					{
						SetStatus(string.Concat("Update ", u.Version, ": downloading ", pct, "%"), bad: false);
					});
				});
				next = Updater.Install(root, zip, launcher, u.Version, delegate(int pct)
				{
					BeginInvoke((Action)delegate
					{
						SetStatus(string.Concat("Update ", u.Version, ": installing ", pct, "%"), bad: false);
					});
				});
			}
			catch (Exception ex)
			{
				error = ex.Message;
			}
			try
			{
				File.Delete(zip);
			}
			catch (Exception)
			{
			}
			BeginInvoke((Action)delegate
			{
				updating = false;
				Button button2 = start;
				bool enabled2 = (updates.Enabled = true);
				button2.Enabled = enabled2;
				if (error != null)
				{
					SetStatus("Update not installed, nothing was changed: " + error, bad: true);
					return;
				}
				SetStatus(string.Concat("Updated to ", u.Version, "."), bad: false);
				SaveChoices();
				string text = next ?? launcher;
				try
				{
					Process.Start(new ProcessStartInfo(text, "--updated")
					{
						WorkingDirectory = Path.GetDirectoryName(text)
					});
					Close();
				}
				catch (Exception)
				{
					SetStatus(string.Concat("Updated to ", u.Version, ". Start larpswizz.exe again to use the new launcher."), bad: false);
				}
			});
		});
		thread.IsBackground = true;
		thread.Start();
	}

	private Button ToolButton(Panel p, ref int y, string text, string about)
	{
		Button button = Look.Button(text, strong: false);
		button.SetBounds(0, y, 280, 36);
		Label label = Look.Label(about, Look.Small, Look.Dim);
		label.MaximumSize = new Size(420, 0);
		label.Location = new Point(296, y + 9);
		p.Controls.Add(button);
		p.Controls.Add(label);
		y += 50;
		return button;
	}

	private void BuildAbout()
	{
		Panel panel = Page("About", "About");
		string text = (File.Exists(Path.Combine(Package.Root, "version.txt")) ? File.ReadAllText(Path.Combine(Package.Root, "version.txt")).Trim() : "");
		string text2 = "Larp Swizz " + text + "\r\n\r\nThis is a Frankenstein build: pieces of many people's work stitched together and kept alive. Credits to everyone whose work is in it:\r\n\r\nCNF \u00b7 gamingwithhomie (larp) \u00b7 Marvisak (VIctory) \u00b7 DropItLikeItsHot / RicerBoy \u00b7 Nerr \u00b7 Darner (tyr0nsur, TrustNo1, cafe) \u00b7 Gimzzy \u00b7 shadder6 (SHADDER) \u00b7 larp-dilih \u00b7 AvixWinner (larp-winner) \u00b7 Yahiake \u00b7 hunch (harp) \u00b7 skuza-oss (VODKA) \u00b7 fixafail (Legend) \u00b7 cuddlyblanket (larp-frontier) \u00b7 SenorFinn (Golden Hour) \u00b7 sov87 \u00b7 zeldapkmn \u00b7 ZiZc3 (VI-Patch) \u00b7 iPixzl \u00b7 SFL-Larp \u00b7 brunofgmag \u00b7 ZerefDragnee1l \u00b7 yyc160 \u00b7 LarpCity's contributors \u00b7 ACDevkit (Kerosene) \u00b7 AMD and NVIDIA's open SDKs.\r\n\r\nCREDITS.md in this folder says which part came from whom. GPL-3.0-or-later. No game files are included: you need your own copy of the game. Not affiliated with or endorsed by the game's publisher, Microsoft, NVIDIA or AMD.";
		Label label = Look.Label(text2, Look.Body, Look.Text);
		label.MaximumSize = new Size(680, 0);
		label.Location = new Point(0, 50);
		panel.Controls.Add(label);
		Button button = Look.Button("Open CREDITS.md", strong: false);
		button.SetBounds(0, 50 + label.GetPreferredSize(new Size(680, 0)).Height + 18, 200, 34);
		panel.Controls.Add(button);
		button.Click += delegate
		{
			string text3 = Path.Combine(Package.Root, "CREDITS.md");
			if (File.Exists(text3))
			{
				Process.Start("notepad.exe", "\"" + text3 + "\"");
			}
		};
	}

	private void BuildOverlay()
	{
		overlay = new Panel();
		overlay.Dock = DockStyle.Fill;
		overlay.BackColor = Look.Back;
		overlay.Visible = false;
		overlayTitle = Look.Label("PREPARING", Look.Title, Look.Pink);
		overlayTitle.Location = new Point(40, 60);
		overlayLine = Look.Label("", Look.Body, Look.Text);
		overlayLine.Location = new Point(44, 160);
		overlayBar = new ProgressBar();
		overlayBar.SetBounds(44, 124, 600, 22);
		overlayBar.Maximum = 1000;
		Button button = Look.Button("Skip", strong: false);
		button.SetBounds(44, 200, 120, 34);
		button.Click += delegate
		{
			skipped = true;
			try
			{
				if (precompile != null && !precompile.HasExited)
				{
					precompile.Kill();
				}
			}
			catch
			{
			}
		};
		Label label = Look.Label("Only after a new build or driver. Skip: the game makes what is missing while it plays (with some first-use hitches).", Look.Small, Look.Dim);
		label.MaximumSize = new Size(620, 0);
		label.Location = new Point(44, 250);
		overlay.Controls.AddRange(new Control[5] { overlayTitle, overlayBar, overlayLine, button, label });
		pages.Controls.Add(overlay);
		overlay.BringToFront();
	}

	private void RunPrecompile(Action then)
	{
		string text = gameBox.Text.Trim();
		if (!CheckGame(text))
		{
			return;
		}
		StringBuilder stringBuilder = new StringBuilder("precompile --if-needed");
		string[] array = new string[4]
		{
			"shaders.rpf",
			Path.GetFileName(text),
			"XboxBvhBuilder.dll",
			"amd_fidelityfx_upscaler_xbox.dll"
		};
		foreach (string path in array)
		{
			string text2 = Path.Combine(Path.GetDirectoryName(text), path);
			if (File.Exists(text2))
			{
				stringBuilder.Append(" \"").Append(text2).Append("\"");
			}
		}
		ProcessStartInfo processStartInfo = new ProcessStartInfo(Package.Larp, stringBuilder.ToString());
		processStartInfo.UseShellExecute = false;
		processStartInfo.CreateNoWindow = true;
		processStartInfo.WorkingDirectory = Package.Root;
		processStartInfo.RedirectStandardError = true;
		processStartInfo.RedirectStandardOutput = true;
		processStartInfo.StandardErrorEncoding = Encoding.UTF8;
		processStartInfo.StandardOutputEncoding = Encoding.UTF8;
		Environment(processStartInfo);
		Directory.CreateDirectory(Package.Logs);
		StreamWriter told = new StreamWriter(Path.Combine(Package.Logs, "precompile.log"), append: false, new UTF8Encoding(encoderShouldEmitUTF8Identifier: false));
		skipped = false;
		overlay.Visible = true;
		overlay.BringToFront();
		start.Enabled = false;
		overlayTitle.Text = "PREPARING";
		overlayLine.Text = "Checking what changed...";
		overlayBar.Value = 0;
		try
		{
			precompile = Process.Start(processStartInfo);
		}
		catch (Exception ex)
		{
			told.Dispose();
			overlay.Visible = false;
			start.Enabled = true;
			SetStatus("larp.exe precompile could not start: " + ex.Message, bad: true);
			return;
		}
		Process proc = precompile;
		proc.OutputDataReceived += delegate(object s, DataReceivedEventArgs e)
		{
			if (e.Data != null)
			{
				lock (told)
				{
					told.WriteLine(e.Data);
				}
			}
		};
		proc.BeginOutputReadLine();
		Thread thread = new Thread((ThreadStart)delegate
		{
			StringBuilder stringBuilder2 = new StringBuilder();
			int num;
			while ((num = proc.StandardError.Read()) >= 0)
			{
				if (num == 13 || num == 10)
				{
					string text3 = stringBuilder2.ToString();
					stringBuilder2.Length = 0;
					if (text3.Length != 0)
					{
						Match match = Bar.Match(text3);
						if (match.Success)
						{
							long num2 = long.Parse(match.Groups[2].Value);
							long num3 = Math.Max(1L, long.Parse(match.Groups[3].Value));
							string value2 = match.Groups[1].Value;
							string text4 = ((match.Groups[5].Value == "0") ? "" : (match.Groups[5].Value + ":")) + match.Groups[6].Value + ":" + match.Groups[7].Value;
							string shown2 = $"{value2}: {num2:N0} of {num3:N0}   {match.Groups[4].Value} a second   {text4} left";
							int value = (int)(num2 * 1000 / num3);
							BeginInvoke((Action)delegate
							{
								overlayBar.Value = Math.Min(1000, value);
								overlayLine.Text = shown2;
							});
						}
						else
						{
							lock (told)
							{
								told.WriteLine(text3);
							}
							string shown = ((text3.Length > 110) ? (text3.Substring(0, 110) + "…") : text3);
							BeginInvoke((Action)delegate
							{
								overlayLine.Text = shown;
							});
						}
					}
				}
				else
				{
					stringBuilder2.Append((char)num);
				}
			}
			proc.WaitForExit();
			int code = proc.ExitCode;
			lock (told)
			{
				told.Dispose();
			}
			BeginInvoke((Action)delegate
			{
				overlay.Visible = false;
				start.Enabled = true;
				precompile = null;
				if (skipped)
				{
					SetStatus("Preparation skipped.", bad: false);
				}
				else if (code == 0)
				{
					SetStatus("Shaders and pipelines are ready.", bad: false);
				}
				else
				{
					SetStatus("The preparation ended with code " + code + " (logs\\precompile.log); the game makes what is missing itself.", bad: true);
				}
				if (then != null)
				{
					then();
				}
			});
		});
		thread.IsBackground = true;
		thread.Start();
	}

	private void Start()
	{
		SaveChoices();
		string exe = gameBox.Text.Trim();
		if (CheckGame(exe))
		{
			if (precompileBox.Checked)
			{
				RunPrecompile(Launch);
			}
			else
			{
				Launch();
			}
		}
	}

	private bool CheckGame(string exe)
	{
		if (!File.Exists(Package.Larp))
		{
			SetStatus("larp.exe was not found in the bin folder beside this launcher.", bad: true);
			return false;
		}
		if (!File.Exists(exe))
		{
			Show("Play");
			SetStatus("Choose your game_scarlett_master.exe first (Play page).", bad: true);
			return false;
		}
		return true;
	}

	private void Launch()
	{
		string text = gameBox.Text.Trim();
		Directory.CreateDirectory(Package.Logs);
		string text2 = Path.Combine(Package.Logs, "play.log");
		try
		{
			for (int num = 2; num >= 1; num--)
			{
				string text3 = text2 + "." + num;
				string text4 = text2 + "." + (num + 1);
				if (File.Exists(text3))
				{
					if (File.Exists(text4))
					{
						File.Delete(text4);
					}
					File.Move(text3, text4);
				}
			}
			if (File.Exists(text2))
			{
				if (File.Exists(text2 + ".1"))
				{
					File.Delete(text2 + ".1");
				}
				File.Move(text2, text2 + ".1");
			}
		}
		catch (Exception)
		{
		}
		string arguments = string.Concat("/c \"\"", Package.Larp, "\" run \"", text, "\" --console ", consoleBox.SelectedItem, " --execute -- -skipToIIS > \"", text2, "\" 2>&1\"");
		ProcessStartInfo processStartInfo = new ProcessStartInfo("cmd.exe", arguments);
		processStartInfo.UseShellExecute = false;
		processStartInfo.CreateNoWindow = true;
		processStartInfo.WorkingDirectory = Package.Root;
		Environment(processStartInfo);
		try
		{
			Process.Start(processStartInfo);
		}
		catch (Exception ex2)
		{
			SetStatus("The game could not start: " + ex2.Message, bad: true);
			return;
		}
		SetStatus("Starting the game... (its output: logs\\play.log)", bad: false);
		if (closeBox.Checked)
		{
			System.Windows.Forms.Timer t = new System.Windows.Forms.Timer();
			t.Interval = 2500;
			t.Tick += delegate
			{
				t.Stop();
				Close();
			};
			t.Start();
		}
	}

	private void Environment(ProcessStartInfo i)
	{
		List<string> list = new List<string>();
		foreach (DictionaryEntry environmentVariable in i.EnvironmentVariables)
		{
			if (environmentVariable.Key.ToString().StartsWith("LARP_", StringComparison.OrdinalIgnoreCase))
			{
				list.Add(environmentVariable.Key.ToString());
			}
		}
		foreach (string item in list)
		{
			i.EnvironmentVariables.Remove(item);
		}
		Dictionary<string, string> dictionary = new Dictionary<string, string>();
		dictionary["LARP_CACHE_DIR"] = Package.Cache;
		dictionary["LARP_DATA_DIR"] = Package.Data;
		if (Directory.Exists(Path.Combine(Package.Bin, "dlss")))
		{
			dictionary["LARP_DLSS_PATH"] = Path.Combine(Package.Bin, "dlss");
		}
		if (Directory.Exists(Path.Combine(Package.Bin, "fsr")))
		{
			dictionary["LARP_FSR_PATH"] = Path.Combine(Package.Bin, "fsr");
		}
		string text = (string)presetBox.SelectedItem;
		if (text != "default")
		{
			dictionary["LARP_DLSS_PRESET"] = text;
		}
		if (sharpenBox.SelectedIndex == 1)
		{
			dictionary["LARP_SHARPEN_MODE"] = "cas";
		}
		string text2 = Path.Combine(Package.Root, "bindings.ini");
		if (File.Exists(text2))
		{
			dictionary["LARP_MNK_BINDINGS"] = text2;
		}
		dictionary["LARP_NO_VIGNETTE"] = "1";
		string text3 = ownedBox.Text.Replace(" ", "").Trim();
		if (text3.Length > 0)
		{
			dictionary["LARP_OWNED"] = text3;
		}
		dictionary["LARP_PIPELINE_PRELOAD"] = "all";
		if (Regex.IsMatch(Resolution(), "^\\d+x\\d+$"))
		{
			dictionary["LARP_RESOLUTION"] = Resolution();
		}
		dictionary["LARP_WINDOW"] = ((windowBox.SelectedIndex == 0) ? "fullscreen" : "window");
		dictionary["LARP_TILED_SHADOWS"] = "pairs";
		dictionary["LARP_BIND_FAST"] = (bindFastBox.Checked ? "1" : "0");
		if (rrSpecBox.Checked)
		{
			dictionary["LARP_RR_SPEC_ENVBRDF"] = "1";
		}
		if (reactiveBox.Checked)
		{
			dictionary["LARP_DLSS_AUTO_REACTIVE"] = "1";
		}
		if (!weatherBox.Checked)
		{
			dictionary["LARP_WEATHER_FIX"] = "0";
		}
		if (dpiBox.Checked)
		{
			dictionary["LARP_DPI_AWARE"] = "1";
		}
		if (reactiveBox.Checked && reactiveShowBox.Checked)
		{
			dictionary["LARP_DLSS_REACTIVE_SHOW"] = "1";
		}
		if (hitchBox.Checked)
		{
			dictionary["LARP_HITCH_LOG"] = "50";
			dictionary["LARP_HOST_STALL"] = "report";
		}
		string[] array = ((extraBox == null) ? "" : extraBox.Text).Split(';');
		foreach (string text4 in array)
		{
			int num = text4.IndexOf('=');
			if (num > 0)
			{
				string text5 = text4.Substring(0, num).Trim();
				string value = text4.Substring(num + 1).Trim();
				if (text5.StartsWith("LARP_", StringComparison.OrdinalIgnoreCase))
				{
					dictionary[text5.ToUpperInvariant()] = value;
				}
			}
		}
		foreach (KeyValuePair<string, string> item2 in dictionary)
		{
			i.EnvironmentVariables[item2.Key] = item2.Value;
		}
	}

	private void SaveChoices()
	{
		store.Set("game_exe", gameBox.Text.Trim());
		store.Set("resolution", Resolution());
		store.Set("window", (windowBox.SelectedIndex == 0) ? "fullscreen" : "window");
		store.Set("console", (string)consoleBox.SelectedItem);
		store.Set("dlss_preset", (string)presetBox.SelectedItem);
		store.Set("sharpen_mode", (sharpenBox.SelectedIndex == 1) ? "cas" : "nis");
		store.Set("close_on_start", closeBox.Checked ? "on" : "off");
		store.Set("bind_fast", bindFastBox.Checked ? "on" : "off");
		store.Set("hitch_log", hitchBox.Checked ? "on" : "off");
		store.Set("rr_spec_envbrdf", rrSpecBox.Checked ? "on" : "off");
		store.Set("auto_reactive", reactiveBox.Checked ? "on" : "off");
		store.Set("weather_fix", weatherBox.Checked ? "on" : "off");
		store.Set("dpi_aware", dpiBox.Checked ? "on" : "off");
		store.Set("extra_env", extraBox.Text.Trim());
		store.Set("auto_reactive_show", reactiveShowBox.Checked ? "on" : "off");
		store.Set("precompile", precompileBox.Checked ? "on" : "off");
		store.Set("owned", ownedBox.Text.Replace(" ", "").Trim());
		try
		{
			store.Save();
		}
		catch (Exception ex)
		{
			SetStatus("LarpSwizz.ini not saved: " + ex.Message, bad: true);
		}
		SaveHdr(afterSave: false);
		if (game.Options.Count > 0)
		{
			try
			{
				game.Save();
			}
			catch (Exception ex2)
			{
				SetStatus("settings.ini not saved (is the game running?): " + ex2.Message, bad: true);
			}
		}
		try
		{
			SaveHdr(afterSave: true);
		}
		catch (Exception ex3)
		{
			SetStatus("settings.ini not saved (is the game running?): " + ex3.Message, bad: true);
		}
		try
		{
			if (!keroseneBox.Enabled)
			{
				return;
			}
			if (keroseneBox.Checked && !File.Exists(Package.Kerosene) && File.Exists(Package.KeroseneOff))
			{
				File.Move(Package.KeroseneOff, Package.Kerosene);
			}
			if (!keroseneBox.Checked && File.Exists(Package.Kerosene))
			{
				if (File.Exists(Package.KeroseneOff))
				{
					File.Delete(Package.KeroseneOff);
				}
				File.Move(Package.Kerosene, Package.KeroseneOff);
			}
		}
		catch (Exception ex3)
		{
			SetStatus("Kerosene not switched (is the game running?): " + ex3.Message, bad: true);
		}
	}

	private static bool DeveloperMode()
	{
		try
		{
			using RegistryKey registryKey = RegistryKey.OpenBaseKey(RegistryHive.LocalMachine, RegistryView.Registry64).OpenSubKey("SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\AppModelUnlock");
			object obj = registryKey?.GetValue("AllowDevelopmentWithoutDevLicense");
			return obj is int && (int)obj == 1;
		}
		catch
		{
			return false;
		}
	}

	private bool SetDeveloperMode(bool on)
	{
		try
		{
			ProcessStartInfo processStartInfo = new ProcessStartInfo("reg.exe", "add \"HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\AppModelUnlock\" /t REG_DWORD /f /v AllowDevelopmentWithoutDevLicense /d " + (on ? "1" : "0"));
			processStartInfo.UseShellExecute = true;
			processStartInfo.Verb = "runas";
			processStartInfo.WindowStyle = ProcessWindowStyle.Hidden;
			using (Process process = Process.Start(processStartInfo))
			{
				process.WaitForExit();
			}
			return true;
		}
		catch (Exception ex)
		{
			SetStatus("Developer Mode not changed: " + ex.Message + ". Settings > System > For developers turns it on too.", bad: true);
			return false;
		}
	}

	public string Describe()
	{
		return "kerosene=" + keroseneBox.Checked + " enabled=" + keroseneBox.Enabled + " bindfast=" + bindFastBox.Checked + " dev=" + developerBox.Checked + " hitch=" + hitchBox.Checked + " precompile=" + precompileBox.Checked + " close=" + closeBox.Checked + " options=" + game.Options.Count;
	}

	private void SetStatus(string text, bool bad)
	{
		status.ForeColor = (bad ? Look.Orange : Look.Cyan);
		status.Text = text;
	}

	private void ZipLogs()
	{
		try
		{
			string userName = System.Environment.UserName;
			string folderPath = System.Environment.GetFolderPath(System.Environment.SpecialFolder.UserProfile);
			string text = Path.Combine(System.Environment.GetFolderPath(System.Environment.SpecialFolder.DesktopDirectory), "larpswizz-logs-" + DateTime.Now.ToString("yyyyMMdd-HHmm") + ".zip");
			if (File.Exists(text))
			{
				File.Delete(text);
			}
			List<string> list = new List<string>();
			if (Directory.Exists(Package.Logs))
			{
				list.AddRange((from f in Directory.GetFiles(Package.Logs, "*.log")
					where new FileInfo(f).Length < 209715200
					orderby File.GetLastWriteTime(f) descending
					select f).Take(4));
			}
			if (File.Exists(Package.GameSettings))
			{
				list.Add(Package.GameSettings);
			}
			string text2 = Path.Combine(Package.Root, "LarpSwizz.ini");
			if (File.Exists(text2))
			{
				list.Add(text2);
			}
			using (ZipArchive zipArchive = ZipFile.Open(text, ZipArchiveMode.Create))
			{
				foreach (string item in list)
				{
					string text3;
					using (FileStream stream = new FileStream(item, FileMode.Open, FileAccess.Read, FileShare.ReadWrite))
					{
						using StreamReader streamReader = new StreamReader(stream);
						text3 = streamReader.ReadToEnd();
					}
					text3 = text3.Replace(folderPath, "%USERPROFILE%");
					if (userName.Length >= 3)
					{
						text3 = Regex.Replace(text3, Regex.Escape(userName), "<user>", RegexOptions.IgnoreCase);
					}
					ZipArchiveEntry zipArchiveEntry = zipArchive.CreateEntry(Path.GetFileName(item));
					using StreamWriter streamWriter = new StreamWriter(zipArchiveEntry.Open(), new UTF8Encoding(encoderShouldEmitUTF8Identifier: false));
					streamWriter.Write(text3);
				}
			}
			SetStatus("Logs zipped to your desktop: " + Path.GetFileName(text) + " (your user name taken out).", bad: false);
			Process.Start("explorer.exe", "/select,\"" + text + "\"");
		}
		catch (Exception ex)
		{
			SetStatus("Logs not zipped: " + ex.Message, bad: true);
		}
	}

	private void MakeShortcut()
	{
		try
		{
			string text = Path.Combine(System.Environment.GetFolderPath(System.Environment.SpecialFolder.DesktopDirectory), "Larp Swizz.lnk");
			Type typeFromProgID = Type.GetTypeFromProgID("WScript.Shell");
			object target = Activator.CreateInstance(typeFromProgID);
			object obj = typeFromProgID.InvokeMember("CreateShortcut", BindingFlags.InvokeMethod, null, target, new object[1] { text });
			Type type = obj.GetType();
			type.InvokeMember("TargetPath", BindingFlags.SetProperty, null, obj, new object[1] { Application.ExecutablePath });
			type.InvokeMember("WorkingDirectory", BindingFlags.SetProperty, null, obj, new object[1] { Package.Root });
			type.InvokeMember("Save", BindingFlags.InvokeMethod, null, obj, null);
			SetStatus("Shortcut put on your desktop.", bad: false);
		}
		catch (Exception ex)
		{
			SetStatus("Shortcut not made: " + ex.Message, bad: true);
		}
	}
}
