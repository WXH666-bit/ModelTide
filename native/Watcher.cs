using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Threading;
using System.Web.Script.Serialization;
using Microsoft.Win32;
class Watcher {
  [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
  [DllImport("kernel32.dll", CharSet=CharSet.Unicode)] static extern bool QueryFullProcessImageName(IntPtr h, int flags, StringBuilder path, ref int length);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
  static bool WidgetRunning(string id) {
    try { using (Mutex.OpenExisting("Local\\" + id)) return true; }
    catch (WaitHandleCannotBeOpenedException) { return false; }
  }
  static bool HasCodex() {
    // A hidden/minimized window is still a live session. Inspect executable paths,
    // including all instances, instead of using foreground or visible windows.
    string testExe = Environment.GetEnvironmentVariable("MODELTIDE_TEST_STANDALONE") == "1" &&
      !String.IsNullOrEmpty(Environment.GetEnvironmentVariable("MODELTIDE_DATA_DIR"))
      ? Environment.GetEnvironmentVariable("MODELTIDE_TEST_CODEX_EXE") : null;
    string[] names = String.IsNullOrEmpty(testExe) ? new[] { "Codex", "ChatGPT" } : new[] { Path.GetFileNameWithoutExtension(testExe) };
    bool found = false;
    foreach (string name in names) foreach (Process candidate in Process.GetProcessesByName(name)) {
      using (candidate) {
        IntPtr process = OpenProcess(0x1000, false, (uint)candidate.Id);
        if (process == IntPtr.Zero) continue;
        try {
          var path = new StringBuilder(1024); int size = path.Capacity;
          if (QueryFullProcessImageName(process, 0, path, ref size)) {
            string exe = path.ToString();
            found |= !String.IsNullOrEmpty(testExe) ? String.Equals(exe, testExe, StringComparison.OrdinalIgnoreCase) :
              exe.IndexOf("\\OpenAI.Codex_", StringComparison.OrdinalIgnoreCase) >= 0 &&
              (exe.EndsWith("\\app\\ChatGPT.exe", StringComparison.OrdinalIgnoreCase) || exe.EndsWith("\\app\\Codex.exe", StringComparison.OrdinalIgnoreCase));
          }
        } finally { CloseHandle(process); }
      }
    }
    return found;
  }
  static bool Enabled(Dictionary<string, object> cfg, string key) {
    return cfg != null && cfg.ContainsKey(key) && Convert.ToBoolean(cfg[key]);
  }
  static void SyncStartup(string data, string root, string id) {
    var file = Path.Combine(data, "settings.json");
    var cfg = File.Exists(file) ? new JavaScriptSerializer().Deserialize<Dictionary<string, object>>(File.ReadAllText(file)) : null;
    // Isolated tests must never change the real user's sign-in entries.
    bool isolated = !String.IsNullOrEmpty(Environment.GetEnvironmentVariable("MODELTIDE_DATA_DIR"));
    if (isolated && (Environment.GetEnvironmentVariable("MODELTIDE_TEST_STANDALONE") != "1" || Environment.GetEnvironmentVariable("MODELTIDE_TEST_STARTUP_REGISTRY") != "1")) return;
    string key = isolated ? "Software\\ModelTide\\Tests\\" + id : "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    using (var run = Registry.CurrentUser.CreateSubKey(key)) {
      if (Enabled(cfg, "launchAtLogin")) run.SetValue("ModelTideWatcher", "\"" + Path.Combine(root, "ModelTide-Watcher.exe") + "\"", RegistryValueKind.String);
      else run.DeleteValue("ModelTideWatcher", false);
      // Migrate the old entry which directly launched the widget at sign-in.
      run.DeleteValue("ModelTide", false);
    }
  }
  [STAThread] static int Main(string[] args) {
    string root = AppDomain.CurrentDomain.BaseDirectory;
    string data = Environment.GetEnvironmentVariable("MODELTIDE_DATA_DIR") ?? Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "ModelTide");
    string identity = Environment.GetEnvironmentVariable("MODELTIDE_DATA_DIR") ?? Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), id;
    using (var sha = SHA256.Create()) id = "modeltide-" + BitConverter.ToString(sha.ComputeHash(Encoding.UTF8.GetBytes(identity))).Replace("-", "").ToLowerInvariant().Substring(0, 16);
    if (Array.IndexOf(args, "--sync-startup") >= 0) {
      try { SyncStartup(data, root, id); return 0; }
      catch (Exception e) { Console.Error.WriteLine(e.Message); return 1; }
    }
    bool fresh;
    using (var mutex = new Mutex(true, "Local\\" + id + "-watcher", out fresh)) {
      if (!fresh) return 0;
      using (var updating = new EventWaitHandle(false, EventResetMode.ManualReset, "Local\\" + id + "-updating")) {
      using (var stopped = new EventWaitHandle(false, EventResetMode.ManualReset, "Local\\" + id + "-codex-stopped")) {
      bool hadCodex = false, pendingStart = false;
      while (true) {
        if (updating.WaitOne(0)) return 0;
        // Settings can briefly be incomplete while the collector saves a tray change.
        try {
          var cfg = new JavaScriptSerializer().Deserialize<Dictionary<string, object>>(File.ReadAllText(Path.Combine(data, "settings.json")));
          if (!Enabled(cfg, "followCodex")) {
            stopped.Reset(); hadCodex = false; pendingStart = false;
            if (!Enabled(cfg, "launchAtLogin")) return 0;
            if (updating.WaitOne(2000)) return 0;
            continue; // Sign-in alone never starts the widget or scans Codex processes.
          }
        }
        catch (IOException) { Thread.Sleep(2000); continue; }
        catch (ArgumentException) { Thread.Sleep(2000); continue; }
        bool codex = HasCodex();
        if (!codex) { stopped.Set(); pendingStart = false; }
        else {
          if (!hadCodex) pendingStart = true;
          // Do not clear a shutdown already in progress until the previous owner
          // has released its mutex (after its collector has exited).
          if (pendingStart && (!stopped.WaitOne(0) || !WidgetRunning(id))) {
            stopped.Reset();
            if (!WidgetRunning(id)) {
              try { using (Process.Start(new ProcessStartInfo(Path.Combine(root, "ModelTide.exe"), "--watcher") { UseShellExecute = false, CreateNoWindow = true })) {} }
              catch { if (updating.WaitOne(2000)) return 0; continue; }
            }
            pendingStart = false;
          }
        }
        hadCodex = codex;
        if (updating.WaitOne(2000)) return 0;
      }
      }
      }
    }
  }
}
