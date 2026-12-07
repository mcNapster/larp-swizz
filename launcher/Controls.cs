// The Controls tab: bindings.ini's keys and mouse settings as rows of key boxes and lists, written to the
// file at each change (larp reads it once, at the start). Also the window's sidebar menu.
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Globalization;
using System.Windows.Forms;

namespace Larp
{
    // The sidebar's pages, one pill a row: the chosen one filled hot pink into purple, with a teal dot.
    class SideNav : Control
    {
        public const int ItemHeight = 46;
        readonly string[] items;
        int selected, hover = -1;
        public event Action<int> Picked;

        public SideNav(string[] items)
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, true);
            this.items = items;
            Font = Theme.Title;
            TabStop = false;
            Cursor = Cursors.Hand;
        }

        public int Selected
        {
            get { return selected; }
            set { selected = value; Invalidate(); if (Picked != null) Picked(value); }
        }

        int Pitch { get { return Height / Math.Max(1, items.Length); } }

        int At(Point p)
        {
            int i = p.Y / Pitch;
            return i >= 0 && i < items.Length ? i : -1;
        }

        protected override void OnMouseMove(MouseEventArgs e) { int h = At(e.Location); if (h != hover) { hover = h; Invalidate(); } base.OnMouseMove(e); }
        protected override void OnMouseLeave(EventArgs e) { hover = -1; Invalidate(); base.OnMouseLeave(e); }
        protected override void OnMouseDown(MouseEventArgs e) { int i = At(e.Location); if (i >= 0 && e.Button == MouseButtons.Left) Selected = i; base.OnMouseDown(e); }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            Color behind = Theme.Behind(Parent);
            g.Clear(behind);
            int pitch = Pitch, inset = Theme.S(4);
            for (int i = 0; i < items.Length; i++)
            {
                Rectangle row = new Rectangle(0, i * pitch + inset, Width - 1, pitch - 2 * inset);
                if (i == selected) Theme.FillRoundGradient(g, row, row.Height / 2, Theme.Accent, Theme.Mix(Theme.Accent, Theme.Raised, 0.75), 0f);
                else if (i == hover) Theme.FillRound(g, row, row.Height / 2, Theme.Raised, Color.Empty);
                int dot = Theme.S(8);
                Rectangle d = new Rectangle(row.X + Theme.S(16), row.Y + (row.Height - dot) / 2, dot, dot);
                Theme.FillRound(g, d, dot / 2, i == selected ? Theme.Accent2 : Theme.Faint, Color.Empty);
                TextRenderer.DrawText(g, items[i], Font, new Rectangle(d.Right + Theme.S(12), row.Y, row.Width - d.Right - Theme.S(12), row.Height),
                    i == selected || i == hover ? Theme.Text : Theme.Dim, TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine | TextFormatFlags.NoPrefix);
            }
        }
    }

    // One key of a binding: click it, then press a key, or click it with the mouse button to bind (the wheel too);
    // a click elsewhere cancels; right-click (or Delete) empties it.
    class KeySlot : Control, IMessageFilter
    {
        static KeySlot waiting;
        string key = "";
        bool hover;
        public event Action Changed;
        public string Empty = "";

        public KeySlot()
        {
            SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw | ControlStyles.Selectable, true);
            Font = Theme.Body;
            TabStop = true;
            Cursor = Cursors.Hand;
        }

        public string Key
        {
            get { return key; }
            set { key = value ?? ""; Invalidate(); }
        }

        bool Waiting { get { return waiting == this; } }

        void Start()
        {
            if (waiting != null) waiting.Stop();
            waiting = this;
            Focus();
            Application.AddMessageFilter(this);
            Invalidate();
        }

        void Stop()
        {
            if (waiting != this) return;
            waiting = null;
            Application.RemoveMessageFilter(this);
            Invalidate();
        }

        void Bind(string name)
        {
            Stop();
            if (name == null) return;
            key = name;
            Invalidate();
            if (Changed != null) Changed();
        }

        public void Clear()
        {
            Stop();
            if (key.Length == 0) return;
            key = "";
            Invalidate();
            if (Changed != null) Changed();
        }

        // While waiting: a mouse button anywhere in the program, bound when it is pressed on this box.
        public bool PreFilterMessage(ref Message m)
        {
            MouseButtons b;
            switch (m.Msg)
            {
                case 0x201: case 0x203: b = MouseButtons.Left; break;
                case 0x204: case 0x206: b = MouseButtons.Right; break;
                case 0x207: case 0x209: b = MouseButtons.Middle; break;
                case 0x20B: case 0x20D: b = ((m.WParam.ToInt64() >> 16) & 0xFFFF) == 1 ? MouseButtons.XButton1 : MouseButtons.XButton2; break;
                case 0xA1: case 0xA4: case 0xA7: case 0xAB: Stop(); return false;   // the window's frame
                default: return false;
            }
            if (!IsHandleCreated || !RectangleToScreen(ClientRectangle).Contains(Cursor.Position)) { Stop(); return true; }
            Bind(KeyNames.FromMouse(b));
            return true;
        }

        protected override void OnMouseDown(MouseEventArgs e)
        {
            base.OnMouseDown(e);
            if (Waiting) return;
            if (e.Button == MouseButtons.Left) Start();
            else if (e.Button == MouseButtons.Right) Clear();
        }

        protected override void OnMouseWheel(MouseEventArgs e)
        {
            if (Waiting) { Bind(e.Delta > 0 ? "WheelUp" : "WheelDown"); return; }
            base.OnMouseWheel(e);
        }

        protected override bool IsInputKey(Keys keyData) { return Waiting || base.IsInputKey(keyData); }

        protected override bool ProcessCmdKey(ref Message msg, Keys keyData)
        {
            Keys code = keyData & Keys.KeyCode;
            if (Waiting)
            {
                if (code != Keys.None) Bind(KeyNames.FromVk((int)code));
                return true;
            }
            if (code == Keys.Enter || code == Keys.Space) { Start(); return true; }
            if (code == Keys.Delete || code == Keys.Back) { Clear(); return true; }
            return base.ProcessCmdKey(ref msg, keyData);
        }

        protected override void OnLostFocus(EventArgs e) { Stop(); Invalidate(); base.OnLostFocus(e); }
        protected override void OnGotFocus(EventArgs e) { Invalidate(); base.OnGotFocus(e); }
        protected override void OnMouseEnter(EventArgs e) { hover = true; Invalidate(); base.OnMouseEnter(e); }
        protected override void OnMouseLeave(EventArgs e) { hover = false; Invalidate(); base.OnMouseLeave(e); }
        protected override void Dispose(bool disposing) { Stop(); base.Dispose(disposing); }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            Color behind = Theme.Behind(Parent);
            g.Clear(behind);
            Color fill = Waiting ? Theme.Mix(Theme.Panel, Theme.Accent, 0.18) : Theme.Panel;
            Color edge = Waiting || Focused ? Theme.Accent : hover ? Theme.BorderHot : Theme.Border;
            Theme.FillRound(g, new Rectangle(0, 0, Width - 1, Height - 1), Height / 2, fill, edge);
            string text = Waiting ? "Press a key..." : key.Length > 0 ? key : Empty;
            Color ink = Waiting ? Theme.Accent : key.Length > 0 ? Theme.Text : Theme.Faint;
            TextRenderer.DrawText(g, text, Font, new Rectangle(Theme.S(6), 0, Width - Theme.S(12), Height), ink,
                TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine | TextFormatFlags.NoPrefix | TextFormatFlags.EndEllipsis);
        }
    }

    // The rows of the Controls tab, from and into one bindings.ini.
    class ControlsPage : Panel
    {
        const int Slots = 3;
        readonly HelpPane help;
        readonly int width;
        BindingsFile file;
        bool filling;
        readonly Dictionary<string, KeySlot[]> keys = new Dictionary<string, KeySlot[]>(StringComparer.OrdinalIgnoreCase);
        readonly Dictionary<string, ComboBox> lists = new Dictionary<string, ComboBox>(StringComparer.OrdinalIgnoreCase);
        readonly Dictionary<string, TextBox> numbers = new Dictionary<string, TextBox>(StringComparer.OrdinalIgnoreCase);
        readonly Dictionary<string, string[]> listValues = new Dictionary<string, string[]>(StringComparer.OrdinalIgnoreCase);
        readonly Dictionary<string, string[]> listNames = new Dictionary<string, string[]>(StringComparer.OrdinalIgnoreCase);
        // Placed by the window, above the rows: shown when the file has a line larp would refuse.
        public readonly Label ProblemLabel;
        int y;
        public event Action<string> Said;

        const string SlotHelp = " Click a box, then press a key or click the box with a mouse button (the wheel works too); a click elsewhere cancels. Right-click a box (or Delete) to empty it.";

        public ControlsPage(HelpPane help, int width)
        {
            this.help = help;
            this.width = width;
            BackColor = Theme.Surface;
            AutoScroll = true;
            HandleCreated += delegate { Theme.DarkScroll(this); };
            ProblemLabel = Theme.Label("", Theme.Small, Theme.Accent);
            ProblemLabel.AutoSize = false;
            ProblemLabel.Visible = false;
            y = 0;

            Group("Mouse");
            Number("Sensitivity", "Stick sensitivity", "How far the right stick is pushed for each pixel the mouse moves (over 8 ms), when the 1:1 aim is off. Larger: faster.", 0.0001, 100, false);
            List("NativeAim", "Aim", new string[] { "1", "0" }, new string[] { "1:1 through the game's camera (default)", "As the right stick" },
                "1:1: the mouse turns the game's own camera directly (raw mouse, no stick acceleration). As the right stick: the mouse pushes the stick (Stick sensitivity).");
            Number("AimSensitivity", "Aim sensitivity", "Radians the 1:1 aim turns per mouse count (0.00005 to 0.05). The package's: 0.0015.", 0.00005, 0.05, true);
            List("InvertY", "Invert Y", new string[] { "0", "1" }, new string[] { "Off", "On" }, "Swaps up and down for the 1:1 aim.");
            List("MenuMouse", "Menu cursor", new string[] { "1", "0" }, new string[] { "On (default)", "Off" },
                "The cursor on the game's menus and map: hover selects, left click = A, right click = B, wheel = up/down; on the map drag to pan, wheel zooms, click sets a waypoint.");
            List("Prompts", "Button prompts", new string[] { "keys", "pad", "auto", "both" }, new string[] { "Your keys (default)", "Xbox buttons", "Automatic", "Xbox buttons and your keys" },
                "What the game's button prompts show while THE GAME tab's Controller button prompts is Automatic (there Xbox, PlayStation or Keyboard keys wins over this): your keys from here as key caps, the Xbox buttons (for a controller), or keys unless a controller button was pressed last when the game first loads its icons (about 8 s after start).");
            string[] locks = new string[13];
            locks[0] = "none";
            for (int f = 1; f <= 12; f++) locks[f] = "F" + f;
            string[] lockNames = (string[])locks.Clone();
            lockNames[0] = "None";
            List("MouseLock", "Mouse lock key", locks, lockNames,
                "This key locks the mouse out of the game and back: while locked the game ignores the mouse and the cursor can leave the window; the keyboard still plays.");

            Group("On foot");
            Keys_("MoveUp", "Move forward", "The left stick up.");
            Keys_("MoveDown", "Move back", "The left stick down.");
            Keys_("MoveLeft", "Move left", "The left stick left (steering left while driving).");
            Keys_("MoveRight", "Move right", "The left stick right (steering right while driving).");
            Keys_("Sprint", "Sprint", "Held while moving, sprints as Sprint style says.");
            List("SprintMode", "Sprint style", new string[] { "click", "hold", "tap", "holda" },
                new string[] { "Click LS once (default)", "Hold LS", "Tap A (GTA V style)", "Hold A" },
                "How the Sprint key sprints: LS clicked once as you start moving, LS held in, A tapped over and over (GTA V style), or A held.");
            Keys_("Walk", "Walk", "Held: the movement keys push the stick only Walk speed of the way.");
            Number("WalkScale", "Walk speed", "How far the movement keys push the stick while Walk is held, from 0.05 to 1. The package's: 0.5.", 0.05, 1, true);
            Keys_("LookUp", "Look up", "The right stick up from keys (the mouse still looks). Bound to nothing by default.");
            Keys_("LookDown", "Look down", "The right stick down from keys. Bound to nothing by default.");
            Keys_("LookLeft", "Look left", "The right stick left from keys. Bound to nothing by default.");
            Keys_("LookRight", "Look right", "The right stick right from keys. Bound to nothing by default.");

            Group("Controller buttons");
            Keys_("RT", "RT (right trigger)", "The right trigger: in the package, the left mouse button.");
            Keys_("LT", "LT (left trigger)", "The left trigger: in the package, the right mouse button.");
            Keys_("A", "A", "The A button.");
            Keys_("B", "B", "The B button.");
            Keys_("X", "X", "The X button.");
            Keys_("Y", "Y", "The Y button.");
            Keys_("LB", "LB (left bumper)", "The left bumper.");
            Keys_("RB", "RB (right bumper)", "The right bumper.");
            Keys_("LS", "LS (left stick click)", "The left stick pressed in.");
            Keys_("RS", "RS (right stick click)", "The right stick pressed in.");
            Keys_("Focus", "Focus (LS + RS)", "Presses both sticks in at once, the game's Focus, from one key. The package's: Z.");
            Keys_("Menu", "Menu (Start)", "The Menu button: the pause menu.");
            Keys_("View", "View (Back)", "The View button.");
            Keys_("DpadUp", "D-pad up", "The d-pad up.");
            Keys_("DpadDown", "D-pad down", "The d-pad down.");
            Keys_("DpadLeft", "D-pad left", "The d-pad left.");
            Keys_("DpadRight", "D-pad right", "The d-pad right.");

            Group("Driving");
            List("DriveAuto", "Automatic driving keys", new string[] { "1", "0" }, new string[] { "On (default)", "Off" },
                "On: the driving keys below switch on by themselves while you sit in the driver's seat of a car, bike or boat, and off when you get out (not in aircraft). The toggle key still turns them on by hand. Game version 1.0.2.1.");
            Keys_("DriveToggle", "Driving keys toggle", "The driving keys below are also on while this key's toggle is on (Caps Lock: its light shows it). With automatic driving keys on, leave it off. Empty: no toggle key.", 1, "none");
            Keys_("Drive.RT", "Throttle", "While the driving keys are on: RT, the throttle. A key bound here does only this (W the throttle, not forward). Steering stays on Move left and Move right.");
            Keys_("Drive.LT", "Brake / reverse", "While the driving keys are on: LT, brake and reverse.");
            Keys_("Drive.RB", "Handbrake", "While the driving keys are on: RB, the handbrake.");
            Keys_("Drive.LS", "Horn", "While the driving keys are on: LS, the horn.");

            Group("Flying");
            List("FlyAuto", "Automatic flying keys", new string[] { "1", "0" }, new string[] { "On (default)", "Off" },
                "On: the flying keys below switch on by themselves in an aircraft's pilot's seat (planes and helicopters), and win over the driving keys. Move forward / back pitch (forward = nose down), Move left / right roll. Game version 1.0.2.1.");
            List("FlyMouse", "Mouse flying", new string[] { "0", "1" }, new string[] { "Off (default)", "On" },
                "On: while flying, the mouse pitches and rolls the aircraft (the left stick) instead of turning the camera; the stronger of mouse and keys wins.");
            Keys_("Fly.RT", "Throttle / climb", "While flying: RT, the throttle (planes) or climb (helicopters). A key bound here does only this while flying.");
            Keys_("Fly.LT", "Slow / descend", "While flying: LT, slow down or descend.");
            Keys_("Fly.X", "Yaw left", "While flying: X, yaw (rudder) left.");
            Keys_("Fly.B", "Yaw right", "While flying: B, yaw (rudder) right.");
            Keys_("Fly.RB", "Fire", "While flying: RB, the aircraft's weapon.");
            Keys_("Fly.LS", "Landing gear", "While flying: LS, the landing gear.");

            Group("Puzzles and weapons");
            Keys_("LeftStickDrag", "Puzzle drag: left stick", "Held: the mouse places the left stick, and it stays where you leave it (slide, drag and turn puzzles); let go, it recentres. The camera holds still meanwhile. The key does nothing else. Empty: none.");
            Keys_("RightStickDrag", "Puzzle drag: right stick", "Held: the mouse places the right stick, as above.");
            Number("DragRange", "Drag range", "Mouse counts from the centre to a full stick while dragging, 20 to 5000. The package's: 400 (about half an inch at 800 DPI).", 20, 5000, true);
            List("LmbMelee", "Left click punches", new string[] { "0", "1" }, new string[] { "Off (default)", "On" },
                "On: on foot and unarmed, the left mouse button also punches (X). Never with a weapon in hand, or while the game's weapon is unknown. Game version 1.0.2.1.");
            Number("AdsSensitivity", "Aiming sensitivity", "The 1:1 aim is this many times as fast while aiming a weapon on foot (right mouse held), 0.1 to 2. The package's: 1 (no change). Game version 1.0.2.1.", 0.1, 2, true);
        }

        public string Path_ { get { return file == null ? "" : file.Path_; } }

        void Say(string text) { if (Said != null) Said(text); }

        void Group(string title)
        {
            if (y > 0) y += 8;
            Label l = Theme.Label(title.ToUpperInvariant(), Theme.Caption, Theme.Dim);
            l.Location = new Point(0, y + 4);
            Controls.Add(l);
            y += 24;
        }

        Label RowLabel(string text, string hint)
        {
            Label l = Theme.Label(text, Theme.Body, Theme.Text);
            l.Location = new Point(0, y + 5);
            Controls.Add(l);
            return l;
        }

        int FieldWidth { get { return width - OptionsPanel.LabelWidth - 28; } }

        void Keys_(string key, string label, string hint) { Keys_(key, label, hint, Slots, ""); }

        void Keys_(string key, string label, string hint, int count, string empty)
        {
            RowLabel(label, hint);
            KeySlot[] row = new KeySlot[count];
            int gap = 6, w = (FieldWidth - gap * (Slots - 1)) / Slots;
            for (int i = 0; i < count; i++)
            {
                KeySlot s = new KeySlot();
                s.Empty = empty;
                s.SetBounds(OptionsPanel.LabelWidth + i * (w + gap), y, w, 28);
                s.Enter += delegate { help.Set(label, hint + SlotHelp + " (bindings.ini: " + key + ")"); };
                s.Changed += delegate { KeysChanged(key); };
                Controls.Add(s);
                row[i] = s;
            }
            keys[key] = row;
            y += OptionsPanel.RowPitch;
        }

        void List(string key, string label, string[] values, string[] names, string hint)
        {
            RowLabel(label, hint);
            ThemedCombo c = new ThemedCombo();
            c.SetBounds(OptionsPanel.LabelWidth, y, FieldWidth, 28);
            c.Enter += delegate { help.Set(label, hint + " (bindings.ini: " + key + ")"); };
            c.SelectedIndexChanged += delegate
            {
                if (filling || c.SelectedIndex < 0) return;
                Write(key, listValues[key][c.SelectedIndex]);
            };
            Controls.Add(c);
            lists[key] = c;
            listValues[key] = values;
            listNames[key] = names;
            y += OptionsPanel.RowPitch;
        }

        void Number(string key, string label, string hint, double low, double high, bool lowClosed)
        {
            RowLabel(label, hint);
            FieldBox f = new FieldBox(false);
            f.SetBounds(OptionsPanel.LabelWidth, y, 120, 28);
            TextBox box = f.Box;
            box.Enter += delegate { help.Set(label, hint + " Type a number, then Tab or Enter. (bindings.ini: " + key + ")"); };
            EventHandler commit = delegate
            {
                if (filling) return;
                double d;
                string t = box.Text.Trim().Replace(',', '.');
                bool ok = double.TryParse(t, NumberStyles.Float, CultureInfo.InvariantCulture, out d) && (lowClosed ? d >= low : d > low) && d <= high;
                if (!ok)
                {
                    Say(label + ": " + box.Text.Trim() + " is not a number from " + low.ToString(CultureInfo.InvariantCulture) + " to " + high.ToString(CultureInfo.InvariantCulture) + "; kept " + (file.Get(key) ?? "the default") + ".");
                    filling = true; box.Text = file.Get(key) ?? ""; filling = false;
                    return;
                }
                if (t != (file.Get(key) ?? "")) Write(key, t);
            };
            box.Leave += commit;
            // Enter commits the number here, not the window's Play button.
            IButtonControl accept = null;
            box.Enter += delegate { Form form = FindForm(); if (form != null) { accept = form.AcceptButton; form.AcceptButton = null; } };
            box.Leave += delegate { Form form = FindForm(); if (form != null && accept != null) form.AcceptButton = accept; };
            box.KeyDown += delegate(object sender, KeyEventArgs e) { if (e.KeyCode == Keys.Enter) { e.SuppressKeyPress = true; commit(sender, e); } };
            Controls.Add(f);
            numbers[key] = box;
            y += OptionsPanel.RowPitch;
        }

        // The file's values into the rows (a value not in a list is added to it).
        public void Load(string path)
        {
            file = BindingsFile.Open(path);
            filling = true;
            foreach (KeyValuePair<string, KeySlot[]> p in keys)
            {
                List<string> k = KeyNames.Split(file.Get(p.Key));
                // Keys beyond the boxes stay in the last one, joined.
                for (int i = 0; i < p.Value.Length; i++)
                    p.Value[i].Key = i < k.Count ? (i == p.Value.Length - 1 ? string.Join(", ", k.GetRange(i, k.Count - i).ToArray()) : k[i]) : "";
                if (p.Key.Equals("DriveToggle", StringComparison.OrdinalIgnoreCase) && k.Count == 1 && k[0].Equals("none", StringComparison.OrdinalIgnoreCase)) p.Value[0].Key = "";
            }
            foreach (KeyValuePair<string, ComboBox> p in lists)
            {
                string v = (file.Get(p.Key) ?? "").Trim();
                string[] values = listValues[p.Key];
                int at = -1;
                for (int i = 0; i < values.Length; i++) if (values[i].Equals(v, StringComparison.OrdinalIgnoreCase)) at = i;
                if (at < 0 && v.Length > 0)
                {
                    List<string> vs = new List<string>(values), ns = new List<string>(listNames[p.Key]);
                    vs.Add(v); ns.Add(v + " (from the file)");
                    listValues[p.Key] = values = vs.ToArray();
                    listNames[p.Key] = ns.ToArray();
                    at = values.Length - 1;
                }
                p.Value.Items.Clear();
                p.Value.Items.AddRange(listNames[p.Key]);
                p.Value.SelectedIndex = at < 0 ? 0 : at;
            }
            foreach (KeyValuePair<string, TextBox> p in numbers) p.Value.Text = file.Get(p.Key) ?? "";
            filling = false;
            ShowProblem();
        }

        public void Reset()
        {
            string path = file.Path_;
            BindingsFile.Defaults(path).Save();
            Load(path);
        }

        void KeysChanged(string key)
        {
            if (filling) return;
            List<string> all = new List<string>();
            foreach (KeySlot s in keys[key])
                foreach (string k in KeyNames.Split(s.Key))
                    if (!all.Exists(a => a.Equals(k, StringComparison.OrdinalIgnoreCase))) all.Add(k);
            string value = string.Join(", ", all.ToArray());
            if (key.Equals("DriveToggle", StringComparison.OrdinalIgnoreCase) && value.Length == 0) value = "none";
            Write(key, value);
            Say(Shared(key, all));
        }

        // The other rows a key is bound in too (both act on it), as a line for the status; "" if none.
        string Shared(string key, List<string> bound)
        {
            string layer = LayerOf(key);
            List<string> notes = new List<string>();
            foreach (string k in bound)
                foreach (KeyValuePair<string, KeySlot[]> p in keys)
                {
                    if (p.Key.Equals(key, StringComparison.OrdinalIgnoreCase) || p.Key.Equals("DriveToggle", StringComparison.OrdinalIgnoreCase)) continue;
                    // The driving and flying layers have their own keys while on.
                    if (LayerOf(p.Key) != layer) continue;
                    foreach (KeySlot s in p.Value)
                        foreach (string other in KeyNames.Split(s.Key))
                            if (other.Equals(k, StringComparison.OrdinalIgnoreCase)) notes.Add(k + " is also " + p.Key);
                }
            return notes.Count == 0 ? "Saved to " + file.Path_ + "." : "Saved; " + string.Join(", ", notes.ToArray()) + " (both act on it).";
        }

        static string LayerOf(string key)
        {
            if (key.StartsWith("Drive.", StringComparison.OrdinalIgnoreCase)) return "drive";
            if (key.StartsWith("Fly.", StringComparison.OrdinalIgnoreCase)) return "fly";
            return "";
        }

        void Write(string key, string value)
        {
            file.Set(key, value);
            try { file.Save(); }
            catch (Exception e) { Say("bindings.ini could not be written: " + e.Message); return; }
            ShowProblem();
        }

        void ShowProblem()
        {
            string p = file.Problem();
            ProblemLabel.Text = p == null ? "" : "larp will not read this file (mouse and keys off) until this line is fixed: " + p;
            ProblemLabel.Visible = p != null;
        }

        // The first line larp would refuse (null: none), for Play.
        public string Problem() { return file == null ? null : file.Problem(); }
    }
}
