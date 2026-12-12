using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.IO.Pipes;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Web.Script.Serialization;
using System.Windows;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;

using System.Windows.Threading;
using Forms = System.Windows.Forms;

namespace ModelTide {
  public static class Entry {
    public static string Pipe;
    public static string Root = AppDomain.CurrentDomain.BaseDirectory;
    public static JavaScriptSerializer Json = new JavaScriptSerializer();
    [STAThread] public static void Main() {
      string[] args = Environment.GetCommandLineArgs();
      if (args.Length == 3 && args[1] == "--apply-update") { Environment.ExitCode = UpdateInstaller.Run(args[2]); return; }
      string source = Environment.GetEnvironmentVariable("MODELTIDE_DATA_DIR") ?? Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
      using (var sha = SHA256.Create()) Pipe = "modeltide-" + BitConverter.ToString(sha.ComputeHash(Encoding.UTF8.GetBytes(source))).Replace("-", "").ToLowerInvariant().Substring(0, 16);
      if (UpdateInstaller.IsUpdating(Pipe)) return;
      bool fresh;
      using (var mutex = new Mutex(true, "Local\\" + Pipe, out fresh)) {
        if (!fresh) { if (Array.IndexOf(args, "--watcher") < 0) { try { Rpc("open", null).Wait(2500); } catch {} } return; }
        RenderOptions.ProcessRenderMode = RenderMode.SoftwareOnly;
        var app = new Application { ShutdownMode = ShutdownMode.OnMainWindowClose };
        app.Run(new Widget());
      }
    }
    public static Task<Dictionary<string, object>> Rpc(string method, object parameters) {
      return Task.Run(() => {
        using (var pipe = new NamedPipeClientStream(".", Pipe, PipeDirection.InOut, PipeOptions.Asynchronous)) {
          pipe.Connect(2500);
          var writer = new StreamWriter(pipe, new UTF8Encoding(false));
          writer.WriteLine(Json.Serialize(new { method = method, @params = parameters ?? new object() })); writer.Flush();
          var reader = new StreamReader(pipe, Encoding.UTF8);
          var read = reader.ReadLineAsync();
          if (!read.Wait(12000)) throw new IOException(Locale.T("timeout"));
          var reply = Json.Deserialize<Dictionary<string, object>>(read.Result);
          if (reply.ContainsKey("error")) throw new IOException(Convert.ToString(reply["error"]));
          return reply["result"] as Dictionary<string, object>;
        }
      });
    }
  }
  public class Widget : Window {
    private readonly Face face = new Face();
    private readonly DispatcherTimer follow = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(300) };
    private readonly DispatcherTimer poll = new DispatcherTimer { Interval = TimeSpan.FromSeconds(2) };
    private Forms.NotifyIcon tray;
    private Forms.ToolStripMenuItem followItem, startupItem, topItem, codexOnlyItem;
    private Forms.ToolStripMenuItem updateItem, cancelUpdateItem;
    private ReleaseUpdate availableUpdate;
    private CancellationTokenSource updateCancellation;
    private string updatePhase;
    private int downloadPercent;
    private readonly EventWaitHandle updateSignal = new EventWaitHandle(false, EventResetMode.ManualReset, UpdateInstaller.EventName(Entry.Pipe));
    private readonly EventWaitHandle codexStopped = new EventWaitHandle(false, EventResetMode.ManualReset, "Local\\" + Entry.Pipe + "-codex-stopped");
    private readonly Dictionary<string, Forms.ToolStripMenuItem> zoneItems = new Dictionary<string, Forms.ToolStripMenuItem>();
    private readonly Dictionary<string, Forms.ToolStripMenuItem> themeItems = new Dictionary<string, Forms.ToolStripMenuItem>();
    private Process collector, detail;
    private IntPtr hwnd, target;
    private DateTime searchAfter = DateTime.MinValue;
    private bool querying, closing;
    private bool readyToClose, watcherChecked;
    private bool onlyInCodex = true;
    private readonly DispatcherTimer leave = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(220) };
    private long commandSequence;
    private string snapshotKey;
    private Dictionary<string, object> lastUsage;
    private int refreshMinutes = 30;
    private readonly Dictionary<int, Forms.ToolStripMenuItem> intervalItems = new Dictionary<int, Forms.ToolStripMenuItem>();
    private int centerX, topY;
    private bool standalone = Environment.GetEnvironmentVariable("MODELTIDE_TEST_STANDALONE") == "1";
    public Widget() {
      Title = Locale.T("miniTitle"); Width = Face.PanelWidth; Height = Face.PanelHeight; Left = (SystemParameters.WorkArea.Width - Width) / 2; Top = SystemParameters.WorkArea.Top;
      WindowStyle = WindowStyle.None; ResizeMode = ResizeMode.NoResize; AllowsTransparency = true;
      Background = Brushes.Transparent; Topmost = true; ShowInTaskbar = standalone; ShowActivated = false;
      Content = face;
      SourceInitialized += (s, e) => { hwnd = new WindowInteropHelper(this).Handle; Dock(); };
      Loaded += async (s, e) => { SetupTray(); StartCollector(); follow.Tick += (a, b) => Follow(); follow.Start(); poll.Tick += async (a, b) => await Update(); poll.Start(); await Update(); };
      face.MouseEnter += (s, e) => { leave.Stop(); face.Expand(true); };
      face.MouseLeave += (s, e) => leave.Start();
      leave.Tick += (s, e) => {
        // The acrylic region begins just below the screen edge. Keep the panel
        // open while the pointer is parked on the original handle in that gap.
        var cursor = Forms.Cursor.Position;
        if (face.IsOpen && Face.HandleBounds.Contains(face.PointFromScreen(new Point(cursor.X, cursor.Y)))) return;
        leave.Stop();
        if (!face.IsMouseOver) face.Expand(false);
      };
      IsVisibleChanged += (s, e) => { if (!IsVisible) { leave.Stop(); face.Expand(false, false); } };
      face.GlassChanged += enabled => Native.Glass(hwnd, enabled);
      face.MouseLeftButtonUp += async (s, e) => {
        switch (face.ActionAt(e.GetPosition(face))) {
          case "refresh": await RefreshUsage(); break;
          case "settings": OpenDetail(true); break;
          default: OpenDetail(); break;
        }
      };
      face.MouseRightButtonUp += (s, e) => { if (tray != null) tray.ContextMenuStrip.Show(Forms.Cursor.Position); };
      Closing += async (s, e) => {
        if (readyToClose) return;
        e.Cancel = true;
        if (closing) return;
        closing = true; Hide();
        if (updateCancellation != null) updateCancellation.Cancel();
        follow.Stop(); poll.Stop(); leave.Stop(); if (tray != null) tray.Dispose();
        if (detail != null) { try { detail.CloseMainWindow(); } catch {} }
        // Keep the widget mutex until its collector has flushed SQLite and exited.
        // The watcher cannot start the next owner against an old named pipe.
        try { await Entry.Rpc("shutdown", new { ownerPid = Process.GetCurrentProcess().Id }); } catch {}
        if (collector != null) await Task.Run(() => {
          try { if (!collector.WaitForExit(5000)) { collector.Kill(); collector.WaitForExit(); } } catch (InvalidOperationException) {}
        });
        updateSignal.Dispose(); codexStopped.Dispose(); readyToClose = true; Close();
      };
    }
    private void SetupTray() {
      if (tray == null) {
        tray = new Forms.NotifyIcon { Visible = true, Icon = System.Drawing.Icon.ExtractAssociatedIcon(System.Reflection.Assembly.GetExecutingAssembly().Location) };
        tray.DoubleClick += (s, e) => Dispatcher.Invoke(new Action(OpenDetail));
      }
      tray.Text = Locale.T("trayTitle");
      var oldMenu = tray.ContextMenuStrip;
      var menu = new Forms.ContextMenuStrip();
      menu.Items.Add(Locale.T("open"), null, (s, e) => Dispatcher.Invoke(new Action(OpenDetail)));
      menu.Items.Add(Locale.T("refreshStats"), null, async (s, e) => await RefreshUsage());
      var intervals = new Forms.ToolStripMenuItem(Locale.T("refreshInterval")); intervalItems.Clear();
      foreach (int minutes in new[] { 5, 15, 30, 60, 120 }) {
        int value = minutes;
        var item = new Forms.ToolStripMenuItem(Locale.T("refreshMinutes").Replace("{minutes}", value.ToString())) { Checked = value == refreshMinutes };
        item.Click += async (s, e) => await Setting(new { refreshIntervalMinutes = value });
        intervals.DropDownItems.Add(item); intervalItems[value] = item;
      }
      intervals.DropDownItems.Add(Locale.T("customRefresh"), null, (s, e) => CustomRefreshInterval());
      menu.Items.Add(intervals);
      menu.Items.Add(new Forms.ToolStripSeparator());
      var themes = new Forms.ToolStripMenuItem(Locale.T("theme")); themeItems.Clear();
      foreach (string theme in Theme.Ids) {
        string id = theme;
        var item = new Forms.ToolStripMenuItem(Theme.Label(id)) { Checked = id == Theme.Id };
        item.Click += async (s, e) => await Setting(new { theme = id });
        themes.DropDownItems.Add(item); themeItems[id] = item;
      }
      menu.Items.Add(themes);
      topItem = new Forms.ToolStripMenuItem(Locale.T("alwaysOnTop")); topItem.Checked = true; topItem.Click += async (s, e) => await Setting(new { alwaysOnTop = !topItem.Checked }); menu.Items.Add(topItem);
      codexOnlyItem = new Forms.ToolStripMenuItem(Locale.T("onlyInCodex")) { Checked = onlyInCodex, ToolTipText = Locale.T("onlyInCodexHint") };
      codexOnlyItem.Click += async (s, e) => await Setting(new { onlyInCodex = !onlyInCodex }); menu.Items.Add(codexOnlyItem);
      var zones = new Forms.ToolStripMenuItem(Locale.T("timezone")); zoneItems.Clear();
      foreach (Dictionary<string, object> zone in Locale.Zones) {
        string id = Convert.ToString(zone["id"]);
        var item = new Forms.ToolStripMenuItem(Convert.ToString(zone[Locale.Language]) + " · " + id);
        item.Click += async (s, e) => await Setting(new { timezone = id });
        zones.DropDownItems.Add(item); zoneItems[id] = item;
      }
      zones.DropDownItems.Add(Locale.T("moreSettings"), null, (s, e) => OpenDetail(true)); menu.Items.Add(zones);
      var languages = new Forms.ToolStripMenuItem(Locale.T("language"));
      var chinese = new Forms.ToolStripMenuItem("简体中文") { Checked = Locale.Language == "zh-CN" };
      var english = new Forms.ToolStripMenuItem("English") { Checked = Locale.Language == "en" };
      chinese.Click += async (s, e) => await Setting(new { language = "zh-CN" });
      english.Click += async (s, e) => await Setting(new { language = "en" });
      languages.DropDownItems.Add(chinese); languages.DropDownItems.Add(english); menu.Items.Add(languages);
      followItem = new Forms.ToolStripMenuItem(Locale.T("followCodex")) { ToolTipText = Locale.T("followCodexHint") }; followItem.Click += async (s, e) => await Setting(new { followCodex = !followItem.Checked }); menu.Items.Add(followItem);
      startupItem = new Forms.ToolStripMenuItem(Locale.T("launchAtLogin")) { ToolTipText = Locale.T("launchAtLoginHint") }; startupItem.Click += async (s, e) => await Setting(new { launchAtLogin = !startupItem.Checked }); menu.Items.Add(startupItem);
      menu.Items.Add(new Forms.ToolStripSeparator());
      menu.Items.Add(new Forms.ToolStripMenuItem("ModelTide v" + UpdateClient.CurrentVersion) { Enabled = false });
      updateItem = new Forms.ToolStripMenuItem(); updateItem.Click += async (s, e) => await CheckOrInstallUpdate(); menu.Items.Add(updateItem);
      cancelUpdateItem = new Forms.ToolStripMenuItem(Locale.T("cancelUpdate")); cancelUpdateItem.Click += (s, e) => { if (updateCancellation != null) updateCancellation.Cancel(); }; menu.Items.Add(cancelUpdateItem);
      RefreshUpdateMenu();
      menu.Items.Add(Locale.T("quit"), null, (s, e) => Dispatcher.Invoke(new Action(Close)));
      Theme.ApplyMenu(menu);
      tray.ContextMenuStrip = menu; if (oldMenu != null) oldMenu.Dispose();
    }
    private void CustomRefreshInterval() {
      using (var dialog = new Forms.Form { Text = Locale.T("customRefresh"), Width = 330, Height = 140, StartPosition = Forms.FormStartPosition.CenterScreen, FormBorderStyle = Forms.FormBorderStyle.FixedDialog, MaximizeBox = false, MinimizeBox = false, TopMost = true }) {
        var number = new Forms.NumericUpDown { Minimum = 1, Maximum = 1440, Value = refreshMinutes, Left = 18, Top = 18, Width = 270 };
        number.ValueChanged += async (s, e) => await Setting(new { refreshIntervalMinutes = (int)number.Value });
        dialog.Controls.Add(number);
        dialog.ShowDialog();
      }
    }
    private void RefreshUpdateMenu() {
      if (closing || updateItem == null) return;
      updateItem.Enabled = updatePhase == null;
      updateItem.Text = updatePhase == null ? (availableUpdate == null ? Locale.T("checkUpdates") : Locale.T("installUpdate") + " v" + availableUpdate.Version) : Locale.T(updatePhase) + (updatePhase == "downloadingUpdate" ? " " + downloadPercent + "%" : "");
      cancelUpdateItem.Visible = updatePhase == "checkingUpdate" || updatePhase == "downloadingUpdate";
    }
    private async Task CheckOrInstallUpdate() {
      if (updatePhase != null) return;
      updateCancellation = new CancellationTokenSource();
      try {
        using (var client = new UpdateClient()) {
          if (availableUpdate == null) {
            updatePhase = "checkingUpdate"; RefreshUpdateMenu();
            availableUpdate = await client.Check(updateCancellation.Token);
            if (!closing) tray.ShowBalloonTip(5000, "ModelTide", availableUpdate == null ? Locale.T("upToDate") + " (v" + UpdateClient.CurrentVersion + ")" : Locale.T("updateAvailable") + " v" + availableUpdate.Version + "\n" + Locale.T("updateTrayHint"), Forms.ToolTipIcon.Info);
          } else {
            updatePhase = "downloadingUpdate"; downloadPercent = 0; RefreshUpdateMenu();
            string cache = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "ModelTide", "updates", availableUpdate.Version);
            var downloaded = await client.Download(availableUpdate, cache, new Progress<int>(percent => { downloadPercent = percent; RefreshUpdateMenu(); }), updateCancellation.Token);
            var health = await Entry.Rpc("health", null);
            updatePhase = "installingUpdate"; RefreshUpdateMenu();
            tray.ShowBalloonTip(4000, "ModelTide", Locale.T("installingUpdate"), Forms.ToolTipIcon.Info);
            var plan = new InstallPlan { Installer = downloaded.Installer, Sha256 = downloaded.Sha256, Directory = Entry.Root, Identity = Entry.Pipe, Language = Locale.Language, Version = availableUpdate.Version, CollectorPid = Convert.ToInt32(health["pid"]) };
            using (var helper = UpdateInstaller.Launch(plan)) await Task.Run(() => helper.WaitForExit());
          }
        }
      } catch (OperationCanceledException) {
        if (!closing) tray.ShowBalloonTip(4000, "ModelTide", Locale.T(updateCancellation.IsCancellationRequested ? "updateCancelled" : "updateTimedOut"), Forms.ToolTipIcon.Info);
      } catch (Exception e) {
        if (!closing) tray.ShowBalloonTip(6000, "ModelTide", Locale.T("updateFailed") + "\n" + e.Message, Forms.ToolTipIcon.Warning);
      } finally {
        updateCancellation.Dispose(); updateCancellation = null; updatePhase = null; RefreshUpdateMenu();
      }
    }
    private async Task Setting(object value) {
      try { await Entry.Rpc("settings", value); await Update(); }
      catch (Exception e) { tray.ShowBalloonTip(4000, "ModelTide", e.Message, Forms.ToolTipIcon.Warning); }
    }
    private async Task RefreshUsage() {
      if (face.Refreshing) return;
      face.Refreshing = true;
      try { await Entry.Rpc("refresh", null); await Update(); }
      catch (Exception e) { face.Refreshing = false; face.Error(e.Message); }
    }
    private void StartCollector() {
      try {
        string script = Path.Combine(Entry.Root, "resources", "collector.cjs");
        if (!File.Exists(script)) script = Path.GetFullPath(Path.Combine(Entry.Root, "..", "dist", "collector.cjs"));
        string bundledNode = Path.Combine(Entry.Root, "resources", "node.exe");
        string node = Environment.GetEnvironmentVariable("MODELTIDE_NODE_PATH") ?? (File.Exists(bundledNode) ? bundledNode : "node");
        var info = new ProcessStartInfo(node, "--max-old-space-size=64 --max-semi-space-size=4 \"" + script + "\" --owner-pid=" + Process.GetCurrentProcess().Id) { UseShellExecute = false, CreateNoWindow = true, WorkingDirectory = Entry.Root };
        info.EnvironmentVariables["MODELTIDE_WIDGET_EXE"] = System.Reflection.Assembly.GetExecutingAssembly().Location;
        collector = Process.Start(info);
      } catch (Exception e) { face.Error(Locale.T("nodeRequired") + ": " + e.Message); }
    }
    private async Task Update() {
      if (querying || closing) return; querying = true;
      try {
        var result = await Entry.Rpc("snapshot", new { snapshotKey = snapshotKey });
        if (closing) return;
        if (result["usage"] != null) lastUsage = (Dictionary<string, object>)result["usage"];
        snapshotKey = Convert.ToString(result["snapshotKey"]);
        var usage = lastUsage;
        var coverage = (Dictionary<string, object>)usage["coverage"];
        var summary = usage["summary"] as Dictionary<string, object>;
        var settings = (Dictionary<string, object>)result["settings"];
        string language = settings.ContainsKey("language") && Convert.ToString(settings["language"]) == "en" ? "en" : "zh-CN";
        bool themeChanged = Theme.Set(settings.ContainsKey("theme") ? Convert.ToString(settings["theme"]) : null);
        if (language != Locale.Language || themeChanged) { Locale.Language = language; Title = Locale.T("miniTitle"); SetupTray(); face.InvalidateVisual(); }
        refreshMinutes = settings.ContainsKey("refreshIntervalMinutes") ? Convert.ToInt32(settings["refreshIntervalMinutes"]) : 30;
        foreach (var interval in intervalItems) interval.Value.Checked = interval.Key == refreshMinutes;
        foreach (var theme in themeItems) theme.Value.Checked = theme.Key == Theme.Id;
        foreach (var zone in zoneItems) zone.Value.Checked = zone.Key == Convert.ToString(settings["timezone"]);
        if (settings.ContainsKey("followCodex")) followItem.Checked = Convert.ToBoolean(settings["followCodex"]);
        if (!watcherChecked) {
          watcherChecked = true;
          if (followItem.Checked || Convert.ToBoolean(settings["launchAtLogin"])) {
            try { using (Mutex.OpenExisting("Local\\" + Entry.Pipe + "-watcher")) {} }
            catch (WaitHandleCannotBeOpenedException) {
              Process.Start(new ProcessStartInfo(Path.Combine(Entry.Root, "ModelTide-Watcher.exe")) { UseShellExecute = false, CreateNoWindow = true });
            }
          }
        }
        startupItem.Checked = Convert.ToBoolean(settings["launchAtLogin"]);
        if (settings.ContainsKey("alwaysOnTop")) { topItem.Checked = Convert.ToBoolean(settings["alwaysOnTop"]); Topmost = topItem.Checked; }
        onlyInCodex = !settings.ContainsKey("onlyInCodex") || Convert.ToBoolean(settings["onlyInCodex"]); codexOnlyItem.Checked = onlyInCodex;
        string tooltip = summary == null ? Locale.T("noUsage") : Convert.ToDouble(summary["total"]).ToString("N0", CultureInfo.InvariantCulture) + " Tokens";
        tooltip += "\n" + Locale.T("timezone") + ": " + settings["timezone"] + "\n" + coverage["message"] + "\n" + Locale.T("clickHint");
        face.Refreshing = Convert.ToBoolean(result["refreshing"]);
        if (result["usage"] != null) face.SetUsage(summary, (System.Collections.IEnumerable)usage["buckets"], Convert.ToString(coverage["state"]) == "indexing");
        face.Error(result.ContainsKey("error") ? Convert.ToString(result["error"]) : null);
        face.Help = tooltip;
        Follow();
        long seq = Convert.ToInt64(result["commandSequence"]);
        if (seq != commandSequence) {
          commandSequence = seq;
          switch (Convert.ToString(result["command"])) { case "open": OpenDetail(); break; case "reset": Dock(); break; case "quit": Close(); break; }
        }
      } catch (Exception e) { face.Refreshing = false; face.Error(Locale.T("connecting") + ": " + e.Message); }
      finally { querying = false; }
    }
    private void OpenDetail() { OpenDetail(false); }
    private void OpenDetail(bool settings) {
      if (closing || updatePhase == "installingUpdate" || UpdateInstaller.IsUpdating(Entry.Pipe)) return;
      if (detail != null) { try { if (!detail.HasExited) { Native.SetForegroundWindow(detail.MainWindowHandle); return; } } catch {} }
      try {
        string exe = Path.Combine(Entry.Root, "ModelTide-Details.exe");
        string prefix = "";
        if (!File.Exists(exe)) { exe = Path.GetFullPath(Path.Combine(Entry.Root, "..", "node_modules", "electron", "dist", "electron.exe")); prefix = "\"" + Path.GetFullPath(Path.Combine(Entry.Root, "..")) + "\" "; }
        var info = new ProcessStartInfo(exe, prefix + (settings ? "--settings " : "") + "--center-x=" + centerX + " --top-y=" + topY + " --widget-owner=" + Process.GetCurrentProcess().Id) { UseShellExecute = false, CreateNoWindow = true, WorkingDirectory = Entry.Root };
        info.EnvironmentVariables["MODELTIDE_WIDGET_EXE"] = System.Reflection.Assembly.GetExecutingAssembly().Location;
        info.EnvironmentVariables.Remove("ELECTRON_RUN_AS_NODE");
        detail = Process.Start(info); detail.EnableRaisingEvents = true;
        detail.Exited += (s, e) => { if (!closing) Dispatcher.BeginInvoke(new Action(() => { detail = null; Follow(); })); };
        Hide();
      } catch (Exception e) { face.Error(Locale.T("detailFailed") + ": " + e.Message); Show(); }
    }
    private void Follow() {
      if (!closing && (updateSignal.WaitOne(0) || codexStopped.WaitOne(0))) { Close(); return; }
      if (closing) return;
      if (detail != null) { try { if (!detail.HasExited) { if (IsVisible) Hide(); return; } } catch {} detail = null; }
      if (standalone) { Dock(); if (!IsVisible) Show(); if (!Native.IsWindowVisible(hwnd)) Native.ShowWindow(hwnd, 4); return; }
      if (target != IntPtr.Zero && !Native.IsWindow(target)) target = IntPtr.Zero;
      if (DateTime.UtcNow >= searchAfter) {
        IntPtr front = Native.GetForegroundWindow();
        if (IsCodex(front)) target = front;
        else if (target == IntPtr.Zero) Native.EnumWindows((h, p) => { if (IsCodex(h)) { target = h; return false; } return true; }, IntPtr.Zero);
        searchAfter = DateTime.UtcNow.AddSeconds(2);
      }
      var foreground = Native.GetForegroundWindow();
      bool usable = target != IntPtr.Zero && Native.IsWindowVisible(target) && !Native.IsIconic(target);
      if (!Native.ShouldShowWidget(onlyInCodex, usable, foreground == target || foreground == hwnd)) { if (IsVisible) Hide(); return; }
      Dock();
      if (!IsVisible) Show(); if (!Native.IsWindowVisible(hwnd)) Native.ShowWindow(hwnd, 4);
    }
    private void Dock() {
      // Work in physical pixels so a monitor to the left of the primary can have a negative origin.
      bool followTarget = target != IntPtr.Zero && Native.IsWindowVisible(target) && !Native.IsIconic(target);
      IntPtr anchor = followTarget ? target : hwnd;
      var monitor = new Native.MONITORINFO { cbSize = Marshal.SizeOf(typeof(Native.MONITORINFO)) };
      if (!Native.GetMonitorInfo(Native.MonitorFromWindow(anchor, 2), ref monitor)) return;
      centerX = (monitor.rcWork.left + monitor.rcWork.right) / 2;
      topY = monitor.rcWork.top;
      double dpi = Native.GetDpiForWindow(anchor) / 96.0;
      int w = (int)Math.Round(Face.PanelWidth * dpi), h = (int)Math.Round(Face.PanelHeight * dpi);
      int x = centerX - w / 2;
      Native.RECT r;
      if (Native.GetWindowRect(hwnd, out r) && r.left == x && r.top == topY && r.right == x + w && r.bottom == topY + h) return;
      Native.SetWindowPos(hwnd, IntPtr.Zero, x, topY, w, h, 0x0014);
      if (face.IsOpen) Native.Glass(hwnd, true);
    }
    private static bool IsCodex(IntPtr window) {
      if (window == IntPtr.Zero || !Native.IsWindowVisible(window)) return false;
      uint pid; Native.GetWindowThreadProcessId(window, out pid);
      IntPtr process = Native.OpenProcess(0x1000, false, pid); if (process == IntPtr.Zero) return false;
      try {
        var path = new StringBuilder(1024); int length = path.Capacity;
        if (!Native.QueryFullProcessImageName(process, 0, path, ref length)) return false;
        string p = path.ToString();
        return p.IndexOf("\\OpenAI.Codex_", StringComparison.OrdinalIgnoreCase) >= 0 && (p.EndsWith("\\app\\ChatGPT.exe", StringComparison.OrdinalIgnoreCase) || p.EndsWith("\\app\\Codex.exe", StringComparison.OrdinalIgnoreCase));
      } finally { Native.CloseHandle(process); }
    }
  }
  public static partial class Native {
    public static bool ShouldShowWidget(bool onlyInCodex, bool codexUsable, bool codexOrWidgetActive) { return !onlyInCodex || (codexUsable && codexOrWidgetActive); }
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int left, top, right, bottom; }
    [StructLayout(LayoutKind.Sequential)] public struct MONITORINFO { public int cbSize; public RECT rcMonitor, rcWork; public uint dwFlags; }
    public delegate bool EnumProc(IntPtr hwnd, IntPtr param);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr param);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int command);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] public static extern IntPtr MonitorFromWindow(IntPtr hwnd, uint flags);
    [DllImport("user32.dll", CharSet=CharSet.Auto)] public static extern bool GetMonitorInfo(IntPtr h, ref MONITORINFO info);
    [DllImport("kernel32.dll")] public static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
    [DllImport("kernel32.dll", CharSet=CharSet.Unicode)] public static extern bool QueryFullProcessImageName(IntPtr h, int flags, StringBuilder path, ref int size);
    [DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr h);
  }
}
