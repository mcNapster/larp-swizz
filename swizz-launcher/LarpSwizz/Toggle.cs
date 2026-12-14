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

	protected override void OnPaint(PaintEventArgs e)
	{
		Graphics graphics = e.Graphics;
		graphics.Clear((base.Parent != null) ? base.Parent.BackColor : Look.Back);
		graphics.SmoothingMode = SmoothingMode.AntiAlias;
		Rectangle rect = new Rectangle(1, (base.Height - 20) / 2, 20, 20);
		Color color = ((!base.Enabled) ? Look.Field : ((!base.Checked) ? Look.Field : (hover ? Look.PinkHover : Look.Pink)));
		using (SolidBrush brush = new SolidBrush(color))
		{
			graphics.FillRectangle(brush, rect);
		}
		using (Pen pen = new Pen(base.Checked ? Look.Cyan : (hover ? Look.Cyan : Look.Line), 1.5f))
		{
			graphics.DrawRectangle(pen, rect);
		}
		if (base.Checked)
		{
			using Pen pen2 = new Pen(Color.White, 2.6f);
			pen2.StartCap = LineCap.Round;
			pen2.EndCap = LineCap.Round;
			pen2.LineJoin = LineJoin.Round;
			graphics.DrawLines(pen2, new Point[3]
			{
				new Point(rect.X + 5, rect.Y + 10),
				new Point(rect.X + 9, rect.Y + 14),
				new Point(rect.X + 15, rect.Y + 6)
			});
		}
		TextRenderer.DrawText(graphics, Text, Font, new Rectangle(30, 0, base.Width - 30, base.Height), base.Enabled ? Look.Text : Look.Dim, TextFormatFlags.VerticalCenter);
	}
}
