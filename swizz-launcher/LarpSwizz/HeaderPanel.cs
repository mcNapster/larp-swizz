using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Windows.Forms;

namespace LarpSwizz;

internal class HeaderPanel : Panel
{
	public HeaderPanel()
	{
		DoubleBuffered = true;
		base.ResizeRedraw = true;
	}

	protected override void OnPaint(PaintEventArgs e)
	{
		Graphics graphics = e.Graphics;
		graphics.SmoothingMode = SmoothingMode.AntiAlias;
		graphics.TextRenderingHint = TextRenderingHint.ClearTypeGridFit;
		Rectangle clientRectangle = base.ClientRectangle;
		using (SolidBrush brush = new SolidBrush(Color.Black))
		{
			graphics.FillRectangle(brush, clientRectangle);
		}
		using (GraphicsPath graphicsPath = new GraphicsPath())
		{
			graphicsPath.AddEllipse(-10, -60, 200, 200);
			using PathGradientBrush pathGradientBrush = new PathGradientBrush(graphicsPath);
			pathGradientBrush.CenterColor = Color.FromArgb(150, 220, 230, 220);
			pathGradientBrush.SurroundColors = new Color[1] { Color.FromArgb(0, 0, 0, 0) };
			pathGradientBrush.CenterPoint = new PointF(100f, 30f);
			graphics.FillPath(pathGradientBrush, graphicsPath);
		}
		Badge.Draw(graphics, new RectangleF(30f, 8f, 80f, 80f));
		using (SolidBrush brush2 = new SolidBrush(Look.Text))
		{
			graphics.DrawString("LARP SWIZZ", Look.Title, brush2, 124f, 16f);
		}
		using (SolidBrush brush3 = new SolidBrush(Look.Cyan))
		{
			graphics.DrawString("Florida Man on PC, the Xbox Series build through larp", Look.Body, brush3, 128f, 60f);
		}
		using LinearGradientBrush brush4 = new LinearGradientBrush(new Rectangle(0, clientRectangle.Bottom - 2, Math.Max(1, clientRectangle.Width), 2), Look.Cyan, Look.Pink, LinearGradientMode.Horizontal);
		graphics.FillRectangle(brush4, 0, clientRectangle.Bottom - 2, clientRectangle.Width, 2);
	}
}
