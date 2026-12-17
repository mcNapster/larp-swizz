using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace LarpSwizz;

internal static class Look
{
	public static readonly Color Back = Color.FromArgb(6, 8, 6);

	public static readonly Color Panel = Color.FromArgb(14, 18, 14);

	public static readonly Color Field = Color.FromArgb(24, 31, 24);

	public static readonly Color Line = Color.FromArgb(44, 62, 40);

	public static readonly Color Text = Color.FromArgb(232, 242, 228);

	public static readonly Color Dim = Color.FromArgb(138, 158, 132);

	public static readonly Color Pink = Color.FromArgb(16, 124, 16);

	public static readonly Color PinkHover = Color.FromArgb(52, 160, 28);

	public static readonly Color Orange = Color.FromArgb(255, 170, 60);

	public static readonly Color Cyan = Color.FromArgb(158, 232, 20);

	// The card the pages sit on, and the line between rows.
	public static readonly Color Card = Color.FromArgb(12, 16, 12);

	public static readonly Color Rule = Color.FromArgb(30, 40, 28);

	// Rows are this wide; the controls stand at their right end.
	public const int RowW = 680;

	[System.Runtime.InteropServices.DllImport("uxtheme.dll", CharSet = System.Runtime.InteropServices.CharSet.Unicode)]
	private static extern int SetWindowTheme(System.IntPtr hwnd, string app, string idList);

	// Dark scroll bars on a scrolling panel (Windows 10 1809 and later; nothing elsewhere).
	public static void DarkScroll(Control c)
	{
		c.HandleCreated += delegate
		{
			try
			{
				SetWindowTheme(c.Handle, "DarkMode_Explorer", null);
			}
			catch
			{
			}
		};
	}

	public static readonly Font RowFont = new Font("Segoe UI Semibold", 10f);

	public static GraphicsPath Round(Rectangle r, int radius)
	{
		GraphicsPath p = new GraphicsPath();
		int d = System.Math.Max(1, System.Math.Min(2 * radius, System.Math.Min(r.Width, r.Height)));
		p.AddArc(r.X, r.Y, d, d, 180f, 90f);
		p.AddArc(r.Right - d, r.Y, d, d, 270f, 90f);
		p.AddArc(r.Right - d, r.Bottom - d, d, d, 0f, 90f);
		p.AddArc(r.X, r.Bottom - d, d, d, 90f, 90f);
		p.CloseFigure();
		return p;
	}

	public static readonly Font Title = new Font("Segoe UI", 22f, FontStyle.Bold);

	public static readonly Font Head = new Font("Segoe UI Semibold", 11f);

	public static readonly Font Body = new Font("Segoe UI", 9.5f);

	public static readonly Font Small = new Font("Segoe UI", 8.5f);

	public static readonly Font Mono = new Font("Consolas", 9f);

	public static readonly Font Big = new Font("Segoe UI", 15f, FontStyle.Bold);

	public static Label Label(string text, Font font, Color color)
	{
		Label label = new Label();
		label.Text = text;
		label.Font = font;
		label.ForeColor = color;
		label.BackColor = Color.Transparent;
		label.AutoSize = true;
		return label;
	}

	public static Button Button(string text, bool strong)
	{
		RoundButton button = new RoundButton();
		button.Strong = strong;
		button.Text = text;
		button.FlatStyle = FlatStyle.Flat;
		button.Cursor = Cursors.Hand;
		button.Font = (strong ? Big : Body);
		button.ForeColor = (strong ? Color.White : Text);
		button.BackColor = (strong ? Pink : Field);
		button.FlatAppearance.BorderColor = (strong ? Pink : Line);
		button.FlatAppearance.MouseOverBackColor = (strong ? PinkHover : Line);
		button.FlatAppearance.BorderSize = 1;
		return button;
	}

	public static ComboBox Combo()
	{
		return new Dropdown();
	}

	public static TextBox Box()
	{
		TextBox textBox = new TextBox();
		textBox.BorderStyle = BorderStyle.FixedSingle;
		textBox.BackColor = Field;
		textBox.ForeColor = Text;
		textBox.Font = Body;
		return textBox;
	}

	public static CheckBox Check(string text)
	{
		CheckBox c = new Toggle();
		c.Text = text;
		c.Font = Body;
		c.ForeColor = Text;
		c.BackColor = Back;
		c.Cursor = Cursors.Hand;
		c.AutoSize = false;
		c.Size = new Size(RowW, 44);
		return c;
	}
}
