using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Globalization;
using System.Windows.Forms;

namespace LarpSwizz;

// A choice drawn as "◀ value ▶" (Stepper) or as a slider with its value (Slider). Both keep the
// ComboBox's own items, SelectedIndex and SelectedIndexChanged, so the pages use them as before;
// the drop-down list never opens: a click on the left half steps back, on the right half forward,
// the wheel and the arrow keys step too, and a slider follows the mouse while held.
internal class Picker : ComboBox
{
	private const int WM_LBUTTONDOWN = 0x201;
	private const int WM_LBUTTONDBLCLK = 0x203;
	private const int WM_MOUSEMOVE = 0x200;
	private const int WM_LBUTTONUP = 0x202;

	protected bool hover;
	protected bool dragging;

	public bool AsSlider;

	public Picker()
	{
		DropDownStyle = ComboBoxStyle.DropDownList;
		SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, value: true);
		Cursor = Cursors.Hand;
		Font = Look.Body;
		ForeColor = Look.Text;
		BackColor = Look.Back;
	}

	// Whether these items read as numbers (a "default" among them may stand first): a slider then.
	public static bool Numeric(System.Collections.IEnumerable items)
	{
		int n = 0;
		foreach (object o in items)
		{
			string s = o.ToString().Trim().TrimEnd('%', 'x');
			if (s == "default" || s == "off" || s == "auto")
			{
				continue;
			}
			if (!double.TryParse(s, NumberStyles.Float, CultureInfo.InvariantCulture, out _))
			{
				return false;
			}
			n++;
		}
		return n >= 5;
	}

	protected override void WndProc(ref Message m)
	{
		switch (m.Msg)
		{
		case WM_LBUTTONDOWN:
		case WM_LBUTTONDBLCLK:
		{
			Focus();
			Point p = new Point((short)(m.LParam.ToInt32() & 0xFFFF), (short)(m.LParam.ToInt32() >> 16));
			if (AsSlider)
			{
				dragging = true;
				Capture = true;
				SlideTo(p.X);
			}
			else
			{
				Step(p.X < Width / 2 ? -1 : 1);
			}
			return;
		}
		case WM_MOUSEMOVE:
			if (dragging)
			{
				SlideTo((short)(m.LParam.ToInt32() & 0xFFFF));
				return;
			}
			break;
		case WM_LBUTTONUP:
			if (dragging)
			{
				dragging = false;
				Capture = false;
				Invalidate();
				return;
			}
			break;
		}
		base.WndProc(ref m);
	}

	protected override void OnMouseWheel(MouseEventArgs e)
	{
		Step(e.Delta > 0 ? 1 : -1);
		if (e is HandledMouseEventArgs h)
		{
			h.Handled = true;
		}
	}

	protected override bool IsInputKey(Keys keyData)
	{
		Keys k = keyData & Keys.KeyCode;
		return k == Keys.Left || k == Keys.Right || base.IsInputKey(keyData);
	}

	protected override void OnKeyDown(KeyEventArgs e)
	{
		if (e.KeyCode == Keys.Left || e.KeyCode == Keys.Up)
		{
			Step(-1);
			e.Handled = true;
		}
		else if (e.KeyCode == Keys.Right || e.KeyCode == Keys.Down)
		{
			Step(1);
			e.Handled = true;
		}
		else
		{
			base.OnKeyDown(e);
		}
	}

	private void Step(int by)
	{
		if (Items.Count == 0)
		{
			return;
		}
		int i = Math.Max(0, Math.Min(Items.Count - 1, (SelectedIndex < 0 ? 0 : SelectedIndex) + by));
		if (i != SelectedIndex)
		{
			SelectedIndex = i;
		}
		Invalidate();
	}

	private Rectangle Track()
	{
		int valueW = 64;
		return new Rectangle(6, Height / 2 - 3, Math.Max(20, Width - valueW - 16), 6);
	}

	private void SlideTo(int x)
	{
		if (Items.Count < 2)
		{
			return;
		}
		Rectangle t = Track();
		double f = Math.Max(0.0, Math.Min(1.0, (x - t.X) / (double)Math.Max(1, t.Width)));
		int i = (int)Math.Round(f * (Items.Count - 1));
		if (i != SelectedIndex)
		{
			SelectedIndex = i;
		}
		Invalidate();
	}

	protected override void OnSelectedIndexChanged(EventArgs e)
	{
		Invalidate();
		base.OnSelectedIndexChanged(e);
	}

	protected override void OnMouseEnter(EventArgs e)
	{
		hover = true;
		Invalidate();
		base.OnMouseEnter(e);
	}

	protected override void OnMouseLeave(EventArgs e)
	{
		hover = false;
		Invalidate();
		base.OnMouseLeave(e);
	}

	protected override void OnGotFocus(EventArgs e)
	{
		Invalidate();
		base.OnGotFocus(e);
	}

	protected override void OnLostFocus(EventArgs e)
	{
		Invalidate();
		base.OnLostFocus(e);
	}

	protected override void OnPaint(PaintEventArgs e)
	{
		Graphics g = e.Graphics;
		g.Clear(Parent != null ? Parent.BackColor : Look.Back);
		g.SmoothingMode = SmoothingMode.AntiAlias;
		string value = SelectedItem == null ? "" : SelectedItem.ToString();
		Color text = Enabled ? Look.Text : Look.Dim;
		if (AsSlider)
		{
			Rectangle t = Track();
			using (GraphicsPath p = Look.Round(t, 3))
			using (SolidBrush b = new SolidBrush(Look.Field))
			{
				g.FillPath(b, p);
			}
			float f = Items.Count > 1 ? Math.Max(0, SelectedIndex) / (float)(Items.Count - 1) : 0f;
			int x = t.X + (int)(f * t.Width);
			if (x > t.X)
			{
				using GraphicsPath p2 = Look.Round(new Rectangle(t.X, t.Y, x - t.X, t.Height), 3);
				using SolidBrush b2 = new SolidBrush(hover || dragging || Focused ? Look.PinkHover : Look.Pink);
				g.FillPath(b2, p2);
			}
			int r = dragging ? 9 : 8;
			using (SolidBrush knob = new SolidBrush(Color.FromArgb(240, 246, 236)))
			{
				g.FillEllipse(knob, x - r, Height / 2 - r, 2 * r, 2 * r);
			}
			if (Focused || hover)
			{
				using Pen ring = new Pen(Look.Cyan, 1.5f);
				g.DrawEllipse(ring, x - r - 2, Height / 2 - r - 2, 2 * r + 4, 2 * r + 4);
			}
			TextRenderer.DrawText(g, value, Look.Head, new Rectangle(t.Right + 8, 0, Width - t.Right - 8, Height), text, TextFormatFlags.VerticalCenter | TextFormatFlags.Right | TextFormatFlags.EndEllipsis);
			return;
		}
		Color arrow = hover || Focused ? Look.Cyan : Look.Dim;
		int mid = Height / 2;
		using (SolidBrush a = new SolidBrush(arrow))
		{
			g.FillPolygon(a, new Point[3] { new Point(4, mid), new Point(11, mid - 6), new Point(11, mid + 6) });
			g.FillPolygon(a, new Point[3] { new Point(Width - 4, mid), new Point(Width - 11, mid - 6), new Point(Width - 11, mid + 6) });
		}
		TextRenderer.DrawText(g, value, Look.Head, new Rectangle(16, 0, Width - 32, Height), text, TextFormatFlags.VerticalCenter | TextFormatFlags.HorizontalCenter | TextFormatFlags.EndEllipsis);
	}
}
