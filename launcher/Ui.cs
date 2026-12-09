// The launcher's look and its settings file, taken over from DILIH's launcher (DropItLikeItsHot,
// launcher\Launcher.cs: the theme, the custom-drawn controls, the options rows and launcher.ini) with
// only the names of DILIH and its switches taken out. Launcher.cs is what is larp's.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows.Forms;

namespace Larp
{
    [ComImport, Guid("00021401-0000-0000-C000-000000000046")] class ShellLinkObject { }

    [ComImport, InterfaceType(ComInterfaceType.InterfaceIsIUnknown), Guid("000214F9-0000-0000-C000-000000000046")]
    interface IShellLinkW
    {
        void GetPath([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder file, int max, IntPtr data, uint flags);
        void GetIDList(out IntPtr list);
        void SetIDList(IntPtr list);
        void GetDescription([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder name, int max);
        void SetDescription([MarshalAs(UnmanagedType.LPWStr)] string name);
        void GetWorkingDirectory([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder dir, int max);
        void SetWorkingDirectory([MarshalAs(UnmanagedType.LPWStr)] string dir);
        void GetArguments([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder args, int max);
        void SetArguments([MarshalAs(UnmanagedType.LPWStr)] string args);
        void GetHotkey(out short key);
        void SetHotkey(short key);
        void GetShowCmd(out int cmd);
        void SetShowCmd(int cmd);
        void GetIconLocation([Out, MarshalAs(UnmanagedType.LPWStr)] StringBuilder path, int max, out int index);
        void SetIconLocation([MarshalAs(UnmanagedType.LPWStr)] string path, int index);
        void SetRelativePath([MarshalAs(UnmanagedType.LPWStr)] string path, uint reserved);
        void Resolve(IntPtr window, uint flags);
        void SetPath([MarshalAs(UnmanagedType.LPWStr)] string file);
    }

    // launcher.ini (%LOCALAPPDATA%\larp-nerr): key=value lines; in a value a line break is written as \n, a backslash as two.
    class Store
    {
        public static readonly string Dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "larp-nerr");
        public static readonly string LogDir = Path.Combine(Dir, "logs");
        readonly Dictionary<string, string> values = new Dictionary<string, string>();
        // The keys this launcher set since it last read or wrote the file, and the file's time then. When another
        // program wrote the file meanwhile (another copy of the launcher),
        // Save reads it again and puts only these keys over it, so what the other program wrote stays (before,
        // the launcher's copy, read at its start, replaced it when the window closed).
        readonly Dictionary<string, bool> changed = new Dictionary<string, bool>();
        DateTime written = DateTime.MinValue;
        static string File_ { get { return Path.Combine(Dir, "launcher.ini"); } }
        // After each Save: the package's options.ini is written from the store (Package.cs).
        public event Action Saved;

        public static Store Load()
        {
            Store s = new Store();
            s.written = WriteTime();
            Read(s.values);
            return s;
        }

        // The file's last write (MinValue: no file).
        static DateTime WriteTime()
        {
            try { return File.Exists(File_) ? File.GetLastWriteTimeUtc(File_) : DateTime.MinValue; }
            catch (Exception) { return DateTime.MinValue; }
        }

        // The file's keys into `into`; false when it could not be read.
        static bool Read(Dictionary<string, string> into)
        {
            try
            {
                foreach (string line in File.ReadAllLines(File_, Encoding.UTF8))
                {
                    int eq = line.IndexOf('=');
                    if (eq > 0) into[line.Substring(0, eq)] = Unescape(line.Substring(eq + 1));
                }
                return true;
            }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
            return false;
        }

        // \\ is a backslash, \n a line break (a path may hold "\n" itself).
        static string Unescape(string v)
        {
            StringBuilder b = new StringBuilder(v.Length);
            for (int i = 0; i < v.Length; i++)
            {
                if (v[i] == '\\' && i + 1 < v.Length) { i++; b.Append(v[i] == 'n' ? '\n' : v[i]); }
                else b.Append(v[i]);
            }
            return b.ToString();
        }

        public string Get(string key, string otherwise)
        {
            string v;
            return values.TryGetValue(key, out v) ? v : otherwise;
        }

        public bool Has(string key) { return values.ContainsKey(key); }

        public void Set(string key, string value)
        {
            value = value ?? "";
            string was;
            if (values.TryGetValue(key, out was) && was == value) return;
            values[key] = value;
            changed[key] = true;
        }

        public void Save()
        {
            try
            {
                Directory.CreateDirectory(Dir);
                Dictionary<string, string> disk = new Dictionary<string, string>();
                DateTime now = WriteTime();
                if (now != written && now != DateTime.MinValue && Read(disk))
                {
                    foreach (string key in changed.Keys) disk[key] = values[key];
                    values.Clear();
                    foreach (KeyValuePair<string, string> p in disk) values[p.Key] = p.Value;
                }
                List<string> lines = new List<string>();
                foreach (KeyValuePair<string, string> p in values) lines.Add(p.Key + "=" + p.Value.Replace("\r", "").Replace("\\", "\\\\").Replace("\n", "\\n"));
                lines.Sort(StringComparer.Ordinal);
                File.WriteAllLines(File_, lines.ToArray(), new UTF8Encoding(false));
                written = WriteTime();
                changed.Clear();
            }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
            if (Saved != null) Saved();
        }
    }

    class Opt
    {
        public string Key, Label, Otherwise, Hint;
        public string[] Values, Names;
        public bool Live;   // takes effect at once, in a running game
        public string Tip;      // a tooltip on the row (null: none)
        public string Disabled; // why the row is greyed out (null: it is not)
        public Opt(string key, string label, bool live, string otherwise, string[] values, string[] names, string hint)
        {
            Key = key; Label = label; Live = live; Otherwise = otherwise; Values = values; Names = names; Hint = hint;
        }
    }

    static class Scaling
    {
        static readonly float screen = ScreenDpi();
        public static readonly float Dpi = TestDpi() > 0 ? TestDpi() : screen;

        static float ScreenDpi()
        {
            try { using (Graphics g = Graphics.FromHwnd(IntPtr.Zero)) return g.DpiX > 0 ? g.DpiX : 96f; }
            catch (Exception) { return 96f; }
        }

        static float TestDpi()
        {
            float v;
            string t = Environment.GetEnvironmentVariable("LARP_LAUNCHER_TEST_DPI");
            return t != null && float.TryParse(t, NumberStyles.Float, CultureInfo.InvariantCulture, out v) && v >= 72f && v <= 480f ? v : 0f;
        }

        // A font of `points` as it looks at Dpi (the screen's own unless testing).
        public static Font Font(string name, float points)
        {
            return new Font(name, points * Dpi / screen);
        }

        public static void Fit(Form f)
        {
            float k = Dpi / 96f;
            if (Math.Abs(k - 1f) < 0.01f) return;
            Point at = f.Location;
            Size before = f.ClientSize;
            f.Scale(new SizeF(k, k));
            f.Location = at;
            // Windows keeps a window within the screen: what does not fit is reached by scrolling.
            Size full = new Size((int)Math.Round(before.Width * k), (int)Math.Round(before.Height * k));
            Rectangle work = Screen.FromPoint(at).WorkingArea;
            int chromeW = f.Width - f.ClientSize.Width, chromeH = f.Height - f.ClientSize.Height;
            if (full.Width + chromeW > work.Width || full.Height + chromeH > work.Height)
            {
                f.Size = new Size(Math.Min(full.Width + chromeW, work.Width), Math.Min(full.Height + chromeH, work.Height));
                f.AutoScroll = true;
                f.AutoScrollMinSize = full;
            }
        }
    }

    class ScaledForm : Form
    {
        bool fitted;

        public ScaledForm()
        {
            Icon mark = Theme.AppIcon();
            if (mark != null) Icon = mark;
        }

        protected override void OnHandleCreated(EventArgs e)
        {
            base.OnHandleCreated(e);
            Theme.DarkFrame(Handle);
        }

        protected override void OnLoad(EventArgs e)
        {
            if (!fitted) { fitted = true; Scaling.Fit(this); }
            base.OnLoad(e);
        }
    }

    enum ButtonKind { Primary, Secondary, Ghost }

    // The GTA-style display face for headings, the menu and the start button: Pricedown where it is installed
    // (Typodermic's licence does not allow shipping it inside a program), else Titan One, bundled in the exe
    // (SIL Open Font License: launcher\fonts\OFL.txt), else Bahnschrift.
    static class GtaFont
    {
        [DllImport("gdi32.dll")] static extern IntPtr AddFontMemResourceEx(IntPtr data, uint length, IntPtr reserved, ref uint fonts);
        static readonly System.Drawing.Text.PrivateFontCollection bundled = new System.Drawing.Text.PrivateFontCollection();
        public static readonly FontFamily Family = Find();

        static FontFamily Find()
        {
            foreach (string name in new string[] { "Pricedown Bl", "Pricedown" })
            {
                try
                {
                    using (Font f = new Font(name, 10f))
                        if (string.Equals(f.Name, name, StringComparison.OrdinalIgnoreCase)) return new FontFamily(name);
                }
                catch (Exception) { }
            }
            try
            {
                using (Stream s = typeof(GtaFont).Assembly.GetManifestResourceStream("Larp.TitanOne.ttf"))
                    if (s != null)
                    {
                        byte[] data = new byte[s.Length];
                        s.Read(data, 0, data.Length);
                        // Kept for the program's life: GDI+ and GDI both draw from this memory.
                        IntPtr at = Marshal.AllocCoTaskMem(data.Length);
                        Marshal.Copy(data, 0, at, data.Length);
                        bundled.AddMemoryFont(at, data.Length);
                        // Also for GDI, which Labels and TextRenderer draw with.
                        uint count = 0;
                        AddFontMemResourceEx(at, (uint)data.Length, IntPtr.Zero, ref count);
                        return bundled.Families[0];
                    }
            }
            catch (Exception) { }
            return new FontFamily("Bahnschrift");
        }

        public static Font Of(float points) { return new Font(Family, points * Scaling.Dpi / ScreenDpi()); }

        static float ScreenDpi()
        {
            try { using (Graphics g = Graphics.FromHwnd(IntPtr.Zero)) return g.DpiX > 0 ? g.DpiX : 96f; }
            catch (Exception) { return 96f; }
        }
    }

    // The look of every window: one dark palette with one accent colour, the fonts, and the drawing
    // helpers the custom-drawn controls below share. Sizes given to S() are pixels of a 96-DPI screen.
    static class Theme
    {
        // Larp Swizz's look: synthwave. Deep purple, hot pink, teal; everything pill-shaped.
        public static readonly Color Back = Color.FromArgb(19, 11, 34);        // the windows
        public static readonly Color Surface = Color.FromArgb(31, 19, 54);     // the cards on them
        public static readonly Color Panel = Color.FromArgb(46, 28, 78);       // fields and lists
        public static readonly Color Raised = Color.FromArgb(66, 40, 108);     // secondary buttons
        public static readonly Color Border = Color.FromArgb(82, 52, 128);
        public static readonly Color BorderHot = Color.FromArgb(150, 104, 214);
        public static readonly Color Text = Color.FromArgb(250, 242, 255);
        public static readonly Color Dim = Color.FromArgb(202, 182, 230);
        public static readonly Color Faint = Color.FromArgb(172, 150, 208);  // 4.5:1 or more on every surface
        public static readonly Color Accent = Color.FromArgb(255, 46, 151);    // hot pink
        public static readonly Color Accent2 = Color.FromArgb(0, 226, 208);    // teal
        public static readonly Color Sunset = Color.FromArgb(255, 140, 60);    // the sun's top, the Play button's end
        public static readonly Color OnAccent = Color.White;                   // text on the accent

        static readonly string Semibold = Face("Bahnschrift SemiBold", "Segoe UI Semibold", "Segoe UI");
        public static readonly Font Body = Scaling.Font(Face("Bahnschrift", "Segoe UI"), 10f);
        public static readonly Font Small = Scaling.Font(Face("Bahnschrift", "Segoe UI"), 9f);
        public static readonly Font Help = Scaling.Font("Segoe UI", 10f);
        public static readonly Font Strong = Scaling.Font(Semibold, 11f);
        public static readonly Font Caption = GtaFont.Of(9f);
        public static readonly Font Head = GtaFont.Of(26f);
        public static readonly Font Hero = GtaFont.Of(20f);
        public static readonly Font Title = GtaFont.Of(13f);    // the menu
        public static readonly Font Subtitle = GtaFont.Of(11f); // the info card's heading
        public static readonly Font Mono = Scaling.Font(Face("Cascadia Mono", "Consolas"), 9f);

        [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr window, int attribute, ref int value, int size);
        [DllImport("uxtheme.dll", CharSet = CharSet.Unicode)] static extern int SetWindowTheme(IntPtr window, string app, string ids);

        // The first of the font families that is installed.
        static string Face(params string[] names)
        {
            foreach (string name in names)
            {
                try
                {
                    using (Font f = new Font(name, 9f))
                        if (string.Equals(f.Name, name, StringComparison.OrdinalIgnoreCase)) return name;
                }
                catch (Exception) { }
            }
            return "Segoe UI";
        }

        // Pixels of a 96-DPI layout at the display's scaling (for what is drawn, not placed).
        public static int S(int pixels) { return (int)Math.Round(pixels * Scaling.Dpi / 96f); }

        public static Color Mix(Color a, Color b, double share)
        {
            return Color.FromArgb(
                (int)Math.Round(a.R + (b.R - a.R) * share),
                (int)Math.Round(a.G + (b.G - a.G) * share),
                (int)Math.Round(a.B + (b.B - a.B) * share));
        }

        // The colour behind a control: its nearest parent's that is not see-through.
        public static Color Behind(Control c)
        {
            while (c != null)
            {
                if (c.BackColor.A == 255) return c.BackColor;
                c = c.Parent;
            }
            return Back;
        }

        public static GraphicsPath Round(Rectangle r, int radius)
        {
            GraphicsPath p = new GraphicsPath();
            int d = Math.Max(2, Math.Min(2 * radius, Math.Min(r.Width, r.Height)));
            p.AddArc(r.X, r.Y, d, d, 180, 90);
            p.AddArc(r.Right - d, r.Y, d, d, 270, 90);
            p.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
            p.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
            p.CloseFigure();
            return p;
        }

        // A rounded box; Color.Empty leaves the fill or the edge out.
        public static void FillRound(Graphics g, Rectangle r, int radius, Color fill, Color edge)
        {
            if (r.Width < 2 || r.Height < 2) return;
            SmoothingMode was = g.SmoothingMode;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            using (GraphicsPath p = Round(r, radius))
            {
                if (!fill.IsEmpty) using (SolidBrush b = new SolidBrush(fill)) g.FillPath(b, p);
                if (!edge.IsEmpty) using (Pen pen = new Pen(edge)) g.DrawPath(pen, p);
            }
            g.SmoothingMode = was;
        }

        // A rounded box filled with a gradient from `from` to `to` at `angle` degrees.
        public static void FillRoundGradient(Graphics g, Rectangle r, int radius, Color from, Color to, float angle)
        {
            if (r.Width < 2 || r.Height < 2) return;
            SmoothingMode was = g.SmoothingMode;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            using (GraphicsPath p = Round(r, radius))
            using (LinearGradientBrush b = new LinearGradientBrush(Rectangle.Inflate(r, 1, 1), from, to, angle))
                g.FillPath(b, p);
            g.SmoothingMode = was;
        }

        // The mark: a synthwave sun, sunset orange into hot pink, its lower half cut by stripes, over a teal horizon.
        public static void Logo(Graphics g, Rectangle r)
        {
            SmoothingMode was = g.SmoothingMode;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            RectangleF sun = new RectangleF(r.X + r.Width * 0.06f, r.Y + r.Height * 0.04f, r.Width * 0.88f, r.Height * 0.88f);
            using (GraphicsPath disc = new GraphicsPath())
            {
                disc.AddEllipse(sun);
                using (Region keep = new Region(disc))
                {
                    // Stripes thicker toward the bottom, as the sun sinks.
                    float top = sun.Y + sun.Height * 0.50f, step = sun.Height * 0.11f;
                    for (int n = 0; n < 4; n++)
                    {
                        float gap = step * (0.18f + 0.12f * n);
                        keep.Exclude(new RectangleF(sun.X - 1, top + n * step, sun.Width + 2, gap));
                    }
                    using (LinearGradientBrush b = new LinearGradientBrush(Rectangle.Round(sun), Mix(Sunset, Color.Yellow, 0.25), Accent, 90f))
                        g.FillRegion(b, keep);
                }
            }
            using (Pen horizon = new Pen(Accent2, Math.Max(1.5f, r.Height / 18f)))
            {
                horizon.StartCap = LineCap.Round; horizon.EndCap = LineCap.Round;
                float y = r.Y + r.Height * 0.93f;
                g.DrawLine(horizon, r.X + r.Width * 0.02f, y, r.Right - r.Width * 0.02f, y);
            }
            g.SmoothingMode = was;
        }

        static Icon appIcon;

        // The mark as the windows' icon (null if it cannot be made).
        public static Icon AppIcon()
        {
            if (appIcon != null) return appIcon;
            try
            {
                using (Bitmap b = new Bitmap(32, 32))
                {
                    using (Graphics g = Graphics.FromImage(b)) Logo(g, new Rectangle(0, 0, 32, 32));
                    appIcon = Icon.FromHandle(b.GetHicon());
                }
            }
            catch (Exception) { }
            return appIcon;
        }

        // A dark title bar in the window's own colour, where Windows has one (10 from 1809, 11).
        public static void DarkFrame(IntPtr window)
        {
            try
            {
                int on = 1;
                if (DwmSetWindowAttribute(window, 20, ref on, 4) != 0) DwmSetWindowAttribute(window, 19, ref on, 4);
                int colour = Back.R | Back.G << 8 | Back.B << 16;
                DwmSetWindowAttribute(window, 35, ref colour, 4);   // the caption (Windows 11)
            }
            catch (Exception) { }
        }

        // Dark scroll bars for a control of this program, where Windows has them.
        public static void DarkScroll(Control c)
        {
            try { SetWindowTheme(c.Handle, "DarkMode_Explorer", null); }
            catch (Exception) { }
        }

        public static Button Button(string text, bool accent)
        {
            return Button(text, accent ? ButtonKind.Primary : ButtonKind.Secondary);
        }

        public static Button Button(string text, ButtonKind kind)
        {
            FlatButton b = new FlatButton(kind);
            b.Text = text;
            b.Font = kind == ButtonKind.Primary ? Strong : Body;
            b.Height = kind == ButtonKind.Primary ? 34 : 32;
            return b;
        }

        public static Label Label(string text, Font font, Color color)
        {
            Label l = new Label();
            l.Text = text; l.Font = font; l.ForeColor = color; l.BackColor = Color.Transparent; l.AutoSize = true;
            l.UseMnemonic = false;
            return l;
        }

        // The head of a window: the mark, the title in a pink-to-teal gradient, a line under it, and a neon rule.
        public static void Header(Control host, int x, int y, int width, string title, string under)
        {
            Banner b = new Banner(title, under);
            b.SetBounds(x, y, width, 84);
            host.Controls.Add(b);
        }
    }

    class Banner : Control
    {
        readonly string title, under;

        public Banner(string title, string under)
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
            this.title = title; this.under = under;
            TabStop = false;
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            g.Clear(Theme.Behind(Parent));
            int side = Theme.S(60);
            Theme.Logo(g, new Rectangle(0, (Height - Theme.S(8) - side) / 2, side, side));
            SmoothingMode was = g.SmoothingMode;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.TextRenderingHint = System.Drawing.Text.TextRenderingHint.AntiAliasGridFit;
            int left = side + Theme.S(16);
            float em = Theme.Head.SizeInPoints * g.DpiY / 72f;
            int underY = Theme.S(50);
            using (GraphicsPath p = new GraphicsPath())
            {
                p.AddString(title, Theme.Head.FontFamily, (int)Theme.Head.Style, em, new PointF(left, 0), StringFormat.GenericTypographic);
                RectangleF box = p.GetBounds();
                if (box.Width > 0)
                {
                    using (LinearGradientBrush b = new LinearGradientBrush(new RectangleF(box.X - 1, box.Y, box.Width + 2, box.Height), Theme.Accent, Theme.Accent2, 0f))
                        g.FillPath(b, p);
                    underY = (int)box.Bottom + Theme.S(6);
                }
            }
            g.SmoothingMode = was;
            TextRenderer.DrawText(g, under, Theme.Strong, new Point(left + Theme.S(2), underY), Theme.Accent2, TextFormatFlags.NoPrefix | TextFormatFlags.NoPadding);
            Rectangle rule = new Rectangle(0, Height - Theme.S(3), Width, Theme.S(2));
            using (LinearGradientBrush b = new LinearGradientBrush(Rectangle.Inflate(rule, 1, 1), Theme.Accent, Theme.Accent2, 0f))
                g.FillRectangle(b, rule);
        }
    }


    // A flat button with rounded corners: the primary one filled with the accent, a secondary one grey,
    // a ghost one text only until the mouse is over it.
    class FlatButton : Button
    {
        readonly ButtonKind kind;
        bool hover, down;
        public bool PlayMark;   // a play triangle before the text
        public bool LeftText;   // the text at the left (the sidebar's tools)

        public FlatButton(ButtonKind kind)
        {
            this.kind = kind;
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
            FlatStyle = FlatStyle.Flat;
            FlatAppearance.BorderSize = 0;
        }

        protected override void OnMouseEnter(EventArgs e) { hover = true; Invalidate(); base.OnMouseEnter(e); }
        protected override void OnMouseLeave(EventArgs e) { hover = false; down = false; Invalidate(); base.OnMouseLeave(e); }
        protected override void OnMouseDown(MouseEventArgs e) { if (e.Button == MouseButtons.Left) down = true; Invalidate(); base.OnMouseDown(e); }
        protected override void OnMouseUp(MouseEventArgs e) { down = false; Invalidate(); base.OnMouseUp(e); }
        protected override void OnEnabledChanged(EventArgs e) { Invalidate(); base.OnEnabledChanged(e); }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            Color behind = Theme.Behind(Parent);
            g.Clear(behind);
            Color fill, edge, ink;
            if (kind == ButtonKind.Primary)
            {
                fill = down ? Theme.Mix(Theme.Accent, Color.Black, 0.14) : hover ? Theme.Mix(Theme.Accent, Color.White, 0.16) : Theme.Accent;
                edge = fill; ink = Theme.OnAccent;
            }
            else if (kind == ButtonKind.Secondary)
            {
                fill = down ? Theme.Panel : hover ? Theme.Mix(Theme.Raised, Color.White, 0.08) : Theme.Raised;
                edge = hover ? Theme.BorderHot : Theme.Mix(Theme.Raised, Color.White, 0.10); ink = Theme.Text;
            }
            else
            {
                fill = down ? Theme.Panel : hover ? Theme.Raised : behind;
                edge = fill; ink = hover ? Theme.Text : Theme.Dim;
            }
            if (!Enabled)
            {
                fill = kind == ButtonKind.Ghost ? behind : Theme.Mix(behind, Theme.Raised, 0.5);
                edge = fill; ink = Theme.Faint;
            }
            Rectangle box = new Rectangle(0, 0, Width - 1, Height - 1);
            int pill = Height / 2;
            if (kind == ButtonKind.Primary && Enabled)
            {
                // Hot pink into sunset orange; lighter under the mouse, darker pressed.
                double shade = down ? -0.15 : hover ? 0.15 : 0;
                Color a = shade < 0 ? Theme.Mix(Theme.Accent, Color.Black, -shade) : Theme.Mix(Theme.Accent, Color.White, shade);
                Color b = shade < 0 ? Theme.Mix(Theme.Sunset, Color.Black, -shade) : Theme.Mix(Theme.Sunset, Color.White, shade);
                Theme.FillRoundGradient(g, box, pill, a, b, 0f);
            }
            else Theme.FillRound(g, box, pill, fill, edge);
            if (Focused && ShowFocusCues)
                Theme.FillRound(g, Rectangle.Inflate(box, -Theme.S(3), -Theme.S(3)), pill - Theme.S(3), Color.Empty, kind == ButtonKind.Primary ? Theme.OnAccent : Theme.Accent);
            TextFormatFlags flags = TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine | TextFormatFlags.NoPrefix | TextFormatFlags.NoPadding;
            Size text = TextRenderer.MeasureText(g, Text, Font, new Size(int.MaxValue, int.MaxValue), flags);
            int mark = PlayMark ? Theme.S(16) : 0, gap = PlayMark ? Theme.S(12) : 0;
            int left = LeftText ? Theme.S(18) : Math.Max(Theme.S(6), (Width - mark - gap - text.Width) / 2);
            if (PlayMark)
            {
                int half = Theme.S(6), mid = Height / 2;
                SmoothingMode was = g.SmoothingMode;
                g.SmoothingMode = SmoothingMode.AntiAlias;
                using (SolidBrush b = new SolidBrush(ink))
                    g.FillPolygon(b, new PointF[] { new PointF(left, mid - half), new PointF(left + mark, mid), new PointF(left, mid + half) });
                g.SmoothingMode = was;
            }
            TextRenderer.DrawText(g, Text, Font, new Rectangle(left + mark + gap, 0, Width - left - mark - gap - Theme.S(4), Height), ink, flags | TextFormatFlags.EndEllipsis);
        }
    }

    // A drop-down list drawn in the theme's colours (the field and the list's rows).
    class ThemedCombo : ComboBox
    {
        bool hover;

        public ThemedCombo()
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
            DropDownStyle = ComboBoxStyle.DropDownList;
            DrawMode = DrawMode.OwnerDrawVariable;
            FlatStyle = FlatStyle.Flat;
            BackColor = Theme.Panel; ForeColor = Theme.Text; Font = Theme.Body;
            // (An owner-drawn list's height is its row's and 6 pixels: the scaling of the form leaves it alone.)
            ItemHeight = Theme.S(28) - 6;
            // The opened list's height is set in OnDropDown, from its rows' own height (RowHeight). Left to
            // itself Windows Forms takes ItemHeight for a row, which is the closed field's and less than a
            // row's: a list of two showed one row, the other only by scrolling.
            IntegralHeight = false;
        }

        // A row of the opened list, in the display's pixels; at most this many rows before the list scrolls.
        static int RowHeight { get { return Theme.S(26); } }
        const int MostRows = 14;

        protected override void OnMeasureItem(MeasureItemEventArgs e) { e.ItemHeight = RowHeight; }
        protected override void OnMouseEnter(EventArgs e) { hover = true; Invalidate(); base.OnMouseEnter(e); }
        protected override void OnMouseLeave(EventArgs e) { hover = false; Invalidate(); base.OnMouseLeave(e); }
        protected override void OnGotFocus(EventArgs e) { Invalidate(); base.OnGotFocus(e); }
        protected override void OnLostFocus(EventArgs e) { Invalidate(); base.OnLostFocus(e); }
        protected override void OnSelectedIndexChanged(EventArgs e) { Invalidate(); base.OnSelectedIndexChanged(e); }
        protected override void OnEnabledChanged(EventArgs e) { Invalidate(); base.OnEnabledChanged(e); }
        protected override void OnDropDownClosed(EventArgs e) { Invalidate(); base.OnDropDownClosed(e); }

        // The list is as wide as its longest row, and as high as its rows (and its border's two pixels).
        protected override void OnDropDown(EventArgs e)
        {
            int widest = Width;
            foreach (object item in Items)
                widest = Math.Max(widest, TextRenderer.MeasureText(Convert.ToString(item), Font).Width + Theme.S(18));
            DropDownWidth = widest;
            DropDownHeight = Math.Max(1, Math.Min(Items.Count, MostRows)) * RowHeight + 2;
            Invalidate();
            base.OnDropDown(e);
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            Color behind = Theme.Behind(Parent);
            g.Clear(behind);
            Color fill = Enabled ? Theme.Panel : Theme.Mix(behind, Theme.Panel, 0.45);
            Color edge = !Enabled ? Theme.Mix(behind, Theme.Border, 0.6) : Focused || DroppedDown ? Theme.Accent : hover ? Theme.BorderHot : Theme.Border;
            Theme.FillRound(g, new Rectangle(0, 0, Width - 1, Height - 1), Height / 2, fill, edge);
            int arrow = Theme.S(26);
            if (SelectedIndex >= 0)
                TextRenderer.DrawText(g, Convert.ToString(Items[SelectedIndex]), Font, new Rectangle(Theme.S(14), 0, Width - Theme.S(14) - arrow, Height),
                    Enabled ? Theme.Text : Theme.Faint, TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine | TextFormatFlags.NoPrefix | TextFormatFlags.EndEllipsis | TextFormatFlags.NoPadding);
            float cx = Width - arrow / 2f - Theme.S(6), cy = Height / 2f, a = Theme.S(4);
            SmoothingMode was = g.SmoothingMode;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            using (Pen pen = new Pen(Enabled ? Theme.Dim : Theme.Faint, Math.Max(1.4f, Theme.S(3) / 2f)))
            {
                pen.StartCap = LineCap.Round; pen.EndCap = LineCap.Round; pen.LineJoin = LineJoin.Round;
                g.DrawLines(pen, new PointF[] { new PointF(cx - a, cy - a / 2), new PointF(cx, cy + a / 2), new PointF(cx + a, cy - a / 2) });
            }
            g.SmoothingMode = was;
        }

        protected override void OnDrawItem(DrawItemEventArgs e)
        {
            if (e.Index < 0) return;
            bool chosen = (e.State & DrawItemState.Selected) != 0;
            using (SolidBrush b = new SolidBrush(chosen ? Theme.Mix(Theme.Panel, Theme.Accent, 0.30) : Theme.Panel)) e.Graphics.FillRectangle(b, e.Bounds);
            Rectangle text = new Rectangle(e.Bounds.X + Theme.S(9), e.Bounds.Y, e.Bounds.Width - Theme.S(12), e.Bounds.Height);
            TextRenderer.DrawText(e.Graphics, Convert.ToString(Items[e.Index]), Font, text, Theme.Text,
                TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine | TextFormatFlags.NoPrefix | TextFormatFlags.NoPadding);
        }
    }

    // A text box in a rounded field (the box itself has no border of its own).
    class FieldBox : Panel
    {
        public readonly TextBox Box = new TextBox();

        public FieldBox(bool lines)
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
            BackColor = Theme.Panel;
            Box.BorderStyle = BorderStyle.None;
            Box.BackColor = Theme.Panel; Box.ForeColor = Theme.Text; Box.Font = Theme.Body;
            Box.Multiline = lines;
            Box.Enter += delegate { Invalidate(); };
            Box.Leave += delegate { Invalidate(); };
            Box.HandleCreated += delegate { Theme.DarkScroll(Box); };
            Controls.Add(Box);
        }

        // (Placed here, not by the form's scaling: a one-line box is as high as its font.)
        protected override void OnLayout(LayoutEventArgs e)
        {
            base.OnLayout(e);
            int side = Box.Multiline ? Theme.S(12) : Theme.S(14);
            if (Box.Multiline) Box.SetBounds(side, Theme.S(8), Width - side - Theme.S(8), Height - 2 * Theme.S(8));
            else Box.SetBounds(side, (Height - Box.Height) / 2, Width - 2 * side, Box.Height);
        }

        protected override void OnClick(EventArgs e) { Box.Focus(); base.OnClick(e); }

        protected override void OnPaintBackground(PaintEventArgs e)
        {
            e.Graphics.Clear(Theme.Behind(Parent));
            Theme.FillRound(e.Graphics, new Rectangle(0, 0, Width - 1, Height - 1), Box.Multiline ? Theme.S(14) : Height / 2, Theme.Panel, Box.Focused && !Box.ReadOnly ? Theme.Accent : Theme.Border);
        }
    }

    // A read-only path in a box too narrow for it: its start and as much of its end as fits, with an ellipsis
    // between ("C:\…\larp\cache"), and the whole path when the mouse is over it.
    static class PathText
    {
        static readonly ToolTip tips = new ToolTip();

        public static void Show(TextBox box, string full) { Show(box, full, ""); }

        // `note` follows the path whole (only the path is shortened); the tooltip has both.
        public static void Show(TextBox box, string full, string note)
        {
            if (box.Tag == null) box.SizeChanged += delegate { Fit(box); };
            box.Tag = new string[] { full, note };
            tips.SetToolTip(box, full + note);
            Fit(box);
        }

        static void Fit(TextBox box)
        {
            string[] parts = box.Tag as string[];
            if (parts == null) return;
            Func<string, int> width = s => TextRenderer.MeasureText(s, box.Font, Size.Empty, TextFormatFlags.NoPadding | TextFormatFlags.SingleLine).Width;
            int room = box.ClientSize.Width - Theme.S(4);
            box.Text = room <= 0 ? parts[0] + parts[1] : Shorten(parts[0], Math.Max(1, room - width(parts[1])), width) + parts[1];
        }

        // `full` if it fits `room`; else its start up to the first separator, an ellipsis, and the longest end
        // that fits, cut at a separator where one leaves enough of it.
        public static string Shorten(string full, int room, Func<string, int> width)
        {
            if (width(full) <= room) return full;
            const string dots = "\u2026";
            int first = full.IndexOfAny(new char[] { '\\', '/' });
            string head = first >= 0 && first < full.Length - 1 ? full.Substring(0, first + 1) : "";
            for (int i = head.Length; i < full.Length; i++)
            {
                if (full[i] != '\\' && full[i] != '/') continue;
                string s = head + dots + full.Substring(i);
                if (width(s) <= room) return s;
            }
            for (int i = head.Length; i < full.Length; i++)
            {
                string s = dots + full.Substring(i);
                if (width(s) <= room) return s;
            }
            return dots;
        }
    }

    // A card: a rounded surface that groups rows, with a small title.
    class Section : Panel
    {
        public Section(string title)
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
            BackColor = Theme.Surface;
            if (title.Length == 0) return;
            Label l = Theme.Label(title.ToUpperInvariant(), Theme.Caption, Theme.Accent2);
            l.Location = new Point(18, 13);
            Controls.Add(l);
        }

        protected override void OnPaintBackground(PaintEventArgs e)
        {
            e.Graphics.Clear(Theme.Behind(Parent));
            Theme.FillRound(e.Graphics, new Rectangle(0, 0, Width - 1, Height - 1), Theme.S(22), Theme.Surface, Theme.Border);
        }
    }

    // The card that explains the setting in hand: its name and its text, which scrolls when it is long.
    class HelpPane : Section
    {
        readonly Label heading, body;
        readonly Panel scroll = new Panel();

        public HelpPane() : base("Info")
        {
            heading = Theme.Label("", Theme.Subtitle, Theme.Text);
            heading.AutoSize = false; heading.AutoEllipsis = true;
            body = Theme.Label("", Theme.Help, Theme.Dim);
            body.Location = new Point(0, 0);
            scroll.BackColor = Theme.Surface;
            scroll.AutoScroll = true;
            scroll.Controls.Add(body);
            scroll.HandleCreated += delegate { Theme.DarkScroll(scroll); };
            scroll.Layout += delegate { Wrap(); };
            Controls.Add(heading);
            Controls.Add(scroll);
        }

        // In pixels of the 96-DPI layout, before the form is scaled.
        public void Place(int x, int y, int width, int height)
        {
            SetBounds(x, y, width, height);
            heading.SetBounds(18, 36, width - 36, 24);
            scroll.SetBounds(18, 66, width - 18 - 5, height - 66 - 12);
        }

        // The text's lines end before the place of the scroll bar.
        void Wrap()
        {
            int width = Math.Max(60, scroll.Width - SystemInformation.VerticalScrollBarWidth - Theme.S(6));
            if (body.MaximumSize.Width != width || body.MaximumSize.Height != 0) body.MaximumSize = new Size(width, 0);
        }

        public void Set(string title, string text)
        {
            heading.Text = title;
            body.Text = text;
            scroll.AutoScrollPosition = new Point(0, 0);
        }
    }

    // The mark, as a control.
    class LogoBox : Control
    {
        public LogoBox()
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
            TabStop = false;
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            e.Graphics.Clear(Theme.Behind(Parent));
            int side = Math.Min(Width, Height);
            Theme.Logo(e.Graphics, new Rectangle(0, 0, side, side));
        }
    }

    // A few words in a rounded tag.
    class Pill : Control
    {
        readonly Color ink;

        public Pill(string text, Color ink)
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
            this.ink = ink;
            Text = text; Font = Theme.Small; TabStop = false;
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            Color behind = Theme.Behind(Parent);
            e.Graphics.Clear(behind);
            Theme.FillRound(e.Graphics, new Rectangle(0, 0, Width - 1, Height - 1), Height / 2, Theme.Mix(behind, ink, 0.16), Color.Empty);
            TextRenderer.DrawText(e.Graphics, Text, Font, ClientRectangle, ink,
                TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine | TextFormatFlags.NoPrefix);
        }
    }

    // The rows of options: a label and a list each.
    class OptionsPanel : Panel
    {
        readonly Store store;
        readonly Opt[] options;
        readonly Dictionary<string, ComboBox> boxes = new Dictionary<string, ComboBox>();
        bool filling;
        // The card with the text of the setting in hand: placed by the window, beside the rows.
        public readonly HelpPane Help;
        readonly ToolTip tips = new ToolTip();
        // The labels' column: wide enough for the longest ("Controller button prompts", 178 px at 96 DPI).
        public const int LabelWidth = 188, RowPitch = 32;
        public event Action<Opt> Changed;

        public OptionsPanel(Store store, int width, Opt[] list) : this(store, width, list, null) { }

        // `help`: the card another panel already shows (null: one of its own).
        public OptionsPanel(Store store, int width, Opt[] list, HelpPane help)
        {
            this.store = store;
            Help = help ?? new HelpPane();
            options = list;
            BackColor = Theme.Surface;
            Width = width;
            int y = 0;
            foreach (Opt o in options)
            {
                Label l = Theme.Label(o.Label, Theme.Body, Theme.Text);
                // Kept within its column: a label still too long for it ends in an ellipsis (and shows whole
                // when the mouse is over it) instead of running under the list.
                l.AutoSize = false;
                l.AutoEllipsis = true;
                l.TextAlign = ContentAlignment.MiddleLeft;
                l.SetBounds(0, y, LabelWidth - 6, 28);
                Controls.Add(l);
                ComboBox c = new ThemedCombo();
                c.Location = new Point(LabelWidth, y);
                c.Width = width - LabelWidth;
                c.Items.AddRange(o.Names);
                c.Tag = o;
                c.SelectedIndexChanged += OnPick;
                c.Enter += delegate(object sender, EventArgs e) { Opt t = (Opt)((ComboBox)sender).Tag; Help.Set(t.Label, t.Hint); };
                // A greyed-out list shows no tooltip of its own: the label carries it.
                string tip = o.Disabled ?? o.Tip;
                if (tip != null) { tips.SetToolTip(l, tip); tips.SetToolTip(c, tip); }
                if (o.Disabled != null) c.Enabled = false;
                Controls.Add(c);
                boxes[o.Key] = c;
                y += RowPitch;
            }
            Height = y - (RowPitch - 28);
            if (help == null) Help.Set("Settings", "Select a setting to read what it does.");
            Fill();
        }

        // Selections from the store.
        public void Fill()
        {
            filling = true;
            foreach (Opt o in options)
            {
                ComboBox c = boxes[o.Key];
                int at = Array.IndexOf(o.Values, store.Get(o.Key, o.Otherwise));
                c.SelectedIndex = at < 0 ? Array.IndexOf(o.Values, o.Otherwise) : at;
            }
            filling = false;
        }

        void OnPick(object sender, EventArgs e)
        {
            if (filling) return;
            ComboBox c = (ComboBox)sender;
            Opt o = (Opt)c.Tag;
            if (c.SelectedIndex < 0) return;
            store.Set(o.Key, o.Values[c.SelectedIndex]);
            store.Save();
            Help.Set(o.Label, o.Hint);
            if (Changed != null) Changed(o);
        }
    }
}
