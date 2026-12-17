using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace LarpSwizz;

// A button drawn as a rounded box: filled with the accent when strong, outlined when not.
internal class RoundButton : Button
{
	public bool Strong;

	private bool hover;

	private bool down;

	public RoundButton()
	{
		SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, value: true);
	}

	protected override void OnMouseEnter(EventArgs e) { hover = true; Invalidate(); base.OnMouseEnter(e); }

	protected override void OnMouseLeave(EventArgs e) { hover = false; down = false; Invalidate(); base.OnMouseLeave(e); }

	protected override void OnMouseDown(MouseEventArgs e) { down = true; Invalidate(); base.OnMouseDown(e); }

	protected override void OnMouseUp(MouseEventArgs e) { down = false; Invalidate(); base.OnMouseUp(e); }

	protected override void OnPaint(PaintEventArgs e)
	{
		Graphics g = e.Graphics;
		g.Clear(Parent != null ? Parent.BackColor : Look.Back);
		g.SmoothingMode = SmoothingMode.AntiAlias;
		Rectangle r = new Rectangle(0, 0, Width - 1, Height - 1);
		Color fill = Strong ? (hover ? Look.PinkHover : Look.Pink) : (hover ? Look.Line : Look.Field);
		if (down)
		{
			fill = ControlPaint.Dark(fill, 0.1f);
		}
		if (!Enabled)
		{
			fill = Look.Panel;
		}
		using (GraphicsPath p = Look.Round(r, Math.Min(Height / 2, 12)))
		{
			using (SolidBrush b = new SolidBrush(fill))
			{
				g.FillPath(b, p);
			}
			using Pen pen = new Pen(Strong ? fill : (Focused || hover ? Look.Cyan : Look.Line), 1.2f);
			g.DrawPath(pen, p);
		}
		TextRenderer.DrawText(g, Text, Font, r, Enabled ? ForeColor : Look.Dim, TextAlign == ContentAlignment.MiddleLeft ? (TextFormatFlags.VerticalCenter | TextFormatFlags.Left) : (TextFormatFlags.VerticalCenter | TextFormatFlags.HorizontalCenter));
	}
}
