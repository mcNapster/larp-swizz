using System.Drawing;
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
		Button button = new Button();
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
		ComboBox c = new ComboBox();
		c.DropDownStyle = ComboBoxStyle.DropDownList;
		c.FlatStyle = FlatStyle.Flat;
		c.BackColor = Field;
		c.ForeColor = Text;
		c.Font = Body;
		c.DrawMode = DrawMode.OwnerDrawFixed;
		c.ItemHeight = 20;
		c.DrawItem += delegate(object s, DrawItemEventArgs e)
		{
			bool flag = (e.State & DrawItemState.Selected) != 0 && (e.State & DrawItemState.ComboBoxEdit) == 0;
			using (SolidBrush brush = new SolidBrush(flag ? Pink : Field))
			{
				e.Graphics.FillRectangle(brush, e.Bounds);
			}
			if (e.Index >= 0)
			{
				TextRenderer.DrawText(e.Graphics, c.Items[e.Index].ToString(), Body, e.Bounds, flag ? Color.White : Text, TextFormatFlags.EndEllipsis | TextFormatFlags.VerticalCenter);
			}
		};
		return c;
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
		c.Size = new Size(TextRenderer.MeasureText(text, Body).Width + 40, 28);
		c.TextChanged += delegate
		{
			c.Width = TextRenderer.MeasureText(c.Text, Body).Width + 40;
		};
		return c;
	}
}
