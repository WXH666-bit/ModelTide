using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection;
using System.Windows;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using ModelTide;
using Forms = System.Windows.Forms;
using Drawing = System.Drawing;
class ThemeTests {
  static RenderTargetBitmap Render(Face face, string file) {
    face.Measure(new Size(Face.PanelWidth, Face.PanelHeight));
    face.Arrange(new Rect(0, 0, Face.PanelWidth, Face.PanelHeight)); face.UpdateLayout();
    var bitmap = new RenderTargetBitmap((int)Face.PanelWidth * 2, (int)Face.PanelHeight * 2, 192, 192, PixelFormats.Pbgra32);
    bitmap.Render(face);
    var png = new PngBitmapEncoder(); png.Frames.Add(BitmapFrame.Create(bitmap));
    using (var output = File.Create(file)) png.Save(output);
    return bitmap;
  }
  static byte[] Pixel(RenderTargetBitmap bitmap, int x, int y) {
    byte[] pixel = new byte[4]; bitmap.CopyPixels(new Int32Rect(x * 2, y * 2, 1, 1), pixel, 4, 0);
    return pixel;
  }
  [STAThread] static void Main(string[] args) {
    Entry.Pipe = "modeltide-theme-test-" + System.Diagnostics.Process.GetCurrentProcess().Id;
    var widget = new Widget();
    var setup = typeof(Widget).GetMethod("SetupTray", BindingFlags.Instance | BindingFlags.NonPublic);
    var trayField = typeof(Widget).GetField("tray", BindingFlags.Instance | BindingFlags.NonPublic);
    var themesField = typeof(Widget).GetField("themeItems", BindingFlags.Instance | BindingFlags.NonPublic);
    foreach (string id in Theme.Ids) {
      Theme.Set(id); Locale.Language = id == "light" ? "en" : "zh-CN";
      setup.Invoke(widget, null);
      var tray = (Forms.NotifyIcon)trayField.GetValue(widget);
      var items = (Dictionary<string, Forms.ToolStripMenuItem>)themesField.GetValue(widget);
      if (!items[id].Checked || items[id].Text != Theme.Label(id)) throw new Exception("Theme menu selection or translation missing");
      int checkedCount = 0; foreach (var item in items.Values) if (item.Checked) checkedCount++;
      if (checkedCount != 1 || tray.ContextMenuStrip.BackColor != Theme.Color("bg")) throw new Exception("Menu did not receive the selected theme");
      var face = (Face)widget.Content;
      face.Expand(false, false);
      var collapsed = Render(face, Path.Combine(args[0], "handle.png"));
      if (Pixel(collapsed, 232, 6)[3] < 180 || Pixel(collapsed, 232, 0)[3] == 0 ||
          Pixel(collapsed, 232, 30)[3] != 0 || Pixel(collapsed, 100, 6)[3] != 0)
        throw new Exception("Collapsed widget must leave the surrounding application clickable");
      var hours = new List<Dictionary<string, object>>();
      foreach (int? value in new int?[] { 12000, 52000, 43000, 95500, 141000, 69000, 114000, 209000, 58000, 93000, 135130, 263000, null })
        hours.Add(new Dictionary<string, object> { { "total", value } });
      face.SetUsage(new Dictionary<string, object> { { "input", 1126420 }, { "output", 158210 } }, hours, false);
      face.Expand(true, false);
      var bitmap = Render(face, Path.Combine(args[0], "widget-" + id + ".png"));
      byte[] tint = Pixel(bitmap, 210, 28);
      if (tint[3] < 180 || tint[3] == 255 || (id == "light") != (tint[0] > 160) ||
          (id == "violet") != (tint[0] - tint[2] > 20) || Pixel(bitmap, 1, 1)[3] != 0)
        throw new Exception("Glass surface or theme missing: " + id);
      if (face.ActionAt(new Point(384, 30)) != "refresh" || face.ActionAt(new Point(423, 30)) != "settings" ||
          face.ActionAt(new Point(408, 134)) != "details") throw new Exception("Wrong hover action");
      // Render the real WinForms menu and its theme submenu for visual review.
      var menu = tray.ContextMenuStrip; menu.Show(new Drawing.Point(20, 20)); Forms.Application.DoEvents();
      using (var image = new Drawing.Bitmap(menu.Width, menu.Height)) {
        menu.DrawToBitmap(image, new Drawing.Rectangle(Drawing.Point.Empty, image.Size)); image.Save(Path.Combine(args[0], "tray-" + id + ".png"));
      }
      menu.Close();
    }
    ((Forms.NotifyIcon)trayField.GetValue(widget)).Dispose();
    if (Theme.Normalize("invalid") != "violet") throw new Exception("Missing legacy theme fallback");
    Console.WriteLine("PASS: native widget paints, menu colors, exclusive selection, labels and legacy fallback.");
  }
}
