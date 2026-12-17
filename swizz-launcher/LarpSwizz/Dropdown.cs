using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace LarpSwizz;

// A drop-down list drawn as a rounded field with its value and a chevron; its list is dark, the
// item under the mouse lit green.
internal class Dropdown : ComboBox
{
	private bool hover;

	public Dropdown()
	{
		DropDownStyle = ComboBoxStyle.DropDownList;
		FlatStyle = FlatStyle.Flat;
		DrawMode = DrawMode.OwnerDrawFixed;
		ItemHeight = 26;
		MaxDropDownItems = 14;
		BackColor = Look.Field;
		ForeColor = Look.Text;
		Font = Look.Body;
		Cursor = Cursors.Hand;
		SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, value: true);
	}

	protected override void OnMouseEnter(EventArgs e) { hover = true; Invalidate(); base.OnMouseEnter(e); }

	protected override void OnMouseLeave(EventArgs e) { hover = false; Invalidate(); base.OnMouseLeave(e); }

	protected override void OnSelectedIndexChanged(EventArgs e) { Invalidate(); base.OnSelectedIndexChanged(e); }

	protected override void OnDrawItem(DrawItemEventArgs e)
	{
		if (e.Index < 0)
		{
			return;
		}
		bool lit = (e.State & DrawItemState.Selected) != 0;
		using (SolidBrush b = new SolidBrush(lit ? Look.Pink : Look.Panel))
		{
			e.Graphics.FillRectangle(b, e.Bounds);
		}
		Rectangle r = new Rectangle(e.Bounds.X + 10, e.Bounds.Y, e.Bounds.Width - 12, e.Bounds.Height);
		TextRenderer.DrawText(e.Graphics, Items[e.Index].ToString(), Look.Body, r, lit ? Color.White : Look.Text, TextFormatFlags.EndEllipsis | TextFormatFlags.VerticalCenter);
	}

	protected override void OnPaint(PaintEventArgs e)
	{
		Graphics g = e.Graphics;
		g.Clear(Parent != null ? Parent.BackColor : Look.Back);
		g.SmoothingMode = SmoothingMode.AntiAlias;
		Rectangle r = new Rectangle(0, 0, Width - 1, Height - 1);
		using (GraphicsPath p = Look.Round(r, 8))
		{
			using (SolidBrush b = new SolidBrush(Look.Field))
			{
				g.FillPath(b, p);
			}
			using Pen pen = new Pen(hover || Focused || DroppedDown ? Look.Cyan : Look.Line, 1.2f);
			g.DrawPath(pen, p);
		}
		string value = SelectedItem == null ? "" : SelectedItem.ToString();
		TextRenderer.DrawText(g, value, Look.Head, new Rectangle(12, 0, Width - 40, Height), Enabled ? Look.Text : Look.Dim, TextFormatFlags.VerticalCenter | TextFormatFlags.EndEllipsis);
		int cx = Width - 18;
		int cy = Height / 2;
		using Pen chev = new Pen(hover ? Look.Cyan : Look.Dim, 2f);
		chev.StartCap = LineCap.Round;
		chev.EndCap = LineCap.Round;
		g.DrawLines(chev, new Point[3] { new Point(cx - 5, cy - 2), new Point(cx, cy + 3), new Point(cx + 5, cy - 2) });
	}
}
