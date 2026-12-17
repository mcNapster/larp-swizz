using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace LarpSwizz;

internal class Toggle : CheckBox
{
	private bool hover;

	public Toggle()
	{
		SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer, value: true);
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

	protected override void OnCheckedChanged(EventArgs e)
	{
		Invalidate();
		base.OnCheckedChanged(e);
	}

	protected override void OnEnabledChanged(EventArgs e)
	{
		Invalidate();
		base.OnEnabledChanged(e);
	}

	// A row: the text on the left, a switch on the right, a line under it.
	protected override void OnPaint(PaintEventArgs e)
	{
		Graphics graphics = e.Graphics;
		graphics.Clear((base.Parent != null) ? base.Parent.BackColor : Look.Back);
		graphics.SmoothingMode = SmoothingMode.AntiAlias;
		Rectangle pill = new Rectangle(base.Width - 52, (base.Height - 26) / 2, 50, 26);
		Color track = (!base.Enabled) ? Look.Field : (base.Checked ? (hover ? Look.PinkHover : Look.Pink) : Look.Field);
		using (GraphicsPath p = Look.Round(pill, 13))
		{
			using (SolidBrush brush = new SolidBrush(track))
			{
				graphics.FillPath(brush, p);
			}
			using Pen pen = new Pen(base.Checked ? track : (hover || Focused ? Look.Cyan : Look.Line), 1.5f);
			graphics.DrawPath(pen, p);
		}
		int knob = 20;
		int kx = base.Checked ? (pill.Right - knob - 3) : (pill.X + 3);
		using (SolidBrush k = new SolidBrush(base.Enabled ? (base.Checked ? Color.White : Color.FromArgb(200, 212, 196)) : Look.Dim))
		{
			graphics.FillEllipse(k, kx, pill.Y + 3, knob, knob);
		}
		TextRenderer.DrawText(graphics, Text.ToUpperInvariant(), Look.RowFont, new Rectangle(0, 0, base.Width - 64, base.Height), base.Enabled ? Look.Text : Look.Dim, TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis);
		using Pen line = new Pen(Look.Rule, 1f);
		graphics.DrawLine(line, 0, base.Height - 1, base.Width, base.Height - 1);
	}
}
