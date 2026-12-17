using System;
using System.Collections.Generic;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace LarpSwizz;

// The pages as tabs in a rounded rail: the chosen one on a lit pill with a short accent line
// under its name.
internal class TabRail : Control
{
	public readonly List<string> Names = new List<string>();

	public string Selected = "";

	public event Action<string> Picked;

	private int hover = -1;

	public TabRail()
	{
		SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, value: true);
		Font = Look.Head;
		Cursor = Cursors.Hand;
	}

	private Rectangle[] Boxes(Graphics g)
	{
		Rectangle[] r = new Rectangle[Names.Count];
		int x = 6;
		for (int i = 0; i < Names.Count; i++)
		{
			int w = TextRenderer.MeasureText(g, Names[i], Font).Width + 32;
			r[i] = new Rectangle(x, 5, w, Height - 10);
			x += w + 4;
		}
		return r;
	}

	protected override void OnMouseMove(MouseEventArgs e)
	{
		using Graphics g = CreateGraphics();
		Rectangle[] r = Boxes(g);
		int h = Array.FindIndex(r, b => b.Contains(e.Location));
		if (h != hover)
		{
			hover = h;
			Invalidate();
		}
	}

	protected override void OnMouseLeave(EventArgs e)
	{
		hover = -1;
		Invalidate();
	}

	protected override void OnMouseDown(MouseEventArgs e)
	{
		using Graphics g = CreateGraphics();
		Rectangle[] r = Boxes(g);
		int i = Array.FindIndex(r, b => b.Contains(e.Location));
		if (i >= 0)
		{
			Picked?.Invoke(Names[i]);
		}
	}

	protected override void OnPaint(PaintEventArgs e)
	{
		Graphics g = e.Graphics;
		g.Clear(Parent != null ? Parent.BackColor : Look.Back);
		g.SmoothingMode = SmoothingMode.AntiAlias;
		Rectangle[] r = Boxes(g);
		int right = r.Length > 0 ? r[r.Length - 1].Right + 6 : 12;
		using (GraphicsPath rail = Look.Round(new Rectangle(0, 0, right, Height - 1), (Height - 1) / 2))
		using (SolidBrush b = new SolidBrush(Look.Panel))
		{
			g.FillPath(b, rail);
		}
		for (int i = 0; i < r.Length; i++)
		{
			bool on = Names[i] == Selected;
			if (on || i == hover)
			{
				using GraphicsPath p = Look.Round(r[i], r[i].Height / 2);
				using SolidBrush b2 = new SolidBrush(on ? Look.Field : Color.FromArgb(18, 24, 18));
				g.FillPath(b2, p);
			}
			TextRenderer.DrawText(g, Names[i], Font, r[i], on ? Color.White : Look.Dim, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter);
			if (on)
			{
				int w = 28;
				using SolidBrush a = new SolidBrush(Look.Cyan);
				g.FillRectangle(a, r[i].X + (r[i].Width - w) / 2, r[i].Bottom - 7, w, 3);
			}
		}
	}
}
