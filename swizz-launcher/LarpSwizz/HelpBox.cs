using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace LarpSwizz;

// What the control under the mouse does: its name in bold over its description, in a rounded box.
internal class HelpBox : Control
{
	public string Title = "";

	public string Body = "";

	public HelpBox()
	{
		SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer | ControlStyles.ResizeRedraw, value: true);
	}

	public void Set(string title, string body)
	{
		Title = title ?? "";
		Body = body ?? "";
		Invalidate();
	}

	protected override void OnPaint(PaintEventArgs e)
	{
		Graphics g = e.Graphics;
		g.Clear(Parent != null ? Parent.BackColor : Look.Back);
		g.SmoothingMode = SmoothingMode.AntiAlias;
		Rectangle r = new Rectangle(0, 0, Width - 1, Height - 1);
		using (GraphicsPath p = Look.Round(r, 10))
		{
			using (SolidBrush b = new SolidBrush(Look.Back))
			{
				g.FillPath(b, p);
			}
			using Pen pen = new Pen(Look.Line, 1f);
			g.DrawPath(pen, p);
		}
		if (Title.Length == 0 && Body.Length == 0)
		{
			TextRenderer.DrawText(g, "Point at a setting to see what it does.", Look.Small, new Rectangle(14, 0, Width - 28, Height), Look.Dim, TextFormatFlags.VerticalCenter);
			return;
		}
		TextRenderer.DrawText(g, Title, Look.Head, new Rectangle(14, 6, Width - 28, 22), Look.Text, TextFormatFlags.EndEllipsis);
		TextRenderer.DrawText(g, Body, Look.Small, new Rectangle(14, 28, Width - 28, Height - 32), Look.Dim, TextFormatFlags.WordBreak | TextFormatFlags.EndEllipsis);
	}
}
