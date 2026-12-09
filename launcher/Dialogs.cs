// The launcher's own question and message boxes, in its look, in place of Windows' message boxes.
using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Windows.Forms;

namespace Larp
{
    // A box with a caption, a line in bold (the text up to its first blank line), the rest under it, and one or
    // two buttons. Laid out in the display's own pixels (Theme.S), so it is not scaled as the main window is.
    class AskBox : Form
    {
        // Long words (paths) are broken where they do not fit, as a text box does.
        const TextFormatFlags Wrap = TextFormatFlags.WordBreak | TextFormatFlags.TextBoxControl | TextFormatFlags.NoPrefix | TextFormatFlags.NoPadding;
        readonly string caption, head, body;
        readonly Point captionAt;
        readonly Rectangle headBox, bodyBox;

        // `no` null: one button (`yes`), a message. `owned`: shown over the launcher's window.
        AskBox(string title, string text, string yes, string no, bool owned)
        {
            caption = title.ToUpperInvariant();
            int cut = text.IndexOf("\n\n", StringComparison.Ordinal);
            head = cut < 0 ? text : text.Substring(0, cut);
            body = cut < 0 ? "" : text.Substring(cut + 2);
            Text = "Larp Swizz";
            FormBorderStyle = FormBorderStyle.FixedDialog;
            MaximizeBox = false; MinimizeBox = false; ShowIcon = false;
            ShowInTaskbar = !owned;
            StartPosition = owned ? FormStartPosition.CenterParent : FormStartPosition.CenterScreen;
            AutoScaleMode = AutoScaleMode.None;
            BackColor = Theme.Surface;
            DoubleBuffered = true;

            int pad = Theme.S(26), width = Theme.S(520), inner = width - 2 * pad, y = pad;
            captionAt = new Point(pad, y);
            y += Theme.S(28);
            headBox = new Rectangle(pad, y, inner, TextRenderer.MeasureText(head, Theme.Strong, new Size(inner, int.MaxValue), Wrap).Height);
            y = headBox.Bottom;
            if (body.Length > 0)
            {
                y += Theme.S(12);
                bodyBox = new Rectangle(pad, y, inner, TextRenderer.MeasureText(body, Theme.Body, new Size(inner, int.MaxValue), Wrap).Height);
                y = bodyBox.Bottom;
            }
            y += Theme.S(26);

            // What goes on at the right, filled; beside it what leaves things as they are, which Enter and Esc press.
            int high = Theme.S(36);
            Button accept = Theme.Button(yes, ButtonKind.Primary);
            int wide = Math.Max(Theme.S(110), TextRenderer.MeasureText(yes, accept.Font).Width + Theme.S(44));
            accept.SetBounds(width - pad - wide, y, wide, high);
            accept.DialogResult = DialogResult.Yes;
            Controls.Add(accept);
            Button leave = accept;
            if (no != null)
            {
                leave = Theme.Button(no, ButtonKind.Secondary);
                int w = Math.Max(Theme.S(100), TextRenderer.MeasureText(no, leave.Font).Width + Theme.S(44));
                leave.SetBounds(accept.Left - Theme.S(10) - w, y, w, high);
                leave.DialogResult = DialogResult.Cancel;
                Controls.Add(leave);
            }
            AcceptButton = leave;
            CancelButton = leave;
            ActiveControl = leave;
            ClientSize = new Size(width, y + high + pad);
        }

        protected override void OnHandleCreated(EventArgs e)
        {
            base.OnHandleCreated(e);
            Theme.DarkFrame(Handle);
        }

        protected override void OnPaint(PaintEventArgs e)
        {
            Graphics g = e.Graphics;
            g.Clear(Theme.Surface);
            Rectangle rule = new Rectangle(0, 0, ClientSize.Width, Theme.S(3));
            using (LinearGradientBrush b = new LinearGradientBrush(Rectangle.Inflate(rule, 1, 1), Theme.Accent, Theme.Accent2, 0f))
                g.FillRectangle(b, rule);
            TextRenderer.DrawText(g, caption, Theme.Caption, captionAt, Theme.Accent2, TextFormatFlags.NoPrefix | TextFormatFlags.NoPadding);
            TextRenderer.DrawText(g, head, Theme.Strong, headBox, Theme.Text, Wrap);
            if (body.Length > 0) TextRenderer.DrawText(g, body, Theme.Body, bodyBox, Theme.Dim, Wrap);
        }

        // A question before what takes long or cannot be undone: true when `yes` was pressed. Cancel is the
        // button Enter, Esc and the window's close press.
        public static bool Ask(IWin32Window owner, string title, string text, string yes)
        {
            using (AskBox box = new AskBox(title, text, yes, "Cancel", owner != null))
                return box.ShowDialog(owner) == DialogResult.Yes;
        }

        // A message with an OK.
        public static void Tell(IWin32Window owner, string title, string text)
        {
            using (AskBox box = new AskBox(title, text, "OK", null, owner != null))
                box.ShowDialog(owner);
        }
    }
}
