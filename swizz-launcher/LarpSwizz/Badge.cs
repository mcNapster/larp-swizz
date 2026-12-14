using System;
using System.Drawing;
using System.Drawing.Drawing2D;

namespace LarpSwizz;

internal static class Badge
{
	public static void Draw(Graphics g, RectangleF b)
	{
		float num = b.X + b.Width / 2f;
		float num2 = b.Y + b.Height / 2f;
		float num3 = b.Width / 2f;
		float num4 = num3 * 0.8f;
		PointF[] array = Hex(num, num2, num3);
		PointF[] array2 = Hex(num, num2, num4);
		Color[] array3 = new Color[6]
		{
			Color.FromArgb(190, 250, 60),
			Color.FromArgb(120, 200, 20),
			Color.FromArgb(40, 110, 16),
			Color.FromArgb(20, 70, 12),
			Color.FromArgb(30, 90, 14),
			Color.FromArgb(150, 225, 40)
		};
		for (int i = 0; i < 6; i++)
		{
			using SolidBrush brush = new SolidBrush(array3[i]);
			g.FillPolygon(brush, new PointF[4]
			{
				array[i],
				array[(i + 1) % 6],
				array2[(i + 1) % 6],
				array2[i]
			});
		}
		using (LinearGradientBrush brush2 = new LinearGradientBrush(new PointF(num - num4, num2 - num4), new PointF(num + num4, num2 + num4), Color.FromArgb(200, 240, 20), Color.FromArgb(30, 140, 20)))
		{
			g.FillPolygon(brush2, array2);
		}
		float num5 = num4 / 30f;
		using (Pen pen = new Pen(Color.FromArgb(8, 14, 8), 3.4f * num5))
		{
			pen.StartCap = LineCap.Round;
			pen.EndCap = LineCap.Round;
			g.DrawBezier(pen, num + 4f * num5, num2 + 22f * num5, num + 6f * num5, num2 + 8f * num5, num + 2f * num5, num2 - 4f * num5, num - 2f * num5, num2 - 12f * num5);
		}
		PointF from = new PointF(num - 2f * num5, num2 - 12f * num5);
		using (SolidBrush b2 = new SolidBrush(Color.FromArgb(8, 14, 8)))
		{
			Frond(g, b2, from, new PointF(num - 22f * num5, num2 - 6f * num5), new PointF(num - 14f * num5, num2 - 22f * num5), num5);
			Frond(g, b2, from, new PointF(num - 16f * num5, num2 + 4f * num5), new PointF(num - 22f * num5, num2 - 10f * num5), num5);
			Frond(g, b2, from, new PointF(num + 18f * num5, num2 - 4f * num5), new PointF(num + 12f * num5, num2 - 20f * num5), num5);
			Frond(g, b2, from, new PointF(num + 14f * num5, num2 + 6f * num5), new PointF(num + 20f * num5, num2 - 8f * num5), num5);
			Frond(g, b2, from, new PointF(num + 2f * num5, num2 - 26f * num5), new PointF(num - 6f * num5, num2 - 24f * num5), num5);
		}
		using Pen pen2 = new Pen(Color.FromArgb(8, 14, 8), 2.2f * num5);
		g.DrawArc(pen2, num - 20f * num5, num2 + 18f * num5, 40f * num5, 12f * num5, 200f, 140f);
	}

	private static void Frond(Graphics g, Brush b, PointF from, PointF to, PointF bend, float s)
	{
		using GraphicsPath graphicsPath = new GraphicsPath();
		graphicsPath.AddBezier(from, bend, bend, to);
		PointF pointF = new PointF((bend.X + from.X) / 2f + 3f * s, (bend.Y + from.Y) / 2f + 5f * s);
		graphicsPath.AddBezier(to, pointF, pointF, from);
		g.FillPath(b, graphicsPath);
	}

	private static PointF[] Hex(float cx, float cy, float R)
	{
		PointF[] array = new PointF[6];
		for (int i = 0; i < 6; i++)
		{
			double num = Math.PI / 180.0 * (double)(60 * i - 120);
			ref PointF reference = ref array[i];
			reference = new PointF(cx + (float)((double)R * Math.Cos(num + Math.PI / 6.0)), cy + (float)((double)R * Math.Sin(num + Math.PI / 6.0)));
		}
		return array;
	}
}
