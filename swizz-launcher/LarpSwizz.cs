// Larp Swizz launcher: its own code (swizz, 2026), GPL-3.0-or-later like the rest of the package.
//
// One window: pick the game once, set the picture (every option of data\7952987A\settings.ini, read from the
// file with its own descriptions), the Swizz switches, then START: the shaders and pipelines are prepared
// when something changed (larp.exe precompile --if-needed, progress shown here), then larp.exe runs the game
// with its output in logs\play.log.
//
// Built by build.cmd with the C# compiler every Windows 10/11 has (.NET Framework 4, C# 5 syntax only).

using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Windows.Forms;

[assembly: System.Reflection.AssemblyTitle("Larp Swizz")]
[assembly: System.Reflection.AssemblyProduct("Larp Swizz")]
[assembly: System.Reflection.AssemblyVersion("1.1.0.0")]

namespace LarpSwizz
{
    static class Program
    {
        [STAThread]
        static void Main()
        {
            Application.EnableVisualStyles();
            Application.SetCompatibleTextRenderingDefault(false);
            string[] args = System.Environment.GetCommandLineArgs();
            int icon = Array.IndexOf(args, "--badge");
            if (icon > 0 && icon + 1 < args.Length)
            {
                using (Bitmap b = new Bitmap(256, 256))
                using (Graphics g = Graphics.FromImage(b))
                {
                    g.SmoothingMode = SmoothingMode.AntiAlias; g.Clear(Color.Transparent);
                    Badge.Draw(g, new RectangleF(4, 4, 248, 248));
                    b.Save(args[icon + 1], System.Drawing.Imaging.ImageFormat.Png);
                }
                return;
            }
            int snap = Array.IndexOf(args, "--snap");
            if (snap > 0 && snap + 1 < args.Length)
            {
                // A picture of the window for the docs, drawn off screen without taking the focus.
                MainForm f = new MainForm();
                f.Quiet = true; f.StartPosition = FormStartPosition.Manual; f.Location = new Point(-8000, 0);
                f.Show();
                Application.DoEvents();
                using (Bitmap b = new Bitmap(f.Width, f.Height))
                {
                    f.DrawToBitmap(b, new Rectangle(0, 0, f.Width, f.Height));
                    b.Save(args[snap + 1], System.Drawing.Imaging.ImageFormat.Png);
                }
                File.WriteAllText(args[snap + 1] + ".txt", f.Describe());
                return;
            }
            Application.Run(new MainForm());
        }
    }

    // ---------------------------------------------------------------- look

    static class Look
    {
        public static readonly Color Back = Color.FromArgb(6, 8, 6);
        public static readonly Color Panel = Color.FromArgb(14, 18, 14);
        public static readonly Color Field = Color.FromArgb(24, 31, 24);
        public static readonly Color Line = Color.FromArgb(44, 62, 40);
        public static readonly Color Text = Color.FromArgb(232, 242, 228);
        public static readonly Color Dim = Color.FromArgb(138, 158, 132);
        public static readonly Color Pink = Color.FromArgb(16, 124, 16);      // the accent: deep green
        public static readonly Color PinkHover = Color.FromArgb(52, 160, 28);
        public static readonly Color Orange = Color.FromArgb(255, 170, 60);
        public static readonly Color Cyan = Color.FromArgb(158, 232, 20);     // lime, for headings and good news
        public static readonly Font Title = new Font("Segoe UI", 22f, FontStyle.Bold);
        public static readonly Font Head = new Font("Segoe UI Semibold", 11f);
        public static readonly Font Body = new Font("Segoe UI", 9.5f);
        public static readonly Font Small = new Font("Segoe UI", 8.5f);
        public static readonly Font Mono = new Font("Consolas", 9f);
        public static readonly Font Big = new Font("Segoe UI", 15f, FontStyle.Bold);

        public static Label Label(string text, Font font, Color color)
        {
            Label l = new Label();
            l.Text = text; l.Font = font; l.ForeColor = color; l.BackColor = Color.Transparent; l.AutoSize = true;
            return l;
        }

        public static Button Button(string text, bool strong)
        {
            Button b = new Button();
            b.Text = text; b.FlatStyle = FlatStyle.Flat; b.Cursor = Cursors.Hand;
            b.Font = strong ? Big : Body;
            b.ForeColor = strong ? Color.White : Text;
            b.BackColor = strong ? Pink : Field;
            b.FlatAppearance.BorderColor = strong ? Pink : Line;
            b.FlatAppearance.MouseOverBackColor = strong ? PinkHover : Line;
            b.FlatAppearance.BorderSize = 1;
            return b;
        }

        public static ComboBox Combo()
        {
            ComboBox c = new ComboBox();
            c.DropDownStyle = ComboBoxStyle.DropDownList; c.FlatStyle = FlatStyle.Flat;
            c.BackColor = Field; c.ForeColor = Text; c.Font = Body;
            c.DrawMode = DrawMode.OwnerDrawFixed; c.ItemHeight = 20;
            c.DrawItem += delegate (object s, DrawItemEventArgs e)
            {
                bool on = (e.State & DrawItemState.Selected) != 0 && (e.State & DrawItemState.ComboBoxEdit) == 0;
                using (SolidBrush back = new SolidBrush(on ? Pink : Field)) e.Graphics.FillRectangle(back, e.Bounds);
                if (e.Index >= 0)
                    TextRenderer.DrawText(e.Graphics, c.Items[e.Index].ToString(), Body, e.Bounds, on ? Color.White : Text,
                        TextFormatFlags.VerticalCenter | TextFormatFlags.Left | TextFormatFlags.EndEllipsis);
            };
            return c;
        }

        public static TextBox Box()
        {
            TextBox t = new TextBox();
            t.BorderStyle = BorderStyle.FixedSingle; t.BackColor = Field; t.ForeColor = Text; t.Font = Body;
            return t;
        }

        public static CheckBox Check(string text)
        {
            CheckBox c = new Toggle();
            c.Text = text; c.Font = Body; c.ForeColor = Text; c.BackColor = Back; c.Cursor = Cursors.Hand;
            c.AutoSize = false;
            c.Size = new Size(TextRenderer.MeasureText(text, Body).Width + 40, 28);
            c.TextChanged += delegate { c.Width = TextRenderer.MeasureText(c.Text, Body).Width + 40; };
            return c;
        }
    }

    // A switch drawn here: a box, green with a black check when on.
    class Toggle : CheckBox
    {
        bool hover;

        public Toggle()
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, true);
        }

        protected override void OnMouseEnter(EventArgs e) { hover = true; Invalidate(); base.OnMouseEnter(e); }
        protected override void OnMouseLeave(EventArgs e) { hover = false; Invalidate(); base.OnMouseLeave(e); }
        protected override void OnCheckedChanged(EventArgs e) { Invalidate(); base.OnCheckedChanged(e); }
        protected override void OnEnabledChanged(EventArgs e) { Invalidate(); base.OnEnabledChanged(e); }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            g.Clear(Parent != null ? Parent.BackColor : Look.Back);
            g.SmoothingMode = SmoothingMode.AntiAlias;
            Rectangle box = new Rectangle(1, (Height - 20) / 2, 20, 20);
            Color fill = !Enabled ? Look.Field : Checked ? (hover ? Look.PinkHover : Look.Pink) : Look.Field;
            using (SolidBrush b = new SolidBrush(fill)) g.FillRectangle(b, box);
            using (Pen edge = new Pen(Checked ? Look.Cyan : (hover ? Look.Cyan : Look.Line), 1.5f)) g.DrawRectangle(edge, box);
            if (Checked)
                using (Pen tick = new Pen(Color.White, 2.6f))
                {
                    tick.StartCap = LineCap.Round; tick.EndCap = LineCap.Round; tick.LineJoin = LineJoin.Round;
                    g.DrawLines(tick, new Point[] { new Point(box.X + 5, box.Y + 10), new Point(box.X + 9, box.Y + 14), new Point(box.X + 15, box.Y + 6) });
                }
            TextRenderer.DrawText(g, Text, Font, new Rectangle(30, 0, Width - 30, Height), Enabled ? Look.Text : Look.Dim,
                TextFormatFlags.VerticalCenter | TextFormatFlags.Left);
        }
    }

    // ---------------------------------------------------------------- the package

    // Where things are: the launcher sits in the package folder, larp.exe in bin\ beside it.
    static class Package
    {
        public static readonly string Root = AppDomain.CurrentDomain.BaseDirectory.TrimEnd('\\');
        public static string Bin { get { return Path.Combine(Root, "bin"); } }
        public static string Larp { get { return Path.Combine(Bin, "larp.exe"); } }
        public static string Logs { get { return Path.Combine(Root, "logs"); } }
        public static string Data { get { return Path.Combine(Root, "data"); } }
        public static string Cache { get { return Path.Combine(Root, "cache"); } }
        public static string GameSettings { get { return Path.Combine(Data, "7952987A", "settings.ini"); } }
        public static string Kerosene { get { return Path.Combine(Bin, "xinput1_4.dll"); } }
        public static string KeroseneOff { get { return Path.Combine(Bin, "xinput1_4.dll.off"); } }
    }

    // The launcher's own choices, in LarpSwizz.ini beside it: one key = value a line.
    class Store
    {
        readonly string path = Path.Combine(Package.Root, "LarpSwizz.ini");
        readonly Dictionary<string, string> values = new Dictionary<string, string>();

        public Store()
        {
            if (!File.Exists(path)) return;
            foreach (string line in File.ReadAllLines(path))
            {
                int eq = line.IndexOf('=');
                if (eq > 0) values[line.Substring(0, eq).Trim()] = line.Substring(eq + 1).Trim();
            }
        }

        public string Get(string key, string fallback)
        {
            string v;
            return values.TryGetValue(key, out v) ? v : fallback;
        }

        public void Set(string key, string value) { values[key] = value; }

        public void Save()
        {
            StringBuilder b = new StringBuilder("; Larp Swizz launcher\r\n");
            foreach (KeyValuePair<string, string> p in values.OrderBy(p => p.Key)) b.Append(p.Key).Append(" = ").Append(p.Value).Append("\r\n");
            File.WriteAllText(path, b.ToString());
        }
    }

    // ---------------------------------------------------------------- settings.ini

    // One option of the game's settings.ini: its comment lines above it say what it is (the first line, its
    // name and what it does) and its values ("; Values: a, b, c. ..."). The file is changed in place: only
    // the value after "key = " is rewritten, every comment stays.
    class Option
    {
        public string Key, Name, About, Section;
        public string[] Values;
        public string Value;
        public int Line;
    }

    class GameSettingsFile
    {
        public readonly List<string> Lines = new List<string>();
        public readonly List<Option> Options = new List<Option>();

        static readonly Regex KeyLine = new Regex(@"^([a-z0-9_]+)\s*=\s*(.*)$");

        public bool Load()
        {
            Lines.Clear(); Options.Clear();
            if (!File.Exists(Package.GameSettings)) return false;
            Lines.AddRange(File.ReadAllLines(Package.GameSettings));
            string section = "";
            List<string> comments = new List<string>();
            for (int i = 0; i < Lines.Count; i++)
            {
                string l = Lines[i].Trim();
                if (l.StartsWith("[") && l.EndsWith("]")) { section = l.Trim('[', ']'); comments.Clear(); continue; }
                if (l.StartsWith(";")) { comments.Add(l.TrimStart(';').Trim()); continue; }
                if (l.Length == 0) { comments.Clear(); continue; }
                Match m = KeyLine.Match(l);
                if (!m.Success) continue;
                Option o = new Option();
                o.Key = m.Groups[1].Value; o.Value = m.Groups[2].Value.Trim(); o.Line = i; o.Section = section;
                string first = comments.Count > 0 ? comments[0] : o.Key;
                int dot = first.IndexOf(". ");
                o.Name = dot > 0 ? first.Substring(0, dot) : first;
                o.About = string.Join(" ", comments.ToArray());
                o.Values = new string[0];
                foreach (string c in comments)
                    if (c.StartsWith("Values:"))
                    {
                        string list = c.Substring(7);
                        int end = list.IndexOf(". ");
                        if (end >= 0) list = list.Substring(0, end);
                        o.Values = list.TrimEnd('.').Split(',').Select(v => v.Trim()).Where(v => v.Length > 0).ToArray();
                    }
                Options.Add(o);
                comments.Clear();
            }
            return true;
        }

        public void Save()
        {
            foreach (Option o in Options) Lines[o.Line] = o.Key + " = " + o.Value;
            File.WriteAllLines(Package.GameSettings, Lines.ToArray());
        }
    }

    // ---------------------------------------------------------------- the window

    class MainForm : Form
    {
        public bool Quiet;
        protected override bool ShowWithoutActivation { get { return Quiet; } }

        readonly Store store = new Store();
        readonly GameSettingsFile game = new GameSettingsFile();
        readonly Panel pages = new Panel();
        readonly Dictionary<string, Panel> pageOf = new Dictionary<string, Panel>();
        readonly List<Button> navButtons = new List<Button>();
        readonly Label help = Look.Label("", Look.Small, Look.Dim);
        readonly Label status = Look.Label("", Look.Body, Look.Cyan);
        Button start;
        TextBox gameBox, ownedBox, extraBox;
        ComboBox resolutionBox, windowBox;
        ComboBox consoleBox, presetBox, sharpenBox;
        CheckBox developerBox, rrSpecBox, reactiveBox, reactiveShowBox;
        bool developerSetting;
        CheckBox weatherBox, dpiBox, keroseneBox, hitchBox, bindFastBox, closeBox, precompileBox;

        // The precompile's progress, over the pages while it runs.
        Panel overlay;
        Label overlayTitle, overlayLine;
        ProgressBar overlayBar;
        Process precompile;
        bool skipped;

        public MainForm()
        {
            Text = "Larp Swizz";
            BackColor = Look.Back; ForeColor = Look.Text; Font = Look.Body;
            ClientSize = new Size(980, 680);
            MinimumSize = new Size(900, 600);
            StartPosition = FormStartPosition.CenterScreen;
            DoubleBuffered = true;
            try { Icon = Icon.ExtractAssociatedIcon(Application.ExecutablePath); } catch { }

            Panel header = new HeaderPanel();
            header.Dock = DockStyle.Top; header.Height = 96;

            Panel side = new Panel();
            side.Dock = DockStyle.Left; side.Width = 200; side.BackColor = Look.Panel; side.Padding = new Padding(14, 18, 14, 14);

            Panel bottom = new Panel();
            bottom.Dock = DockStyle.Bottom; bottom.Height = 62; bottom.BackColor = Look.Panel;
            help.MaximumSize = new Size(560, 0);
            help.Location = new Point(214, 8);
            status.Location = new Point(214, 40);
            bottom.Controls.Add(help); bottom.Controls.Add(status);
            bottom.Resize += delegate { help.MaximumSize = new Size(Math.Max(200, bottom.Width - 214 - 230), 0); };

            start = Look.Button("START", true);
            start.Size = new Size(176, 50);
            start.Anchor = AnchorStyles.Right | AnchorStyles.Top;
            start.Location = new Point(bottom.Width - 190, 6);
            bottom.Controls.Add(start);
            bottom.Resize += delegate { start.Left = bottom.Width - 190; };
            start.Click += delegate { Start(); };

            pages.Dock = DockStyle.Fill; pages.BackColor = Look.Back; pages.Padding = new Padding(22, 16, 22, 10);

            Controls.Add(pages);
            Controls.Add(side);
            Controls.Add(bottom);
            Controls.Add(header);

            int y = 18;
            foreach (string name in new string[] { "Play", "Graphics", "Swizz", "Tools", "About" })
            {
                Button b = Look.Button("  " + name, false);
                b.TextAlign = ContentAlignment.MiddleLeft; b.Font = Look.Head;
                b.SetBounds(14, y, 172, 40); y += 48;
                string page = name;
                b.Click += delegate { Show(page); };
                side.Controls.Add(b); navButtons.Add(b);
            }

            BuildPlay(); BuildGraphics(); BuildSwizz(); BuildTools(); BuildAbout(); BuildOverlay();
            string[] args = System.Environment.GetCommandLineArgs();
            int at = Array.IndexOf(args, "--page");
            Show(at > 0 && at + 1 < args.Length && pageOf.ContainsKey(args[at + 1]) ? args[at + 1] : "Play");
            FormClosing += delegate { if (!Quiet) SaveChoices(); };
            if (!File.Exists(Package.Larp)) SetStatus("larp.exe was not found in the bin folder beside this launcher.", true);
        }

        void Show(string name)
        {
            foreach (Panel p in pageOf.Values) p.Visible = false;
            pageOf[name].Visible = true;
            foreach (Button b in navButtons)
            {
                bool on = b.Text.Trim() == name;
                b.BackColor = on ? Look.Pink : Look.Field;
                b.ForeColor = on ? Color.White : Look.Text;
                b.FlatAppearance.BorderColor = on ? Look.Pink : Look.Line;
            }
            help.Text = "";
        }

        Panel Page(string name, string title)
        {
            Panel p = new Panel();
            p.Dock = DockStyle.Fill; p.AutoScroll = true; p.BackColor = Look.Back;
            Label t = Look.Label(title, Look.Big, Look.Text);
            t.Location = new Point(0, 0);
            p.Controls.Add(t);
            pages.Controls.Add(p);
            pageOf[name] = p;
            return p;
        }

        void Help(Control c, string title, string text)
        {
            c.Enter += delegate { help.Text = title + ": " + text; };
            c.MouseEnter += delegate { help.Text = title + ": " + text; };
        }

        int Row(Panel p, int y, string label, Control c, int width)
        {
            Label l = Look.Label(label, Look.Body, Look.Text);
            l.Location = new Point(0, y + 4);
            c.SetBounds(220, y, width, 26);
            p.Controls.Add(l); p.Controls.Add(c);
            return y + 36;
        }

        // ------------------------------------------------ Play

        void BuildPlay()
        {
            Panel p = Page("Play", "Play");
            int y = 48;

            gameBox = Look.Box();
            gameBox.Text = store.Get("game_exe", GuessGame());
            Button browse = Look.Button("Change", false);
            y = Row(p, y, "Game", gameBox, 380);
            browse.SetBounds(610, y - 36, 90, 26);
            p.Controls.Add(browse);
            browse.Click += delegate
            {
                OpenFileDialog d = new OpenFileDialog();
                d.Filter = "The game|game_scarlett_master.exe|Programs|*.exe";
                if (d.ShowDialog(this) == DialogResult.OK) { gameBox.Text = d.FileName; SaveChoices(); }
            };
            Help(gameBox, "Game", "Your own copy of the game: its game_scarlett_master.exe. Nothing of it is changed or copied anywhere.");

            // The sizes the build offers (its settings' list), the screen's own first.
            resolutionBox = Look.Combo();
            List<string> sizes = new List<string> { "5120x2160", "3840x2160", "3840x2400", "7680x2160", "5120x1440",
                "3440x1440", "2880x1800", "2560x1600", "2560x1440", "1920x1080", "1664x936", "1280x720" };
            string screenSize = ScreenSize();
            sizes.Remove(screenSize);
            sizes.Insert(0, screenSize);
            foreach (string size in sizes) resolutionBox.Items.Add(size == screenSize ? size + "  (your screen)" : size);
            string savedSize = store.Get("resolution", screenSize);
            int at = sizes.IndexOf(savedSize);
            if (at < 0) { resolutionBox.Items.Add(savedSize); at = resolutionBox.Items.Count - 1; }
            resolutionBox.SelectedIndex = at;
            y = Row(p, y, "Resolution", resolutionBox, 200);
            Help(resolutionBox, "Resolution", "The picture's size. Your screen's own size is the sharpest; a smaller one is faster. DLSS renders smaller and upscales to it either way.");

            windowBox = Look.Combo();
            windowBox.Items.AddRange(new object[] { "Fullscreen (borderless)", "Window" });
            windowBox.SelectedIndex = store.Get("window", "window") == "fullscreen" ? 0 : 1;
            y = Row(p, y, "Display", windowBox, 200);
            Help(windowBox, "Display", "Fullscreen: the game covers your screen without a frame from the start (borderless, so Alt+Tab is instant). Window: a normal window. Alt+Enter switches between them in the game.");

            consoleBox = Look.Combo();
            consoleBox.Items.AddRange(new object[] { "series-x", "series-s" });
            consoleBox.SelectedItem = store.Get("console", "series-x");
            if (consoleBox.SelectedIndex < 0) consoleBox.SelectedIndex = 0;
            y = Row(p, y, "Console", consoleBox, 160);
            Help(consoleBox, "Console", "Which Xbox the game believes it runs on. Series X: the full picture. Series S: smaller budgets, for cards with 8 GB or less.");

            presetBox = Look.Combo();
            presetBox.Items.AddRange(new object[] { "M", "L", "K", "J", "default" });
            presetBox.SelectedItem = store.Get("dlss_preset", "K");
            if (presetBox.SelectedIndex < 0) presetBox.SelectedIndex = 0;
            y = Row(p, y, "DLSS preset", presetBox, 160);
            Help(presetBox, "DLSS preset", "NVIDIA's DLSS model. M: DLSS 4.5, NVIDIA's pick for Quality to Performance and DLAA (needs FP8: RTX 40/50 run it best). L: DLSS 4.5 for Ultra Performance. K: DLSS 4, a little faster, a little softer in motion.");

            sharpenBox = Look.Combo();
            sharpenBox.Items.AddRange(new object[] { "NIS (NVIDIA)", "CAS (AMD)" });
            sharpenBox.SelectedIndex = store.Get("sharpen_mode", "nis") == "cas" ? 1 : 0;
            y = Row(p, y, "DLSS sharpener", sharpenBox, 160);
            Help(sharpenBox, "DLSS sharpener", "Which sharpener runs on DLSS's picture, at the strength of Upscaler sharpening on the Graphics page (off there: none). NIS: NVIDIA Image Scaling. CAS: AMD's contrast-adaptive sharpening, gentler on fine detail and edges. Under FSR, FSR's own RCAS sharpens instead.");

            closeBox = Look.Check("Close this launcher when the game starts");
            closeBox.Checked = store.Get("close_on_start", "on") == "on";
            closeBox.Location = new Point(220, y + 6); p.Controls.Add(closeBox); y += 44;

            Label tip = Look.Label("Picture and frame-rate options are on the Graphics page. F10 in the game shows the same options, F9 the performance panel.", Look.Small, Look.Dim);
            tip.MaximumSize = new Size(640, 0);
            tip.Location = new Point(0, y + 10); p.Controls.Add(tip);
        }

        [System.Runtime.InteropServices.DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr window);
        [System.Runtime.InteropServices.DllImport("user32.dll")] static extern int ReleaseDC(IntPtr window, IntPtr dc);
        [System.Runtime.InteropServices.DllImport("gdi32.dll")] static extern int GetDeviceCaps(IntPtr dc, int what);

        // The main screen's real size in pixels (Screen.Bounds is scaled by Windows' text size for this window).
        static string ScreenSize()
        {
            IntPtr dc = GetDC(IntPtr.Zero);
            int w = GetDeviceCaps(dc, 118), h = GetDeviceCaps(dc, 117); // DESKTOPHORZRES, DESKTOPVERTRES
            ReleaseDC(IntPtr.Zero, dc);
            if (w <= 0 || h <= 0) { Rectangle b = Screen.PrimaryScreen.Bounds; w = b.Width; h = b.Height; }
            return w + "x" + h;
        }

        string Resolution()
        {
            string r = resolutionBox.SelectedItem == null ? "" : resolutionBox.SelectedItem.ToString();
            int space = r.IndexOf(' ');
            return space > 0 ? r.Substring(0, space) : r;
        }

        static string GuessGame()
        {
            string dirFile = Path.Combine(Package.Root, "game-dir.txt");
            if (File.Exists(dirFile))
            {
                string dir = File.ReadAllText(dirFile).Trim();
                string exe = Path.Combine(dir, "game_scarlett_master.exe");
                if (File.Exists(exe)) return exe;
            }
            return "";
        }

        // ------------------------------------------------ Graphics

        readonly Dictionary<string, ComboBox> optionBoxes = new Dictionary<string, ComboBox>();

        void BuildGraphics()
        {
            Panel p = Page("Graphics", "Graphics");
            if (!game.Load())
            {
                Label none = Look.Label("The game's settings file is made on the first start (data\\7952987A\\settings.ini). Start the game once, then this page lists every option.", Look.Body, Look.Dim);
                none.MaximumSize = new Size(640, 0); none.Location = new Point(0, 48); p.Controls.Add(none);
                return;
            }
            int y = 48;
            string section = null;
            foreach (Option o in game.Options)
            {
                if (o.Section != section)
                {
                    section = o.Section;
                    Label s = Look.Label(section.Length == 0 ? "General" : char.ToUpper(section[0]) + section.Substring(1), Look.Head, Look.Cyan);
                    s.Location = new Point(0, y + 6); p.Controls.Add(s); y += 38;
                }
                ComboBox c = Look.Combo();
                List<string> values = new List<string>(o.Values);
                if (!values.Contains(o.Value)) values.Insert(0, o.Value);
                if (values.Count == 0) values.Add(o.Value);
                c.Items.AddRange(values.ToArray());
                c.SelectedItem = o.Value;
                Option opt = o;
                c.SelectedIndexChanged += delegate { opt.Value = (string)c.SelectedItem; };
                Help(c, o.Name, o.About);
                y = Row(p, y, o.Name.Length > 34 ? o.Name.Substring(0, 33) + "…" : o.Name, c, 220);
                optionBoxes[o.Key] = c;
            }
            Button reset = Look.Button("All to game default", false);
            reset.SetBounds(220, y + 8, 220, 30); p.Controls.Add(reset);
            reset.Click += delegate
            {
                if (MessageBox.Show(this, "Set every option to default (the game's own value)?", "Larp Swizz", MessageBoxButtons.YesNo) != DialogResult.Yes) return;
                foreach (Option o in game.Options)
                    if (o.Values.Contains("default")) { o.Value = "default"; optionBoxes[o.Key].SelectedItem = "default"; }
            };
        }

        // ------------------------------------------------ Swizz

        void BuildSwizz()
        {
            Panel p = Page("Swizz", "Swizz");
            int y = 50;

            developerBox = Look.Check("Windows Developer Mode (lets the build stop the driver's background shader work)");
            developerBox.Checked = developerSetting = DeveloperMode();
            developerBox.Location = new Point(0, y); p.Controls.Add(developerBox); y += 40;
            Help(developerBox, "Developer Mode", "A Windows setting (Settings, System, For developers). With it on, larp turns off the graphics driver's background shader recompiling, one cause of random hitches. Changing it asks Windows for permission once.");
            developerBox.CheckedChanged += delegate
            {
                if (developerSetting == developerBox.Checked) return;
                if (SetDeveloperMode(developerBox.Checked)) developerSetting = developerBox.Checked;
                developerSetting = DeveloperMode();
                developerBox.Checked = developerSetting;
                SetStatus("Windows Developer Mode is " + (developerSetting ? "on." : "off."), false);
            };

            keroseneBox = Look.Check("Kerosene menu (F5): teleports, time, weather, trainer");
            keroseneBox.Checked = File.Exists(Package.Kerosene);
            keroseneBox.Enabled = File.Exists(Package.Kerosene) || File.Exists(Package.KeroseneOff);
            if (!keroseneBox.Enabled) keroseneBox.Text += " (not installed)";
            keroseneBox.Location = new Point(0, y); p.Controls.Add(keroseneBox); y += 40;
            Help(keroseneBox, "Kerosene", "The Kerosene mod menu (built from source). Off: its loader file in bin is renamed so the game starts without it.");

            bindFastBox = Look.Check("Bind-fast (less CPU work per draw)");
            bindFastBox.Checked = store.Get("bind_fast", "on") == "on";
            bindFastBox.Location = new Point(0, y); p.Controls.Add(bindFastBox); y += 40;
            Help(bindFastBox, "Bind-fast", "A pipeline's bindings are noted once per list instead of checked at every draw (LARP_BIND_FAST, from SHADDER and larp-dilih).");

            hitchBox = Look.Check("Hitch logger (every frame over 50 ms in the log, with what it waited on)");
            hitchBox.Checked = store.Get("hitch_log", "off") == "on";
            hitchBox.Location = new Point(0, y); p.Controls.Add(hitchBox); y += 40;
            Help(hitchBox, "Hitch logger", "Writes a line to logs\\play.log for each frame of 50 ms or more: textures, pipelines, the card or the game's own work. Costs next to nothing.");

            weatherBox = Look.Check("Weather fix: rain, storms and seasons come back (sov87)");
            weatherBox.Checked = store.Get("weather_fix", "on") == "on";
            weatherBox.Location = new Point(0, y); p.Controls.Add(weatherBox); y += 40;
            Help(weatherBox, "Weather fix", "sov87's dynamic weather fix (as GimzzyLarp ships it): weather a mission or script left stuck is released, missing seasonal weather types are mapped, and the season follows the story. Game build 1.0.2.1 only; nothing is changed if the game's code differs. Off: LARP_WEATHER_FIX=0.");

            dpiBox = Look.Check("Sharp window at Windows scaling: real pixels, no stretching (test)");
            dpiBox.Checked = store.Get("dpi_aware", "off") == "on";
            dpiBox.Location = new Point(0, y); p.Controls.Add(dpiBox); y += 40;
            Help(dpiBox, "Sharp window", "With Windows display scaling above 100 % (yours is 125 %), Windows stretches the game's window as a picture: softer, and never shown straight to the screen. On: the window uses the screen's real pixels, so it is sharp but looks smaller; choose a bigger resolution on the Play page to match. Borderless fullscreen then covers your whole screen at its real size. LARP_DPI_AWARE=1.");

            rrSpecBox = Look.Check("Ray Reconstruction: reflections by view angle (test)");
            rrSpecBox.Checked = store.Get("rr_spec_envbrdf", "off") == "on";
            rrSpecBox.Location = new Point(0, y); p.Controls.Add(rrSpecBox); y += 40;
            Help(rrSpecBox, "RR reflections by view angle", "Only with the upscaler on dlss-rr. Gives Ray Reconstruction the surface's reflectance at the angle you see it from, as NVIDIA's guide asks, instead of the head-on value. Should even out contrast on roads, floors, walls and water seen at an angle. LARP_RR_SPEC_ENVBRDF.");

            reactiveBox = Look.Check("Particle mask for DLSS and FSR: smoke, fire, spray without blobs (test)");
            reactiveBox.Checked = store.Get("auto_reactive", "off") == "on";
            reactiveBox.Location = new Point(0, y); p.Controls.Add(reactiveBox); y += 40;
            Help(reactiveBox, "Particle mask", "The game gives the upscaler (DLSS or FSR) no mask for its see-through particles, so it blends smoke, fire and water spray with old frames into blobs. This makes one: the picture before the particles is compared with the picture after. LARP_DLSS_AUTO_REACTIVE.");

            reactiveShowBox = Look.Check("Show the particle mask (magenta tint, for checking)");
            reactiveShowBox.Checked = store.Get("auto_reactive_show", "off") == "on";
            reactiveShowBox.Location = new Point(24, y); p.Controls.Add(reactiveShowBox); y += 40;
            Help(reactiveShowBox, "Show the mask", "Tints what the particle mask covers in magenta, to see that it takes the smoke and spray and leaves roads, cars and buildings. Turn it off to play. LARP_DLSS_REACTIVE_SHOW.");

            precompileBox = Look.Check("Prepare shaders and pipelines before the game starts, when needed");
            precompileBox.Checked = store.Get("precompile", "on") == "on";
            precompileBox.Location = new Point(0, y); p.Controls.Add(precompileBox); y += 52;
            Help(precompileBox, "Prepare shaders", "larp.exe precompile --if-needed: after a new build or driver it translates the game's shaders and makes every pipeline ahead, on all processors, so the game has no first-use hitches. Skipped when nothing changed.");

            ownedBox = Look.Box();
            ownedBox.Text = store.Get("owned", "");
            Label ol = Look.Label("Owned add-ons", Look.Body, Look.Text); ol.Location = new Point(0, y + 4);
            ownedBox.SetBounds(220, y, 300, 26); p.Controls.Add(ol); p.Controls.Add(ownedBox); y += 44;
            Help(ownedBox, "Owned add-ons", "Store ids of add-ons on your Xbox account, separated by commas (LARP_OWNED). 9PN4LLBR8RCH: the Ultimate Edition upgrade.");
        }

        // ------------------------------------------------ Tools

        void BuildTools()
        {
            Panel p = Page("Tools", "Tools");
            int y = 50;
            Button pre = ToolButton(p, ref y, "Prepare shaders now", "Runs the shader and pipeline preparation by itself (only what changed).");
            pre.Click += delegate { SaveChoices(); RunPrecompile(null); };
            Button logs = ToolButton(p, ref y, "Open the logs folder", "The game's output of the last start is logs\\play.log.");
            logs.Click += delegate { Directory.CreateDirectory(Package.Logs); Process.Start("explorer.exe", "\"" + Package.Logs + "\""); };
            Button zip = ToolButton(p, ref y, "Zip logs for a bug report", "Packs the logs and the settings into one zip on your desktop, with your Windows user name taken out of every line.");
            zip.Click += delegate { ZipLogs(); };
            Button folder = ToolButton(p, ref y, "Open the Larp Swizz folder", "Where this launcher, bin, data and logs are.");
            folder.Click += delegate { Process.Start("explorer.exe", "\"" + Package.Root + "\""); };
            Button shortcut = ToolButton(p, ref y, "Desktop shortcut", "Puts a shortcut to this launcher on your desktop.");
            shortcut.Click += delegate { MakeShortcut(); };

            Label xl = Look.Label("Extra settings for tests (LARP_NAME=value; ...)", Look.Body, Look.Text);
            xl.Location = new Point(0, y + 10); p.Controls.Add(xl); y += 38;
            extraBox = Look.Box();
            extraBox.Text = store.Get("extra_env", "");
            extraBox.SetBounds(0, y, 600, 26); p.Controls.Add(extraBox); y += 34;
            Help(extraBox, "Extra settings", "Larp's own switches for a test run, as NAME=value separated by semicolons, e.g. LARP_CARD_TIMES=1. Only LARP_ names are taken. Leave empty to play normally.");
        }

        Button ToolButton(Panel p, ref int y, string text, string about)
        {
            Button b = Look.Button(text, false);
            b.SetBounds(0, y, 280, 36);
            Label l = Look.Label(about, Look.Small, Look.Dim);
            l.MaximumSize = new Size(420, 0); l.Location = new Point(296, y + 9);
            p.Controls.Add(b); p.Controls.Add(l);
            y += 50;
            return b;
        }

        // ------------------------------------------------ About

        void BuildAbout()
        {
            Panel p = Page("About", "About");
            string version = File.Exists(Path.Combine(Package.Root, "version.txt")) ? File.ReadAllText(Path.Combine(Package.Root, "version.txt")).Trim() : "";
            string text =
                "Larp Swizz " + version + "\r\n\r\n" +
                "CNF's larp with swizz's fixes for stutter, hitches, shadows and NVIDIA cards, and fixes ported from " +
                "larp-dilih, SHADDER, larp-winner, Yahiake's larp and harp. This launcher is Larp Swizz's own.\r\n\r\n" +
                "Built on larp (gamingwithhomie) and VIctory (Marvisak), and the work of CNF, DropItLikeItsHot (RicerBoy), " +
                "Nerr, Darner, Gimzzy, TrustNo1, shadder6, AvixWinner, Yahiake, hunch and LarpCity's contributors. " +
                "CREDITS.md in this folder names every part and where it came from.\r\n\r\n" +
                "GPL-3.0-or-later. No game files are included: you need your own copy of the game. Not affiliated with " +
                "or endorsed by the game's publisher, Microsoft, NVIDIA or AMD.";
            Label l = Look.Label(text, Look.Body, Look.Text);
            l.MaximumSize = new Size(680, 0); l.Location = new Point(0, 50);
            p.Controls.Add(l);
            Button credits = Look.Button("Open CREDITS.md", false);
            credits.SetBounds(0, 330, 200, 34); p.Controls.Add(credits);
            credits.Click += delegate
            {
                string c = Path.Combine(Package.Root, "CREDITS.md");
                if (File.Exists(c)) Process.Start("notepad.exe", "\"" + c + "\"");
            };
        }

        // ------------------------------------------------ the precompile overlay

        void BuildOverlay()
        {
            overlay = new Panel();
            overlay.Dock = DockStyle.Fill; overlay.BackColor = Look.Back; overlay.Visible = false;
            overlayTitle = Look.Label("PREPARING", Look.Title, Look.Pink);
            overlayTitle.Location = new Point(40, 60);
            overlayLine = Look.Label("", Look.Body, Look.Text);
            overlayLine.Location = new Point(44, 160);
            overlayBar = new ProgressBar();
            overlayBar.SetBounds(44, 124, 600, 22); overlayBar.Maximum = 1000;
            Button skip = Look.Button("Skip", false);
            skip.SetBounds(44, 200, 120, 34);
            skip.Click += delegate { skipped = true; try { if (precompile != null && !precompile.HasExited) precompile.Kill(); } catch { } };
            Label note = Look.Label("Only after a new build or driver. Skip: the game makes what is missing while it plays (with some first-use hitches).", Look.Small, Look.Dim);
            note.MaximumSize = new Size(620, 0); note.Location = new Point(44, 250);
            overlay.Controls.AddRange(new Control[] { overlayTitle, overlayBar, overlayLine, skip, note });
            pages.Controls.Add(overlay);
            overlay.BringToFront();
        }

        static readonly Regex Bar = new Regex(@"^\s*(\S+)\s+\[[#.]*\]\s+(\d+)/(\d+)\s+(\d+)/s\s+ETA\s+(\d+):(\d\d):(\d\d)");

        // larp.exe precompile --if-needed with the game's files; its progress bar (its error stream, lines
        // ended by \r) is read and shown. `then` runs on the window's thread when it ends.
        void RunPrecompile(Action then)
        {
            string exe = gameBox.Text.Trim();
            if (!CheckGame(exe)) return;
            StringBuilder args = new StringBuilder("precompile --if-needed");
            foreach (string name in new string[] { "shaders.rpf", Path.GetFileName(exe), "XboxBvhBuilder.dll", "amd_fidelityfx_upscaler_xbox.dll" })
            {
                string f = Path.Combine(Path.GetDirectoryName(exe), name);
                if (File.Exists(f)) args.Append(" \"").Append(f).Append("\"");
            }
            ProcessStartInfo i = new ProcessStartInfo(Package.Larp, args.ToString());
            i.UseShellExecute = false; i.CreateNoWindow = true; i.WorkingDirectory = Package.Root;
            i.RedirectStandardError = true; i.RedirectStandardOutput = true;
            i.StandardErrorEncoding = Encoding.UTF8; i.StandardOutputEncoding = Encoding.UTF8;
            Environment(i);
            Directory.CreateDirectory(Package.Logs);
            StreamWriter told = new StreamWriter(Path.Combine(Package.Logs, "precompile.log"), false, new UTF8Encoding(false));
            skipped = false;
            overlay.Visible = true; overlay.BringToFront(); start.Enabled = false;
            overlayTitle.Text = "PREPARING"; overlayLine.Text = "Checking what changed..."; overlayBar.Value = 0;
            try { precompile = Process.Start(i); }
            catch (Exception e) { told.Dispose(); overlay.Visible = false; start.Enabled = true; SetStatus("larp.exe precompile could not start: " + e.Message, true); return; }
            Process proc = precompile;
            proc.OutputDataReceived += delegate (object s, DataReceivedEventArgs e) { if (e.Data != null) lock (told) told.WriteLine(e.Data); };
            proc.BeginOutputReadLine();
            Thread reader = new Thread(delegate ()
            {
                StringBuilder line = new StringBuilder();
                int ch;
                while ((ch = proc.StandardError.Read()) >= 0)
                {
                    if (ch == '\r' || ch == '\n')
                    {
                        string text = line.ToString(); line.Length = 0;
                        if (text.Length == 0) continue;
                        Match m = Bar.Match(text);
                        if (m.Success)
                        {
                            long n = long.Parse(m.Groups[2].Value), total = Math.Max(1, long.Parse(m.Groups[3].Value));
                            string what = m.Groups[1].Value;
                            string eta = (m.Groups[5].Value == "0" ? "" : m.Groups[5].Value + ":") + m.Groups[6].Value + ":" + m.Groups[7].Value;
                            string shown = string.Format("{0}: {1:N0} of {2:N0}   {3} a second   {4} left", what, n, total, m.Groups[4].Value, eta);
                            int value = (int)(n * 1000 / total);
                            BeginInvoke((Action)delegate { overlayBar.Value = Math.Min(1000, value); overlayLine.Text = shown; });
                        }
                        else
                        {
                            lock (told) told.WriteLine(text);
                            string shown = text.Length > 110 ? text.Substring(0, 110) + "…" : text;
                            BeginInvoke((Action)delegate { overlayLine.Text = shown; });
                        }
                    }
                    else line.Append((char)ch);
                }
                proc.WaitForExit();
                int code = proc.ExitCode;
                lock (told) told.Dispose();
                BeginInvoke((Action)delegate
                {
                    overlay.Visible = false; start.Enabled = true; precompile = null;
                    if (skipped) SetStatus("Preparation skipped.", false);
                    else if (code == 0) SetStatus("Shaders and pipelines are ready.", false);
                    else SetStatus("The preparation ended with code " + code + " (logs\\precompile.log); the game makes what is missing itself.", true);
                    if (then != null) then();
                });
            });
            reader.IsBackground = true;
            reader.Start();
        }

        // ------------------------------------------------ START

        void Start()
        {
            SaveChoices();
            string exe = gameBox.Text.Trim();
            if (!CheckGame(exe)) return;
            if (precompileBox.Checked) RunPrecompile(Launch);
            else Launch();
        }

        bool CheckGame(string exe)
        {
            if (!File.Exists(Package.Larp)) { SetStatus("larp.exe was not found in the bin folder beside this launcher.", true); return false; }
            if (!File.Exists(exe)) { Show("Play"); SetStatus("Choose your game_scarlett_master.exe first (Play page).", true); return false; }
            return true;
        }

        void Launch()
        {
            string exe = gameBox.Text.Trim();
            Directory.CreateDirectory(Package.Logs);
            string log = Path.Combine(Package.Logs, "play.log");
            // The last three starts' logs kept (play.log.1 the newest), so a
            // hitch seen in the game before is still in a log after a restart.
            try
            {
                for (int n = 2; n >= 1; n--)
                {
                    string from = log + "." + n, to = log + "." + (n + 1);
                    if (File.Exists(from)) { if (File.Exists(to)) File.Delete(to); File.Move(from, to); }
                }
                if (File.Exists(log)) { if (File.Exists(log + ".1")) File.Delete(log + ".1"); File.Move(log, log + ".1"); }
            }
            catch (Exception) { }
            // cmd keeps the game's output in the log after this window is gone.
            string line = "/c \"\"" + Package.Larp + "\" run \"" + exe + "\" --console " + consoleBox.SelectedItem +
                          " --execute -- -skipToIIS > \"" + log + "\" 2>&1\"";
            ProcessStartInfo i = new ProcessStartInfo("cmd.exe", line);
            i.UseShellExecute = false; i.CreateNoWindow = true; i.WorkingDirectory = Package.Root;
            Environment(i);
            try { Process.Start(i); }
            catch (Exception e) { SetStatus("The game could not start: " + e.Message, true); return; }
            SetStatus("Starting the game... (its output: logs\\play.log)", false);
            if (closeBox.Checked)
            {
                System.Windows.Forms.Timer t = new System.Windows.Forms.Timer();
                t.Interval = 2500; t.Tick += delegate { t.Stop(); Close(); }; t.Start();
            }
        }

        // The LARP_* variables a start has: inherited ones taken away first, so only this window's choices count.
        void Environment(ProcessStartInfo i)
        {
            List<string> inherited = new List<string>();
            foreach (System.Collections.DictionaryEntry e in i.EnvironmentVariables)
                if (e.Key.ToString().StartsWith("LARP_", StringComparison.OrdinalIgnoreCase)) inherited.Add(e.Key.ToString());
            foreach (string k in inherited) i.EnvironmentVariables.Remove(k);
            Dictionary<string, string> env = new Dictionary<string, string>();
            env["LARP_CACHE_DIR"] = Package.Cache;
            env["LARP_DATA_DIR"] = Package.Data;
            if (Directory.Exists(Path.Combine(Package.Bin, "dlss"))) env["LARP_DLSS_PATH"] = Path.Combine(Package.Bin, "dlss");
            if (Directory.Exists(Path.Combine(Package.Bin, "fsr"))) env["LARP_FSR_PATH"] = Path.Combine(Package.Bin, "fsr");
            string preset = (string)presetBox.SelectedItem;
            if (preset != "default") env["LARP_DLSS_PRESET"] = preset;
            if (sharpenBox.SelectedIndex == 1) env["LARP_SHARPEN_MODE"] = "cas";
            string bindings = Path.Combine(Package.Root, "bindings.ini");
            if (File.Exists(bindings)) env["LARP_MNK_BINDINGS"] = bindings;
            env["LARP_NO_VIGNETTE"] = "1";
            string owned = ownedBox.Text.Replace(" ", "").Trim();
            if (owned.Length > 0) env["LARP_OWNED"] = owned;
            env["LARP_PIPELINE_PRELOAD"] = "all";
            if (Regex.IsMatch(Resolution(), @"^\d+x\d+$")) env["LARP_RESOLUTION"] = Resolution();
            env["LARP_WINDOW"] = windowBox.SelectedIndex == 0 ? "fullscreen" : "window";
            env["LARP_TILED_SHADOWS"] = "pairs";
            env["LARP_BIND_FAST"] = bindFastBox.Checked ? "1" : "0";
            if (rrSpecBox.Checked) env["LARP_RR_SPEC_ENVBRDF"] = "1";
            if (reactiveBox.Checked) env["LARP_DLSS_AUTO_REACTIVE"] = "1";
            if (!weatherBox.Checked) env["LARP_WEATHER_FIX"] = "0";
            if (dpiBox.Checked) env["LARP_DPI_AWARE"] = "1";
            if (reactiveBox.Checked && reactiveShowBox.Checked) env["LARP_DLSS_REACTIVE_SHOW"] = "1";
            if (hitchBox.Checked) { env["LARP_HITCH_LOG"] = "50"; env["LARP_HOST_STALL"] = "report"; }
            foreach (string part in (extraBox == null ? "" : extraBox.Text).Split(';'))
            {
                int eq = part.IndexOf('=');
                if (eq <= 0) continue;
                string k = part.Substring(0, eq).Trim(), v = part.Substring(eq + 1).Trim();
                if (k.StartsWith("LARP_", StringComparison.OrdinalIgnoreCase)) env[k.ToUpperInvariant()] = v;
            }
            foreach (KeyValuePair<string, string> p in env) i.EnvironmentVariables[p.Key] = p.Value;
        }

        // ------------------------------------------------ saving

        void SaveChoices()
        {
            store.Set("game_exe", gameBox.Text.Trim());
            store.Set("resolution", Resolution());
            store.Set("window", windowBox.SelectedIndex == 0 ? "fullscreen" : "window");
            store.Set("console", (string)consoleBox.SelectedItem);
            store.Set("dlss_preset", (string)presetBox.SelectedItem);
            store.Set("sharpen_mode", sharpenBox.SelectedIndex == 1 ? "cas" : "nis");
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
            try { store.Save(); } catch (Exception e) { SetStatus("LarpSwizz.ini not saved: " + e.Message, true); }
            if (game.Options.Count > 0)
                try { game.Save(); } catch (Exception e) { SetStatus("settings.ini not saved (is the game running?): " + e.Message, true); }
            // Kerosene: its loader in bin, renamed away when off.
            try
            {
                if (keroseneBox.Enabled)
                {
                    if (keroseneBox.Checked && !File.Exists(Package.Kerosene) && File.Exists(Package.KeroseneOff)) File.Move(Package.KeroseneOff, Package.Kerosene);
                    if (!keroseneBox.Checked && File.Exists(Package.Kerosene)) { if (File.Exists(Package.KeroseneOff)) File.Delete(Package.KeroseneOff); File.Move(Package.Kerosene, Package.KeroseneOff); }
                }
            }
            catch (Exception e) { SetStatus("Kerosene not switched (is the game running?): " + e.Message, true); }
        }

        const string Unlock = @"SOFTWARE\Microsoft\Windows\CurrentVersion\AppModelUnlock";

        // Whether Windows Developer Mode is on: the value Settings writes.
        static bool DeveloperMode()
        {
            try
            {
                using (Microsoft.Win32.RegistryKey k = Microsoft.Win32.RegistryKey.OpenBaseKey(Microsoft.Win32.RegistryHive.LocalMachine,
                    Microsoft.Win32.RegistryView.Registry64).OpenSubKey(Unlock))
                {
                    object v = k == null ? null : k.GetValue("AllowDevelopmentWithoutDevLicense");
                    return v is int && (int)v == 1;
                }
            }
            catch { return false; }
        }

        // Turns it on or off with reg.exe as administrator: Windows asks the user first.
        bool SetDeveloperMode(bool on)
        {
            try
            {
                ProcessStartInfo i = new ProcessStartInfo("reg.exe",
                    "add \"HKLM\\" + Unlock + "\" /t REG_DWORD /f /v AllowDevelopmentWithoutDevLicense /d " + (on ? "1" : "0"));
                i.UseShellExecute = true; i.Verb = "runas"; i.WindowStyle = ProcessWindowStyle.Hidden;
                using (Process pr = Process.Start(i)) pr.WaitForExit();
                return true;
            }
            catch (Exception e)
            {
                SetStatus("Developer Mode not changed: " + e.Message + ". Settings > System > For developers turns it on too.", true);
                return false;
            }
        }

        public string Describe()
        {
            return "kerosene=" + keroseneBox.Checked + " enabled=" + keroseneBox.Enabled + " bindfast=" + bindFastBox.Checked +
                   " dev=" + developerBox.Checked + " hitch=" + hitchBox.Checked + " precompile=" + precompileBox.Checked + " close=" + closeBox.Checked +
                   " options=" + game.Options.Count;
        }

        void SetStatus(string text, bool bad)
        {
            status.ForeColor = bad ? Look.Orange : Look.Cyan;
            status.Text = text;
        }

        // ------------------------------------------------ tools

        void ZipLogs()
        {
            try
            {
                string user = System.Environment.UserName;
                string profile = System.Environment.GetFolderPath(System.Environment.SpecialFolder.UserProfile);
                string zip = Path.Combine(System.Environment.GetFolderPath(System.Environment.SpecialFolder.DesktopDirectory),
                    "larpswizz-logs-" + DateTime.Now.ToString("yyyyMMdd-HHmm") + ".zip");
                if (File.Exists(zip)) File.Delete(zip);
                List<string> files = new List<string>();
                if (Directory.Exists(Package.Logs))
                    files.AddRange(Directory.GetFiles(Package.Logs, "*.log").Where(f => new FileInfo(f).Length < 200L * 1024 * 1024)
                        .OrderByDescending(f => File.GetLastWriteTime(f)).Take(4));
                if (File.Exists(Package.GameSettings)) files.Add(Package.GameSettings);
                string ini = Path.Combine(Package.Root, "LarpSwizz.ini");
                if (File.Exists(ini)) files.Add(ini);
                using (ZipArchive a = ZipFile.Open(zip, ZipArchiveMode.Create))
                    foreach (string f in files)
                    {
                        string text;
                        using (FileStream fs = new FileStream(f, FileMode.Open, FileAccess.Read, FileShare.ReadWrite))
                        using (StreamReader r = new StreamReader(fs)) text = r.ReadToEnd();
                        text = text.Replace(profile, "%USERPROFILE%");
                        if (user.Length >= 3) text = Regex.Replace(text, Regex.Escape(user), "<user>", RegexOptions.IgnoreCase);
                        ZipArchiveEntry e = a.CreateEntry(Path.GetFileName(f));
                        using (StreamWriter w = new StreamWriter(e.Open(), new UTF8Encoding(false))) w.Write(text);
                    }
                SetStatus("Logs zipped to your desktop: " + Path.GetFileName(zip) + " (your user name taken out).", false);
                Process.Start("explorer.exe", "/select,\"" + zip + "\"");
            }
            catch (Exception e) { SetStatus("Logs not zipped: " + e.Message, true); }
        }

        void MakeShortcut()
        {
            try
            {
                string link = Path.Combine(System.Environment.GetFolderPath(System.Environment.SpecialFolder.DesktopDirectory), "Larp Swizz.lnk");
                Type shell = Type.GetTypeFromProgID("WScript.Shell");
                object sh = Activator.CreateInstance(shell);
                object lnk = shell.InvokeMember("CreateShortcut", System.Reflection.BindingFlags.InvokeMethod, null, sh, new object[] { link });
                Type t = lnk.GetType();
                t.InvokeMember("TargetPath", System.Reflection.BindingFlags.SetProperty, null, lnk, new object[] { Application.ExecutablePath });
                t.InvokeMember("WorkingDirectory", System.Reflection.BindingFlags.SetProperty, null, lnk, new object[] { Package.Root });
                t.InvokeMember("Save", System.Reflection.BindingFlags.InvokeMethod, null, lnk, null);
                SetStatus("Shortcut put on your desktop.", false);
            }
            catch (Exception e) { SetStatus("Shortcut not made: " + e.Message, true); }
        }
    }

    // The header: a green badge with a palm tree, lit from behind, and the name.
    class HeaderPanel : Panel
    {
        public HeaderPanel() { DoubleBuffered = true; ResizeRedraw = true; }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.TextRenderingHint = TextRenderingHint.ClearTypeGridFit;
            Rectangle r = ClientRectangle;
            using (SolidBrush black = new SolidBrush(Color.Black)) g.FillRectangle(black, r);
            // The light behind the badge.
            using (GraphicsPath glow = new GraphicsPath())
            {
                glow.AddEllipse(-10, -60, 200, 200);
                using (PathGradientBrush pg = new PathGradientBrush(glow))
                {
                    pg.CenterColor = Color.FromArgb(150, 220, 230, 220);
                    pg.SurroundColors = new Color[] { Color.FromArgb(0, 0, 0, 0) };
                    pg.CenterPoint = new PointF(100, 30);
                    g.FillPath(pg, glow);
                }
            }
            Badge.Draw(g, new RectangleF(30, 8, 80, 80));
            using (SolidBrush name = new SolidBrush(Look.Text)) g.DrawString("LARP SWIZZ", Look.Title, name, 124, 16);
            using (SolidBrush sub = new SolidBrush(Look.Cyan)) g.DrawString("GTA VI on PC, the Xbox Series build through larp", Look.Body, sub, 128, 60);
            using (LinearGradientBrush line = new LinearGradientBrush(new Rectangle(0, r.Bottom - 2, Math.Max(1, r.Width), 2), Look.Cyan, Look.Pink, LinearGradientMode.Horizontal))
                g.FillRectangle(line, 0, r.Bottom - 2, r.Width, 2);
        }
    }

    // The emblem: a beveled green hexagon (light face top left, dark bottom right) with a black palm tree.
    static class Badge
    {
        public static void Draw(Graphics g, RectangleF b)
        {
            float cx = b.X + b.Width / 2, cy = b.Y + b.Height / 2, R = b.Width / 2, r = R * 0.80f;
            PointF[] outer = Hex(cx, cy, R), inner = Hex(cx, cy, r);
            Color[] edge = { Color.FromArgb(190, 250, 60), Color.FromArgb(120, 200, 20), Color.FromArgb(40, 110, 16),
                             Color.FromArgb(20, 70, 12), Color.FromArgb(30, 90, 14), Color.FromArgb(150, 225, 40) };
            for (int i = 0; i < 6; i++)
                using (SolidBrush br = new SolidBrush(edge[i]))
                    g.FillPolygon(br, new PointF[] { outer[i], outer[(i + 1) % 6], inner[(i + 1) % 6], inner[i] });
            using (LinearGradientBrush face = new LinearGradientBrush(new PointF(cx - r, cy - r), new PointF(cx + r, cy + r),
                Color.FromArgb(200, 240, 20), Color.FromArgb(30, 140, 20)))
                g.FillPolygon(face, inner);
            // The palm: a curved trunk and five fronds.
            float s = r / 30f;
            using (Pen trunk = new Pen(Color.FromArgb(8, 14, 8), 3.4f * s))
            {
                trunk.StartCap = LineCap.Round; trunk.EndCap = LineCap.Round;
                g.DrawBezier(trunk, cx + 4 * s, cy + 22 * s, cx + 6 * s, cy + 8 * s, cx + 2 * s, cy - 4 * s, cx - 2 * s, cy - 12 * s);
            }
            PointF top = new PointF(cx - 2 * s, cy - 12 * s);
            using (SolidBrush leaf = new SolidBrush(Color.FromArgb(8, 14, 8)))
            {
                Frond(g, leaf, top, new PointF(cx - 22 * s, cy - 6 * s), new PointF(cx - 14 * s, cy - 22 * s), s);
                Frond(g, leaf, top, new PointF(cx - 16 * s, cy + 4 * s), new PointF(cx - 22 * s, cy - 10 * s), s);
                Frond(g, leaf, top, new PointF(cx + 18 * s, cy - 4 * s), new PointF(cx + 12 * s, cy - 20 * s), s);
                Frond(g, leaf, top, new PointF(cx + 14 * s, cy + 6 * s), new PointF(cx + 20 * s, cy - 8 * s), s);
                Frond(g, leaf, top, new PointF(cx + 2 * s, cy - 26 * s), new PointF(cx - 6 * s, cy - 24 * s), s);
            }
            // A low sun line of the coast under the palm.
            using (Pen ground = new Pen(Color.FromArgb(8, 14, 8), 2.2f * s))
                g.DrawArc(ground, cx - 20 * s, cy + 18 * s, 40 * s, 12 * s, 200, 140);
        }

        static void Frond(Graphics g, Brush b, PointF from, PointF to, PointF bend, float s)
        {
            using (GraphicsPath p = new GraphicsPath())
            {
                p.AddBezier(from, bend, bend, to);
                PointF back = new PointF((bend.X + from.X) / 2 + 3 * s, (bend.Y + from.Y) / 2 + 5 * s);
                p.AddBezier(to, back, back, from);
                g.FillPath(b, p);
            }
        }

        static PointF[] Hex(float cx, float cy, float R)
        {
            PointF[] p = new PointF[6];
            for (int i = 0; i < 6; i++)
            {
                double a = Math.PI / 180 * (60 * i - 120); // first corner top left, pointy top
                p[i] = new PointF(cx + (float)(R * Math.Cos(a + Math.PI / 6)), cy + (float)(R * Math.Sin(a + Math.PI / 6)));
            }
            return p;
        }
    }
}
