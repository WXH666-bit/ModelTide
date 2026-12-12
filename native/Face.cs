using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Runtime.InteropServices;
using System.Windows;
using System.Windows.Input;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Threading;

namespace ModelTide {
  // A single layered window. Pixels outside the handle or the expanding surface stay
  // completely transparent so Windows passes clicks through to the application below.
  public class Face : FrameworkElement {
    public const double PanelWidth = 464, PanelHeight = 164;
    internal static readonly Rect OpenFrame = new Rect(1, 2, PanelWidth - 2, PanelHeight - 5);
    internal const double OpenRadius = 35.5;
    private const double Center = PanelWidth / 2;
    internal static readonly Rect HandleBounds = new Rect(Center - 55, 0, 110, 13);
    private static readonly Brush Hit = Solid("#01FFFFFF");
    private readonly ImageSource logo;
    private readonly DispatcherTimer animation = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(16) };
    private readonly Stopwatch clock = Stopwatch.StartNew();
    private double reveal, initial, blend = 1;
    private long started, updated;
    private bool expanded, refreshing, indexing = true;
    private string error, help, hover;
    private Totals previous, current;
    private class Totals {
      public double input, output;
      public List<double?> hours = new List<double?>();
    }
    public event Action<bool> GlassChanged;
    public bool IsOpen { get { return reveal == 1; } }
    public string Help { set { help = value; ToolTip = error ?? help; } }
    public bool Refreshing {
      get { return refreshing; }
      set { if (refreshing != value) { refreshing = value; Animate(); } }
    }
    public Face() {
      string path = Path.Combine(Entry.Root, "resources", "logo.png");
      if (!File.Exists(path)) path = Path.GetFullPath(Path.Combine(Entry.Root, "..", "src", "ui", "assets", "logo.png"));
      if (File.Exists(path)) {
        var image = new BitmapImage(); image.BeginInit(); image.UriSource = new Uri(path);
        image.CacheOption = BitmapCacheOption.OnLoad; image.DecodePixelWidth = 128; image.EndInit(); image.Freeze(); logo = image;
      }
      Cursor = Cursors.Hand;
      animation.Tick += (s, e) => Animate();
      MouseMove += (s, e) => {
        string action = ActionAt(e.GetPosition(this));
        if (hover != action) { hover = action; InvalidateVisual(); }
      };
      MouseLeave += (s, e) => { hover = null; InvalidateVisual(); };
      System.Windows.Controls.ToolTipService.SetInitialShowDelay(this, 1300);
      System.Windows.Controls.ToolTipService.SetPlacement(this, System.Windows.Controls.Primitives.PlacementMode.Bottom);
    }
    public string ActionAt(Point point) {
      if (expanded && point.Y >= 11 && point.Y <= 50) {
        if (point.X >= 403 && point.X < 443) return "settings";
        if (point.X >= 364 && point.X < 403) return "refresh";
      }
      return "details";
    }
    public void Error(string message) {
      if (error == message) return;
      error = message; ToolTip = error ?? help; InvalidateVisual();
    }
    public void SetUsage(Dictionary<string, object> summary, IEnumerable buckets, bool pending) {
      indexing = pending;
      previous = current;
      current = null;
      if (summary != null) {
        current = new Totals { input = Convert.ToDouble(summary["input"]), output = Convert.ToDouble(summary["output"]) };
        foreach (Dictionary<string, object> bucket in buckets)
          current.hours.Add(bucket["total"] == null ? (double?)null : Convert.ToDouble(bucket["total"]));
      }
      updated = clock.ElapsedMilliseconds;
      blend = expanded && current != null && previous != null && SystemParameters.ClientAreaAnimation ? 0 : 1;
      Animate();
    }
    public void Expand(bool open, bool animate = true) {
      if (expanded == open && animate) return;
      if (IsOpen && !open && GlassChanged != null) GlassChanged(false);
      expanded = open; initial = reveal; started = clock.ElapsedMilliseconds;
      if (!animate || !SystemParameters.ClientAreaAnimation) initial = open ? 1 : 0;
      Animate();
    }
    private void Animate() {
      long now = clock.ElapsedMilliseconds;
      double t = Math.Min(1, (now - started) / (expanded ? 265.0 : 180.0));
      double target = expanded ? 1 : 0;
      bool wasOpen = IsOpen;
      reveal = target + (initial - target) * Math.Pow(1 - t, 3);
      if (IsOpen && !wasOpen && GlassChanged != null) GlassChanged(true);
      if (blend < 1) blend = 1 - Math.Pow(1 - Math.Min(1, (now - updated) / 360.0), 3);
      if (!expanded) blend = 1;
      if (reveal != target || blend < 1 || (expanded && refreshing && SystemParameters.ClientAreaAnimation)) animation.Start();
      else animation.Stop();
      InvalidateVisual();
    }
    private static Brush Solid(string color) {
      var b = new SolidColorBrush((Color)ColorConverter.ConvertFromString(color)); b.Freeze(); return b;
    }
    private static LinearGradientBrush Gradient(double angle, params string[] stops) {
      var b = new LinearGradientBrush { StartPoint = new Point(0, 0), EndPoint = new Point(angle, 1) };
      for (int i = 0; i < stops.Length; i++)
        b.GradientStops.Add(new GradientStop((Color)ColorConverter.ConvertFromString(stops[i]), i / (double)(stops.Length - 1)));
      b.Freeze(); return b;
    }
    protected override void OnRender(DrawingContext dc) {
      base.OnRender(dc);
      dc.DrawRectangle(Hit, null, HandleBounds);
      double w = 106 + (OpenFrame.Width - 106) * reveal, h = 5 + (OpenFrame.Height - 5) * reveal;
      Rect frame = new Rect(Center - w / 2, 4 + (OpenFrame.Top - 4) * reveal, w, h);
      double radius = 2.5 + (OpenRadius - 2.5) * reveal;
      bool light = Theme.Id == "light", dark = Theme.Id == "dark";
      if (reveal < 1) {
        dc.PushOpacity(1 - reveal);
        dc.DrawRoundedRectangle(Gradient(0, "#F3F1FF", "#B4ABE9"), new Pen(Solid("#70403973"), 1), frame, radius, radius);
        dc.Pop();
      }
      if (reveal <= 0) return;
      dc.PushOpacity(Math.Min(1, reveal * 2));
      var fill = light ? Gradient(.4, "#EBFCFBFF", "#DBE1E6FF", "#EAF6F2FF") :
        dark ? Gradient(.4, "#E3474750", "#DB1D1E25", "#E036343D") :
        Gradient(.5, "#D65B5D96", "#D02D2D55", "#D042457D", "#D87273AB");
      dc.DrawRoundedRectangle(fill, new Pen(Solid("#56211B43"), 1.5), frame, radius, radius);
      // Broad, low-intensity inner reflections and a narrow pearl rim.
      dc.PushClip(new RectangleGeometry(frame, radius, radius));
      for (int i = 0; i < 6 && i * 2 < h; i++) {
        Rect inner = frame; inner.Inflate(-i, -i);
        dc.PushOpacity(.12 * Math.Pow(1 - i / 6.0, 2));
        dc.DrawRoundedRectangle(null, new Pen(Brushes.White, 2), inner, radius - i, radius - i);
        dc.Pop();
      }
      if (reveal > .4) {
        dc.PushOpacity((reveal - .4) / .6);
        dc.PushTransform(new TranslateTransform(0, -12 * (1 - reveal)));
        Content(dc, light);
        dc.Pop(); dc.Pop();
      }
      dc.Pop();
      var rim = Gradient(.25, "#CBFFFFFF", "#50D7D4FF", "#30C3B9F7", "#89F0EEFF");
      dc.DrawRoundedRectangle(null, new Pen(rim, 1.1), frame, radius, radius);
      dc.Pop();
    }
    private void Content(DrawingContext dc, bool light) {
      Brush ink = light ? Theme.Brush("ink") : Brushes.White;
      Brush accent = light ? Theme.Brush("accent") : Solid("#E3D9FF");
      if (logo != null) dc.DrawImage(logo, new Rect(31, 11, 46, 46));
      Text(dc, "ModelTide", 17, ink, 86, 19, true);
      var pen = new Pen(ink, 1.55) { StartLineCap = PenLineCap.Round, EndLineCap = PenLineCap.Round, LineJoin = PenLineJoin.Round };
      if (hover == "refresh" || hover == "settings")
        dc.DrawEllipse(Solid(light ? "#182B2244" : "#22FFFFFF"), null, new Point(hover == "refresh" ? 384 : 423, 30), 16, 16);
      dc.PushTransform(new RotateTransform(refreshing ? clock.ElapsedMilliseconds * .4 % 360 : 0, 384, 30));
      dc.DrawGeometry(null, pen, Geometry.Parse("M376,30 A8,8 0 0 1 390,25 L391,26 M391,21 L391,26 386,26 M392,30 A8,8 0 0 1 378,35 L377,34 M377,39 L377,34 382,34"));
      dc.Pop();
      dc.DrawGeometry(null, pen, Geometry.Parse("M421,21 L425,21 426,23.5 429,24 431,27 429.5,30 431,33 429,36 426,36.5 425,39 421,39 420,36.5 417,36 415,33 416.5,30 415,27 417,24 420,23.5 Z"));
      dc.DrawEllipse(null, pen, new Point(423, 30), 3.2, 3.2);
      if (error != null) dc.DrawEllipse(Solid("#FF995D"), null, new Point(395, 20), 3.5, 3.5);
      Text(dc, Locale.T("miniToday"), 13, ink, 34, 62);
      double input = 0, output = 0;
      string missing = indexing ? "···" : "—";
      if (current != null) {
        input = Math.Round(Mix(current.input, previous == null ? 0 : previous.input));
        output = Math.Round(Mix(current.output, previous == null ? 0 : previous.output));
        Trend(dc, accent, light);
      }
      double end = Text(dc, current == null ? missing : Number(input + output), 25, ink, 33, 77, true, 169);
      Text(dc, "Tokens", 14, ink, end + 7, 89);
      dc.DrawLine(new Pen(Solid(light ? "#302E2552" : "#55FFFFFF"), .9), new Point(28, 117), new Point(436, 117));
      double x = Text(dc, "↘  " + Locale.T("input"), 13, ink, 33, 128);
      Text(dc, current == null ? missing : Number(input), 14, ink, x + 7, 127, true, 114);
      x = Text(dc, "↗  " + Locale.T("output"), 13, ink, 202, 128);
      Text(dc, current == null ? missing : Number(output), 14, ink, x + 7, 127, true, 112);
      Text(dc, Locale.T("details"), 13, ink, 421, 128, false, 54, true);
      dc.DrawGeometry(null, pen, Geometry.Parse("M429,133 L433,137 429,141"));
    }
    private double Mix(double value, double old) { return old + (value - old) * blend; }
    private static string Number(double value) { return value.ToString("N0", CultureInfo.InvariantCulture); }
    private void Trend(DrawingContext dc, Brush accent, bool light) {
      var hours = current.hours;
      var points = new List<Point>();
      int last = hours.FindLastIndex(v => v.HasValue);
      double max = 1;
      for (int i = 0; i <= last; i++) {
        if (!hours[i].HasValue) continue;
        double value = hours[i].Value;
        if (previous != null && i < previous.hours.Count && previous.hours[i].HasValue) value = Mix(value, previous.hours[i].Value);
        max = Math.Max(max, value);
        points.Add(new Point(262 + 169.0 * i / Math.Max(1, last), value));
      }
      if (points.Count == 0) return;
      for (int i = 0; i < points.Count; i++) points[i] = new Point(points[i].X, 104 - 38 * points[i].Y / max);
      var path = new PathFigure { StartPoint = points[0] };
      for (int i = 1; i < points.Count; i++) {
        Point a = points[i - 1], b = points[i];
        double mid = (a.X + b.X) / 2;
        path.Segments.Add(new BezierSegment(new Point(mid, a.Y), new Point(mid, b.Y), b, true));
      }
      Point tip = points[points.Count - 1];
      var line = new PathGeometry(new[] { path });
      dc.DrawGeometry(null, new Pen(accent, 1.7), line);
      var area = path.Clone();
      area.Segments.Add(new LineSegment(new Point(tip.X, 108), false));
      area.Segments.Add(new LineSegment(new Point(points[0].X, 108), false));
      dc.DrawGeometry(Gradient(0, light ? "#5E8F65D0" : "#87B499FF", "#00B499FF"), null, new PathGeometry(new[] { area }));
      dc.DrawEllipse(accent, null, tip, 2.7, 2.7);
    }
    private double Text(DrawingContext dc, string text, double size, Brush brush, double x, double y, bool bold = false, double limit = 0, bool right = false) {
      var font = new Typeface(new FontFamily("Segoe UI, Microsoft YaHei UI"), FontStyles.Normal, bold ? FontWeights.SemiBold : FontWeights.Normal, FontStretches.Normal);
      var f = new FormattedText(text, CultureInfo.GetCultureInfo(Locale.Language), FlowDirection.LeftToRight, font, size, brush, VisualTreeHelper.GetDpi(this).PixelsPerDip);
      if (limit > 0 && f.Width > limit) { f.SetFontSize(size * limit / f.Width); y += size - f.Height * .75; }
      dc.DrawText(f, new Point(right ? x - f.Width : x, y));
      return x + f.Width;
    }
  }

  public static partial class Native {
    [StructLayout(LayoutKind.Sequential)]
    private struct Accent { public int state, flags; public uint tint; public int animation; }
    [StructLayout(LayoutKind.Sequential)]
    private struct Composition { public int attribute; public IntPtr data; public IntPtr size; }
    [DllImport("user32.dll")] private static extern bool SetWindowCompositionAttribute(IntPtr hwnd, ref Composition settings);
    [DllImport("gdi32.dll")] private static extern IntPtr CreateRoundRectRgn(int x, int y, int right, int bottom, int w, int h);
    [DllImport("gdi32.dll")] private static extern bool DeleteObject(IntPtr obj);
    [DllImport("user32.dll")] private static extern int SetWindowRgn(IntPtr hwnd, IntPtr region, bool redraw);

    // Ask the compositor for live acrylic only at rest. The WPF tint and rim
    // also keep the text readable when Windows transparency effects are off.
    public static void Glass(IntPtr hwnd, bool enabled) {
      if (hwnd == IntPtr.Zero) return;
      if (enabled) {
        double dpi = GetDpiForWindow(hwnd) / 96.0;
        Rect frame = Face.OpenFrame;
        int diameter = (int)Math.Round(2 * Face.OpenRadius * dpi);
        IntPtr region = CreateRoundRectRgn((int)Math.Round(frame.Left * dpi), (int)Math.Round(frame.Top * dpi),
          (int)Math.Round(frame.Right * dpi) + 1, (int)Math.Round(frame.Bottom * dpi) + 1, diameter, diameter);
        if (SetWindowRgn(hwnd, region, true) == 0) DeleteObject(region);
      }
      // Without this flag the compositor blurs the entire rectangular HWND, including
      // transparent corners, even though SetWindowRgn already clips mouse input.
      const int respectWindowRegion = 0x10;
      var policy = new Accent { state = enabled ? 4 : 0, flags = enabled ? respectWindowRegion : 0, tint = 0x10282020 };
      var pin = GCHandle.Alloc(policy, GCHandleType.Pinned);
      try {
        var settings = new Composition { attribute = 19, data = pin.AddrOfPinnedObject(), size = new IntPtr(Marshal.SizeOf(policy)) };
        SetWindowCompositionAttribute(hwnd, ref settings);
      } finally { pin.Free(); }
      if (!enabled) SetWindowRgn(hwnd, IntPtr.Zero, true);
    }
  }
}
