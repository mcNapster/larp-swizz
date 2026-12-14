using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using System.Windows.Forms;
using Larp;

namespace LarpSwizz;

internal static class Program
{
	[STAThread]
	private static void Main()
	{
		Application.EnableVisualStyles();
		Application.SetCompatibleTextRenderingDefault(defaultValue: false);
		string[] commandLineArgs = Environment.GetCommandLineArgs();
		int num = Array.IndexOf(commandLineArgs, "--badge");
		if (num > 0 && num + 1 < commandLineArgs.Length)
		{
			using (Bitmap bitmap = new Bitmap(256, 256))
			{
				using Graphics graphics = Graphics.FromImage(bitmap);
				graphics.SmoothingMode = SmoothingMode.AntiAlias;
				graphics.Clear(Color.Transparent);
				Badge.Draw(graphics, new RectangleF(4f, 4f, 248f, 248f));
				bitmap.Save(commandLineArgs[num + 1], ImageFormat.Png);
				return;
			}
		}
		int num2 = Array.IndexOf(commandLineArgs, "--snap");
		if (num2 > 0 && num2 + 1 < commandLineArgs.Length)
		{
			MainForm mainForm = new MainForm();
			mainForm.Quiet = true;
			mainForm.StartPosition = FormStartPosition.Manual;
			mainForm.Location = new Point(-8000, 0);
			mainForm.Show();
			Application.DoEvents();
			using (Bitmap bitmap2 = new Bitmap(mainForm.Width, mainForm.Height))
			{
				mainForm.DrawToBitmap(bitmap2, new Rectangle(0, 0, mainForm.Width, mainForm.Height));
				bitmap2.Save(commandLineArgs[num2 + 1], ImageFormat.Png);
			}
			File.WriteAllText(commandLineArgs[num2 + 1] + ".txt", mainForm.Describe());
		}
		else
		{
			try
			{
				Updater.CleanUp(Application.ExecutablePath);
			}
			catch (Exception)
			{
			}
			Application.Run(new MainForm());
		}
	}
}
