// The loading screen: shown over the launcher's window while `larp precompile` runs, in place of larp's
// console window. larp's progress bar (its error stream; crates\larp-gpu\src\pipeline\precompile.rs, line())
// is read by the launcher (Launcher.cs, Precompile) and drawn here in the launcher's look.
using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Globalization;
using System.Text.RegularExpressions;
using System.Windows.Forms;

namespace Larp
{
    // One reading of larp's bar: "pipelines [#######....] 50/200  12/s  ETA 1:02:05  compiled 3, from cache 47".
    class PrecompileProgress
    {
        public string What;                       // "shaders" or "pipelines"
        public long Done, Total;
        public long Rate;                         // a second
        public long Left;                         // seconds, at that rate
        public long Compiled = -1, Cached = -1;   // pipelines only (-1: not told)

        static readonly Regex Bar = new Regex(
            @"^(shaders|pipelines)\s+\[[#.]*\]\s+(\d+)/(\d+)\s+(\d+)/s\s+ETA\s+(\d+):(\d\d):(\d\d)(?:\s+compiled (\d+), from cache (\d+))?",
            RegexOptions.Compiled);

        // The reading a line of larp's is (null: another line).
        public static PrecompileProgress Parse(string line)
        {
            Match m = Bar.Match((line ?? "").TrimStart());
            if (!m.Success) return null;
            PrecompileProgress p = new PrecompileProgress();
            long hours, minutes, seconds;
            p.What = m.Groups[1].Value;
            if (!long.TryParse(m.Groups[2].Value, out p.Done) || !long.TryParse(m.Groups[3].Value, out p.Total)
                || !long.TryParse(m.Groups[4].Value, out p.Rate) || !long.TryParse(m.Groups[5].Value, out hours)
                || !long.TryParse(m.Groups[6].Value, out minutes) || !long.TryParse(m.Groups[7].Value, out seconds))
                return null;
            p.Left = hours * 3600 + minutes * 60 + seconds;
            if (m.Groups[8].Success && (!long.TryParse(m.Groups[8].Value, out p.Compiled) || !long.TryParse(m.Groups[9].Value, out p.Cached)))
                p.Compiled = p.Cached = -1;
            return p;
        }

        // The part done, 0 to 1 (nothing to do: all of it).
        public double Share { get { return Total > 0 ? Math.Min(1.0, (double)Done / Total) : 1.0; } }

        // "about 3 min left", from seconds.
        public static string LeftText(long seconds)
        {
            if (seconds < 60) return "under a minute left";
            long minutes = (seconds + 59) / 60;
            if (minutes < 60) return "about " + minutes + " min left";
            return "about " + minutes / 60 + " h " + minutes % 60 + " min left";
        }

        public static string Title(string what)
        {
            return what == "shaders" ? "Translating the game's shaders" : "Building pipelines";
        }
    }

    // The screen itself: a sun on the horizon, a grid coming toward the viewer, and a card with what larp is at.
    class LoadingScreen : Control
    {
        static readonly string[] Tips = {
            "Skipping is safe: the game builds what is missing at its menu and while you play.",
            "This only runs again after an update, a new graphics driver or changed settings.",
            "A run cut short is not lost: the next one goes on where this one stopped.",
            "F10 in the game opens its settings menu: DLSS, frame generation, ray tracing.",
            "F9 in the game shows the performance panel: frame rate, frame time, memory.",
            "Alt+Enter in the game switches between borderless and a window.",
            "Rebind anything under CONTROLS: up to three keys for each action.",
            "Short on card memory? Try the Low-end preset under CONTACTS.",
            "The first start after a driver update takes longer: every pipeline is built once.",
        };

        readonly Timer tick = new Timer();
        readonly Button skip;
        PrecompileProgress progress;   // null: larp has not shown a bar yet
        string stage = "";
        int frames, tip;
        DateTime began;
        public event Action Skipped;

        public LoadingScreen()
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
            // The card's colour: the button on it is drawn over this.
            BackColor = Theme.Surface;
            Visible = false;
            TabStop = false;
            skip = Theme.Button("SKIP", ButtonKind.Secondary);
            skip.Click += delegate { skip.Enabled = false; if (Skipped != null) Skipped(); };
            Controls.Add(skip);
            tick.Interval = 40;
            tick.Tick += delegate { frames++; Invalidate(); };
        }

        // The button is placed here in the screen's own pixels (Place), not by the form's scaling.
        protected override bool ScaleChildren { get { return false; } }

        // Shown, saying `first` until larp shows a bar; the button reads `skipText` (null: no button, there is
        // nothing to skip).
        public void Begin(string first, string skipText)
        {
            progress = null;
            stage = first;
            frames = 0;
            began = DateTime.Now;
            tip = new Random().Next(Tips.Length);
            skip.Visible = skipText != null;
            skip.Text = skipText ?? "";
            skip.Enabled = true;
            Place();
            Visible = true;
            BringToFront();
            if (skip.Visible) skip.Focus();
            tick.Start();
        }

        public void End()
        {
            tick.Stop();
            Visible = false;
        }

        public void Progress(PrecompileProgress p)
        {
            progress = p;
            stage = PrecompileProgress.Title(p.What);
            Invalidate();
        }

        // A line of larp's that is not a bar: the ones that say where it is.
        public void Said(string line)
        {
            if (line.IndexOf("shader containers in", StringComparison.Ordinal) >= 0) { progress = null; stage = PrecompileProgress.Title("shaders"); }
            else if (line.IndexOf("up to date", StringComparison.Ordinal) >= 0) { progress = null; stage = "Up to date"; }
            Invalidate();
        }

        int Horizon { get { return (int)(Height * 0.46); } }

        Rectangle Card()
        {
            int w = Math.Min(Width - 2 * Theme.S(48), Theme.S(700)), h = Theme.S(250), horizon = Horizon;
            return new Rectangle((Width - w) / 2, horizon + Math.Max(Theme.S(24), (Height - horizon - h) / 2), w, h);
        }

        void Place()
        {
            Rectangle c = Card();
            int w = Theme.S(120), h = Theme.S(36);
            skip.SetBounds(c.Right - Theme.S(26) - w, c.Bottom - Theme.S(22) - h, w, h);
        }

        protected override void OnResize(EventArgs e) { base.OnResize(e); Place(); }

        protected override void Dispose(bool disposing)
        {
            if (disposing) tick.Dispose();
            base.Dispose(disposing);
        }

        static string N(long v) { return v.ToString("N0", CultureInfo.InvariantCulture); }

        // `text` filled hot pink into teal over `span` pixels from `x`.
        static void GradientText(Graphics g, string text, Font font, float x, float y, float span)
        {
            using (GraphicsPath p = new GraphicsPath())
            using (LinearGradientBrush b = new LinearGradientBrush(new RectangleF(x - 1, y - 1, span + 2, font.Height + 4), Theme.Accent, Theme.Accent2, 0f))
            {
                p.AddString(text, font.FontFamily, (int)font.Style, font.SizeInPoints * g.DpiY / 72f, new PointF(x, y), StringFormat.GenericTypographic);
                g.FillPath(b, p);
            }
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            int W = Width, H = Height, horizon = Horizon;
            if (W < 20 || H < 20) return;
            g.SmoothingMode = SmoothingMode.AntiAlias;
            const TextFormatFlags Line = TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine | TextFormatFlags.NoPrefix | TextFormatFlags.NoPadding | TextFormatFlags.EndEllipsis;

            // The sky, dusk toward the horizon; the ground; the sun setting behind the horizon (the mark without
            // its own horizon line, which falls below ours and is cut off).
            using (LinearGradientBrush sky = new LinearGradientBrush(new Rectangle(0, -1, W, horizon + 2), Theme.Back, Theme.Mix(Theme.Back, Theme.Accent, 0.28), 90f))
                g.FillRectangle(sky, 0, 0, W, horizon);
            using (SolidBrush ground = new SolidBrush(Theme.Mix(Theme.Back, Color.Black, 0.35)))
                g.FillRectangle(ground, 0, horizon, W, H - horizon);
            int sun = Math.Min((int)(H * 0.36), (int)(W * 0.44));
            g.SetClip(new Rectangle(0, 0, W, horizon));
            Theme.Logo(g, new Rectangle((W - sun) / 2, horizon - (int)(sun * 0.84), sun, sun));
            g.ResetClip();

            // The grid: lines running to the horizon, and lines across that come toward the viewer.
            g.SmoothingMode = SmoothingMode.AntiAlias;
            g.SetClip(new Rectangle(0, horizon, W, H - horizon));
            float mid = W / 2f, near = W / 6f, far = W / 60f;
            using (Pen pen = new Pen(Color.FromArgb(80, Theme.Accent), 1f))
                for (int k = -14; k <= 14; k++) g.DrawLine(pen, mid + k * far, horizon, mid + k * near, H);
            double travel = (frames % 50) / 50.0;
            for (int i = 0; i < 12; i++)
            {
                double z = (i + travel) / 12.0;
                float y = horizon + (float)((H - horizon) * z * z);
                using (Pen pen = new Pen(Color.FromArgb(40 + (int)(170 * z), Theme.Accent), 1f + (float)z))
                    g.DrawLine(pen, 0, y, W, y);
            }
            g.ResetClip();
            using (Pen glow = new Pen(Color.FromArgb(70, Theme.Accent2), Theme.S(6))) g.DrawLine(glow, 0, horizon, W, horizon);
            using (Pen line = new Pen(Theme.Accent2, Math.Max(2f, Theme.S(2)))) g.DrawLine(line, 0, horizon, W, horizon);

            // The card: LOADING and the share done, what larp is at, the bar, the counts, a tip.
            Rectangle c = Card();
            Theme.FillRound(g, c, Theme.S(22), Theme.Surface, Theme.Border);
            int x = c.X + Theme.S(26), right = c.Right - Theme.S(26), top = c.Y + Theme.S(18);
            GradientText(g, "LOADING" + new string('.', frames / 10 % 4), Theme.Head, x, top, Theme.S(280));
            if (progress != null)
                TextRenderer.DrawText(g, ((int)(progress.Share * 100)).ToString(CultureInfo.InvariantCulture) + "%", Theme.Hero,
                    new Rectangle(right - Theme.S(160), top, Theme.S(160), Theme.S(44)), Theme.Text, Line | TextFormatFlags.Right);
            TextRenderer.DrawText(g, stage, Theme.Strong, new Rectangle(x, c.Y + Theme.S(68), right - x, Theme.S(24)), Theme.Accent2, Line);

            Rectangle track = new Rectangle(x, c.Y + Theme.S(100), right - x, Theme.S(20));
            Theme.FillRound(g, track, track.Height / 2, Theme.Panel, Theme.Border);
            using (GraphicsPath pill = Theme.Round(track, track.Height / 2))
            {
                g.SetClip(pill);
                if (progress != null)
                {
                    // One gradient over the whole track, shown as far as the share done (a round end).
                    int w = (int)Math.Round(track.Width * progress.Share);
                    if (w > 0)
                        using (GraphicsPath done = Theme.Round(new Rectangle(track.X, track.Y, Math.Max(w, track.Height), track.Height), track.Height / 2))
                        using (LinearGradientBrush b = new LinearGradientBrush(Rectangle.Inflate(track, 1, 1), Theme.Accent, Theme.Sunset, 0f))
                            g.FillPath(b, done);
                }
                else
                {
                    // Nothing counted yet: a light going back and forth.
                    int w = track.Width / 4;
                    double t = (frames % 80) / 80.0, at = t < 0.5 ? t * 2 : 2 - t * 2;
                    Theme.FillRoundGradient(g, new Rectangle(track.X + (int)((track.Width - w) * at), track.Y, w, track.Height), track.Height / 2, Theme.Accent, Theme.Sunset, 0f);
                }
                g.ResetClip();
            }

            if (progress != null)
            {
                const string dot = "   \u00b7   ";
                string counts = N(progress.Done) + " of " + N(progress.Total) + " " + progress.What;
                if (progress.Rate > 0 && progress.Done < progress.Total)
                    counts += dot + N(progress.Rate) + " a second" + dot + PrecompileProgress.LeftText(progress.Left);
                TextRenderer.DrawText(g, counts, Theme.Body, new Rectangle(x, track.Bottom + Theme.S(10), right - x, Theme.S(22)), Theme.Text, Line);
                if (progress.Compiled >= 0)
                    TextRenderer.DrawText(g, "compiled " + N(progress.Compiled) + dot + "already cached " + N(progress.Cached), Theme.Small,
                        new Rectangle(x, track.Bottom + Theme.S(32), right - x, Theme.S(20)), Theme.Dim, Line);
            }

            // A tip beside the button (or across the card without one), another every 8 seconds.
            string text = Tips[(tip + (int)((DateTime.Now - began).TotalSeconds / 8)) % Tips.Length];
            int tipX = x + Theme.S(36), tipRight = skip.Visible ? skip.Left - Theme.S(18) : right;
            TextRenderer.DrawText(g, "TIP", Theme.Caption, new Point(x, skip.Top + Theme.S(2)), Theme.Accent2, TextFormatFlags.NoPrefix | TextFormatFlags.NoPadding);
            TextRenderer.DrawText(g, text, Theme.Small, new Rectangle(tipX, skip.Top, tipRight - tipX, skip.Height + Theme.S(6)), Theme.Dim,
                TextFormatFlags.WordBreak | TextFormatFlags.NoPrefix | TextFormatFlags.NoPadding | TextFormatFlags.EndEllipsis);
        }
    }
}
