# ModelTide

[简体中文](#简体中文) · [English](#english) · [MIT License](LICENSE)

<a id="简体中文"></a>

## 简体中文

![ModelTide logo](src/ui/assets/logo.png)

本机 Codex 用量挂件。Logo 根据用户提供的 Codex 龙娘参考图制作，采用银白、淡紫与深紫配色的托腮龙娘与浪花；数据全部保存在本机。

Logo 原图为 `src/ui/assets/logo-source.png`，轻量显示版本为 `logo.png`，Windows 多尺寸图标为 `modeltide.ico`（16–256 px）。使用内置 image_gen 生成，完整提示词保存在同目录的 `logo-prompt.txt`。运行 `npm run icons` 可重新导出显示图与 ICO；`npm run package` 会将图标嵌入原生挂件和 WebView2 详情程序。

## 使用

需要 Windows 10/11 x64。详情窗口依赖 Microsoft Edge WebView2 Runtime。下载安装包 `ModelTide-<版本>-Setup-x64.exe` 后运行即可。挂件、统计、启动侦测和 MCP 均为 Rust 原生程序。安装向导提供“选择安装位置”，默认路径为 `%LOCALAPPDATA%/Programs/ModelTide`，也可选择其他磁盘中的目录。重装时默认带出已有安装位置，托盘更新继续使用当前目录。可从开始菜单启动。卸载时保留个人设置和统计索引。

源码工作目录、浏览器下载目录和程序安装目录彼此独立。若要将已安装的程序搬到其他磁盘，先退出并卸载旧程序，再在安装向导中选择新路径；用量数据和设置仍保存在 `%APPDATA%/ModelTide`。

也可使用完整的 `release/win-unpacked` 文件夹并运行其中的 `ModelTide.exe`。请保留整个文件夹。挂件常驻，点击详情或设置时才会启动 WebView2。按 Esc 或点击收起按钮后，详情窗口会隐藏并暂停轮询。30 秒内重新打开可直接复用窗口，超过 30 秒未打开，详情进程自动退出。首次整理流式读取本机日志，随后默认每 30 分钟读取新增内容并统一更新今天、近 7 天和近 30 天的缓存。托盘及详情设置可选择 5、15、30、60、120 分钟，或自定义 1–1440 分钟；修改自动保存。点击刷新可立即更新，切换范围直接读取缓存。跨自然日或更换统计时区会刷新。拖动详情面板标题可以移动详情窗口。手动覆盖安装或卸载前请关闭挂件，并临时关闭“跟随 Codex 启动”以释放侦测器文件。

挂件固定在 Codex 所在显示器工作区的顶部中央，收起时只显示一条细线。将鼠标移到细线或它正上方的屏幕边缘，即可展开半透明预览，查看今日总量、每小时用量趋势和输入输出。移开 220 毫秒后自动收起。点击刷新图标立即更新，点击齿轮直接进入设置，点击其余区域打开详情。右击挂件或托盘图标可打开菜单。旧版挂件的拖动位置不再参与定位。

详情窗口会按时间范围、实际日期、时区和模型保留已加载的结果。刷新或重试期间继续显示对应的上次结果，首次加载显示动画，查询完成后没有记录才显示「—」。

托盘和详情设置中的“仅在 Codex 中显示”默认开启：Codex 在前台时显示常驻挂件，最小化、关闭或切换到其他应用时隐藏。关闭此选项后，桌面和其他应用上也能显示；Codex 关闭或最小化时保留挂件最后的位置（若开启跟随启动，Codex 完全退出时会关闭挂件）。此开关立即生效并保存，和“跟随 Codex 启动”“窗口置顶”独立；详情面板仍可主动从托盘打开。

托盘包含展开面板、刷新、置顶、时区、跟随 Codex 启动、开机启动侦测程序、检查更新和退出。

“开机启动侦测程序”只添加当前用户启动项 ModelTideWatcher，登录 Windows 时仅运行独立的 Rust 侦测器，不直接打开挂件。“跟随 Codex 启动”独立控制自动启动：开启后，侦测器每 2 秒检查 Codex 进程，发现 Codex 后启动挂件及统计服务；关闭后不会自动启动挂件，仍可手动打开。只开启跟随时在本次登录中生效，要重启电脑后继续跟随，请同时开启两个选项。关闭跟随后，若开机启动仍开启则侦测器保持待命，否则退出。两个选项默认关闭，不需要管理员权限。重新安装和手动启动会按保存的偏好恢复启动项，并移除旧版直接启动挂件的启动项。

开启跟随时，Codex 完全退出后，挂件、详情和统计服务也退出，只保留侦测器；再次打开 Codex 时恢复。最小化或切换应用不会触发退出；多个 Codex 实例需要全部退出。手动退出挂件后，本次 Codex 会话不会立即重启它；下一次 Codex 打开时再启动。

托盘的“界面主题”或详情设置可切换 **深色、浅色、龙娘淡紫**。深色贴合 Codex 深色界面；浅色使用白底深色文字；龙娘淡紫保留原有配色，也是旧设置的默认主题。选择后自动保存，同步更新挂件、菜单和详情，不增加后台进程。

支持今天、近 7 天、近 30 天、本月和自定义日期（单次最多 367 个自然日）；近 N 天包含今天。默认时区 America/Los_Angeles，可在设置中改为 Asia/Shanghai 等 IANA 时区。开机启动默认关闭。

**时区与语言：** 详情设置提供地区搜索和 27 个常用时区，包括北京时间（北京/上海，`Asia/Shanghai`）、香港、台北、东京、首尔、新加坡、曼谷、印度、尼泊尔、迪拜、伦敦、巴黎、柏林、莫斯科、纽约、芝加哥、丹佛、洛杉矶、温哥华、圣保罗、檀香山、悉尼、阿德莱德、珀斯、奥克兰、约翰内斯堡和 UTC，也可输入其他有效的 IANA 时区。托盘可以直接选择同一组地区。夏令时和半小时/45 分钟偏移按所选地区处理；当前时区显示在面板底部。

在详情设置或托盘的“界面语言”中选择“简体中文”或“English”，面板、挂件、托盘菜单和用量状态说明会随之切换。时区和语言独立保存，重启后保留；升级时不改变已有时区或启动设置。语言默认简体中文，统计默认仍为洛杉矶时区。

点击“统计时区”展开搜索列表，选中地区后立即保存、生效并收起，无需再点保存。自定义 IANA 时区也在同一个搜索框输入，然后点击匹配项。

### 托盘检查更新

右键挂件或托盘图标，选择“检查更新”。发现 GitHub 正式版后，菜单变为“下载并安装 v…”，点击后显示下载百分比，也可取消。安装包通过 SHA-256 校验后，应用会自动关闭详情窗口、挂件和启动侦测程序，在原目录更新，再重新启动；设置和用量索引保留。下载失败可以重试，不会运行未校验的安装包。

检查更新只在点击时访问本项目的 GitHub Release，不在后台定时联网，不上传用量或聊天内容，也不会自动安装预发布版或降级。应用版本显示在托盘菜单。首次从没有更新功能的旧版本升级，仍需安装一次包含此功能的版本。

## 插件与本地 MCP

插件目录在 `release/modeltide-plugin`，提供标准 plugin.json、mcp.json、skill 和 Codex 兼容清单。应用需要先运行，MCP 仅通过当前用户路径派生的 Windows 命名管道读取聚合结果，不开放 TCP 端口。

也可以直接连接安装目录里的 MCP 程序。自定义安装位置时请相应调整路径。旧版手动配置中指向 node.exe 和 mcp.cjs 的命令需要更新。

```powershell
codex mcp add modeltide -- "$env:LOCALAPPDATA\Programs\ModelTide\modeltide-mcp.exe"
```

可调用 `get_usage_summary`、`get_usage_breakdown`、`open_usage_widget`。查询参数：`range` 为 today/7d/30d/month/custom；自定义时提供 YYYY-MM-DD 格式的 start/end；可选 timezone、model。结果包含统计、模型明细、时间分桶、覆盖状态和更新时间。直接 MCP 配置也提供在 `release/mcp-config.json`。

也可安装项目提供的本地插件市场，插件自带 Windows x64 MCP 程序。

```powershell
codex plugin marketplace add "C:\path\to\ModelTide"
codex plugin add modeltide@modeltide-local
```

不要同时启用独立 MCP 配置和插件中的 MCP，以免工具重复。插件作为本地包提供，不自动提交到公共插件目录。

## 统计口径

- 数据源为 CODEX_HOME（未设置时 ~/.codex）下的 sessions 与 archived_sessions；只读日志，不读 auth.json，不存储聊天正文。
- 总量 = 输入 + 输出；缓存输入包含在输入中，推理输出包含在输出中。
- 累计计数取差值；重复通知、同一会话归档迁移不重复计入；forked_from_id 标记的历史前缀不计入子会话。
- 首条累计数据缺失前缀、计数重置、未知模型等情况标为部分数据。缺失值显示破折号；图表空缺表示无记录，不能解释为零。
- 统计仅覆盖保存于本机的记录。它不是账单、套餐余额，也无法恢复已删除或其他设备上的历史。索引保留已观察到的用量，即使原日志之后删除。
- 一次用量增量归到日志事件时间及最近的模型上下文；日志未提供更细粒度时间时无法还原增量内部跨日的消费。

## 开发与验证

运行 `npm run build` 后可通过 `npm start` 启动。主程序和安装包使用 package.json 的版本。旧版 SQLite 索引与 settings.json 可直接沿用，原日志已删除的历史记录仍会保留。旧版 TypeScript 统计代码仅作为 tests/legacy 中的兼容性测试基准。

```powershell
npm ci
npm run typecheck
npm test
npm run build
npm run test:ui
npm run test:range-refresh
npm run package
npm run test:native
npm run test:packaged
npm run installer
npm run test:update-install
npm run test:startup-install
```

挂件和统计线程共用一个 Rust 进程。Win32 分层窗口用 GDI+ 绘制，详情在独立 WebView2 进程中按需加载 React。索引器按 256 KiB 分块，SQLite 页缓存为 4 MiB。一次查询只遍历一次候选事件，按选定时区统计总量、模型和时间分桶。详见 tests/VALIDATION.md。

开发需要 Windows x64、Rust stable MSVC、Visual Studio C++ 生成工具、Windows SDK 和 Node.js 24+。安装包需要 NSIS 3，支持设置 MODELTIDE_MAKENSIS。测试使用系统 .NET Framework 编译器构建模拟 Codex 进程。重新打包前请退出该构建目录中正在运行的程序。

## GitHub Actions 构建

`.github/workflows/windows-build.yml` 在 push、pull request 或手动触发时运行：安装锁定依赖、类型检查、统计测试、构建 Windows 应用、UI/MCP 回归、生成 NSIS 安装包，并在隔离目录安装验证。安装后的测试将 PATH 清空，确认不依赖系统 Node。

在仓库 **Actions → Build Windows → 成功的运行 → Artifacts → ModelTide-Windows-x64** 下载开发构建。正式版本可直接从 [GitHub Releases](https://github.com/WXH666-bit/ModelTide/releases) 下载安装 EXE，无需先下载 Actions 压缩包。普通用户只需使用安装 EXE；插件用于聊天内查询。

### 按版本标签发布

将要发布的代码推送后，创建并推送版本标签即可：

```powershell
git tag v0.1.0
git push origin v0.1.0
```

以后使用新的版本号，例如 `v0.1.1`。构建期间会从标签同步应用、安装包和插件版本，不需要手动修改包版本；同步只发生在 CI 工作目录。支持 `v0.2.0-beta.1` 等预发布标签，对应 Release 会标记为预发布。

只有推送 `v` 开头的有效版本标签才会发布 Release；普通分支 push、PR 和手动构建仅生成 Actions 产物。发布任务必须等待所有构建和测试成功，并使用仓库自带的 `GITHUB_TOKEN`，无需另配个人令牌。EXE、插件 ZIP、SHA256SUMS.txt 和 README.md 全部上传到草稿后才正式发布，避免下载到不完整的一组文件。上传失败可重跑任务继续处理草稿；已发布版本不会被覆盖，请使用新标签。

用户索引与设置存放在 `%APPDATA%/ModelTide`。开发/隔离测试可设置 MODELTIDE_DATA_DIR 与 MODELTIDE_CODEX_DIR；测试文件全部位于 tests/tmp，不作为交付内容。程序没有网络上传和后台模型调用。

## 交付限制

Windows x64 本地应用，未做代码签名。首次扫描耗时取决于日志大小；扫描期间数据标为整理中。窗口跟随识别官方 Windows Codex 安装路径；非标准客户端仍能通过托盘打开独立面板。

自动测试使用隔离的模拟 Codex 进程。不同缩放比例下的多屏切换、系统重启后的自启动和真实 Codex 的窗口切换仍需人工验收。

## 许可证

ModelTide 的项目代码采用 [MIT 许可证](LICENSE)。你可以免费使用、修改、分发和商用，包括将代码用于闭源项目。请在代码副本或包含其重要部分的作品中保留原版权声明和许可声明。

应用和插件均附带许可证全文。第三方组件遵循各自的许可证。

---

<a id="english"></a>

## English

[Back to 简体中文](#简体中文)

ModelTide is a local Codex token-usage companion for Windows, with a silver-haired chibi dragon mascot, a lightweight native widget, and an on-demand detail panel. Usage data stays on your machine.

### Install and use

Download `ModelTide-<version>-Setup-x64.exe` from [GitHub Releases](https://github.com/WXH666-bit/ModelTide/releases). The application targets Windows 10/11 x64. The details panel requires the Microsoft Edge WebView2 Runtime. The Rust widget, usage engine, startup watcher and MCP server run natively. The **Choose Install Location** page lets you select a directory on another drive; the initial default is `%LOCALAPPDATA%/Programs/ModelTide`. Reinstalling defaults to the registered installation directory, and tray updates continue to use the current directory. A Start menu shortcut is added. Uninstalling preserves personal settings and the usage index.

The source workspace, browser download folder and installed application directory are independent. To relocate an existing installation, quit and uninstall the old application first, then choose the new path in the installer. Usage data and preferences stay in `%APPDATA%/ModelTide`.

You can also run `ModelTide.exe` from the complete `release/win-unpacked` directory. Keep that directory together: the launcher EXE alone is not a portable application. Before manually reinstalling or uninstalling, quit the widget and temporarily disable **Start with Codex** to release the watcher executable.

The native widget sits at the top center of the work area on the display containing Codex. Hover over the thin line to see today's usage, hourly trend, input and output. It retracts 220 ms after you leave. Click the refresh icon to update, the gear for settings, or the rest of the preview for details. Drag the details window by its title. Press Escape or click the collapse button to hide it and pause polling. Reopening within 30 seconds reuses the same WebView2 window. After 30 seconds of inactivity while hidden, the details process exits. Positions saved by older widgets no longer affect the top bar.

The detail window keeps the previous result for each cached range, date, time zone and model during refreshes and retries. A new selection shows a loading animation until its first result arrives. An empty result displays a dash.

**Show only in Codex**, available in the tray and panel settings, is on by default. The widget hides when Codex is minimized, closed, or another app becomes active. Turn it off to also show the widget on the desktop and over other apps; it retains its last position while Codex is minimized or closed. Changes apply immediately and persist independently of **Start with Codex** and **Always on top**. Details can still be opened explicitly from the tray.

Right-click the widget or its tray icon to open the usage panel, refresh, change always-on-top, choose a time zone or language, configure startup, or quit. Usage refreshes every 30 minutes by default; choose 5, 15, 30, 60 or 120 minutes, or a custom whole number from 1 to 1440, in the tray or panel settings. Changes save automatically. A single refresh updates the today, 7-day and 30-day caches together. Switching ranges reads cached results; Refresh updates immediately. A new local day or a statistics time-zone change also triggers a refresh.

**Start watcher at sign-in** registers only the lightweight `ModelTideWatcher` in the current user's sign-in entries. It runs independently of the widget and its WebView2 details window. **Start with Codex** independently controls automatic startup: when enabled, the watcher checks Codex processes every two seconds and starts the widget and collector when Codex is present. When disabled, the widget can still be opened manually. Following without sign-in startup applies only to the current Windows session; enable both to keep following after a reboot. Turning off following keeps the watcher idle if sign-in startup remains enabled, otherwise it exits. Both options are off by default and require no administrator access. Reinstalling or manually launching restores sign-in entries from saved preferences and removes the legacy entry that directly launched the widget.

While following is enabled, closing all Codex instances exits the widget, details and collector, leaving only the watcher. Opening Codex again restarts them. Minimizing Codex or switching apps does not shut them down. Manually quitting the widget does not immediately relaunch it in the same Codex session; the next Codex launch can start it again.

### Themes

Choose **Dark**, **Light** or **Dragon violet** in the tray’s **Theme** submenu or the panel settings. Dark blends with Codex’s dark appearance; Light uses a white surface and dark text; Dragon violet keeps the original mascot palette and remains the default for existing preferences. Selection saves immediately and updates the widget, menus and details. No additional background process is needed.

### Time zones and languages

Choose **Settings → Statistics time zone** or the tray time-zone menu. The panel supports searching 27 common regions: Beijing/Shanghai (`Asia/Shanghai`), Hong Kong, Taipei, Tokyo, Seoul, Singapore, Bangkok, New Delhi, Kathmandu, Dubai, London, Paris, Berlin, Moscow, New York, Chicago, Denver, Los Angeles, Vancouver, São Paulo, Honolulu, Sydney, Adelaide, Perth, Auckland, Johannesburg, and UTC. Other valid IANA time zones can be entered manually.

The selected region controls calendar-day boundaries and daylight saving time, including half-hour and 45-minute offsets. The current zone is visible in the panel footer. Changing it does not modify source logs.

Choose **Language → 简体中文 / English** in the panel or tray. The panel, native widget, tray menus, and usage status messages follow the selected language. Language and time zone persist independently across restarts. Existing time-zone and startup preferences are retained on upgrade. Defaults remain Simplified Chinese and `America/Los_Angeles`.

Click **Statistics time zone** to open the searchable list. Selecting a region saves and applies it immediately, then closes the list. To use a custom IANA time zone, type it in the same search field and select the matching entry. No separate Save button is needed.

### Check for updates from the tray

Right-click the widget or tray icon and choose **Check for updates**. When a newer stable GitHub release is available, choose **Download and install v…**. The menu shows download progress and offers cancellation. After SHA-256 verification, ModelTide closes its details window, widget and startup watcher, updates in the same directory, then restarts. Preferences and the usage index are retained. Failed downloads can be retried; unverified installers are never launched.

Checks contact this project's GitHub Release only when requested. There is no periodic background check, no usage/chat upload, no automatic prerelease installation and no downgrade. The tray menu displays the current application version. Older builds without the updater need a one-time manual upgrade to a build that includes it.

### Usage accounting

- Ranges: today, last 7 days, last 30 days, this month, and custom dates (up to 367 calendar days). Rolling ranges include today.
- Sources: `sessions` and `archived_sessions` under `CODEX_HOME`, or `~/.codex` if unset. Logs are read-only; authentication files are not read and chat bodies are not stored.
- Total tokens = input + output. Cached input is included in input; reasoning output is included in output. Neither is added twice.
- Repeated cumulative notifications and archived copies are deduplicated. Recognized fork prefixes are excluded from child-session consumption. Counter resets, missing prefixes, and unknown attribution are marked as partial data.
- Missing data appears as a dash or a chart gap, not zero. Each usage increment belongs to its recorded event timestamp and current model context; finer timing cannot be reconstructed from aggregate records.
- Statistics cover locally retained records only. They are not a bill, plan balance, or cross-device total. The index retains observed usage even if source logs are later removed.

Initial indexing streams historical logs; later scans read appended content at the configured interval (30 minutes by default). Today uses local hourly buckets; other ranges use daily buckets. Filters, model totals, and trend totals share the same accounting.

### Local plugin and MCP

The optional `modeltide-plugin.zip` contains standard manifests, a skill, and a bundled MCP server. Start the widget first. MCP communicates with the local service through a Windows named pipe, with no TCP listener.

For an installed application, point MCP to the native binary. Adjust the path for a custom installation. Replace any old manual Node command with this command.

```powershell
codex mcp add modeltide -- "$env:LOCALAPPDATA\Programs\ModelTide\modeltide-mcp.exe"
```

Tools: `get_usage_summary`, `get_usage_breakdown`, and `open_usage_widget`. Query arguments include `range` (`today/7d/30d/month/custom`), optional IANA `timezone` and `model`, and `start/end` in YYYY-MM-DD form for custom ranges. Responses include totals, groups, coverage, and last-update information.

Alternatively, after building the project, register its local marketplace:

```powershell
codex plugin marketplace add "C:\path\to\ModelTide"
codex plugin add modeltide@modeltide-local
```

The marketplace plugin includes the Windows x64 MCP executable. Do not enable both connections simultaneously, or tools will appear twice. The plugin is distributed locally and is not automatically submitted to the public plugin directory.

### Development and validation

Use `npm start` after `npm run build`. The executable resources and installer use the package.json version. Existing settings and SQLite indexes, including records for deleted source logs, are retained. The previous TypeScript engine lives in tests/legacy for compatibility tests only.

Development requires Windows x64, stable MSVC Rust, Visual Studio C++ Build Tools, Windows SDK, and Node.js 24+. The lifecycle tests compile a synthetic Codex process with the system .NET Framework compiler. NSIS 3 (or `MODELTIDE_MAKENSIS`) is required for the installer.

```powershell
npm ci
npm run typecheck
npm test
npm run build
npm run test:ui
npm run test:range-refresh
npm run package
npm run test:native
npm run test:packaged
npm run installer
npm run test:update-install
npm run test:startup-install
```

`npm run test:native` exercises startup, shutdown, multiple instances, rapid restart and update coordination using an isolated synthetic Codex process; it does not close the real Codex app. Quit running release executables before rebuilding them.

The Win32/GDI+ widget and usage worker share a Rust process. WebView2 loads the React panel on demand. The worker reads logs in 256 KiB chunks and keeps a 4 MiB SQLite page cache. Each query groups its indexed events in one pass. Validation notes are in `tests/VALIDATION.md`.

Data lives in `%APPDATA%/ModelTide`. For isolated tests, use `MODELTIDE_DATA_DIR` and `MODELTIDE_CODEX_DIR`. Temporary files belong in `tests/tmp/` and are excluded from Git and distributions. There are no network uploads or background model calls.

Logo assets: `src/ui/assets/logo-source.png` is the generated original, `logo.png` is the lightweight display export, and `modeltide.ico` contains 16–256 px Windows icons. The logo was created with image_gen using the supplied character reference; its prompt is in `logo-prompt.txt`. Run `npm run icons` to regenerate size/format exports.

### CI builds and releases

`.github/workflows/windows-build.yml` runs on pushes, pull requests, and manual dispatch. It checks types and accounting, builds the Windows app, tests UI/MCP, generates an installer, and installs it in an isolated directory. Packaged-app tests clear PATH to verify that system Node is not required.

Development builds are downloadable from **Actions → Build Windows → a successful run → Artifacts → ModelTide-Windows-x64**. Versioned releases offer direct EXE downloads plus the plugin ZIP, SHA-256 checksums, and this bilingual README.

After pushing the desired source changes, publish a new version by creating and pushing an unused tag:

```powershell
git tag v0.1.1
git push origin v0.1.1
```

CI synchronizes application, installer, and plugin versions from the tag in its own checkout. Tags such as `v0.2.0-beta.1` produce prereleases. Only valid version-tag pushes publish releases; ordinary branch pushes, PRs, and manual builds produce artifacts only.

Publishing waits for all build and test jobs to pass. All files are uploaded to a draft before publication. Failed uploads can be retried against that draft; published releases are never overwritten. The repository's built-in `GITHUB_TOKEN` is used, with no personal token required.

### Limitations and license

The Windows x64 application is unsigned. Initial indexing time depends on log size and is shown as in progress. Window tracking recognizes the official Windows Codex installation; other clients can still use the standalone detail panel from the tray.

Mixed-DPI monitor transitions, sign-in startup after a reboot and transitions in the real Codex window still require manual acceptance testing.

ModelTide's code is available under the [MIT License](LICENSE). You may use, modify, and distribute it for free, including in commercial and closed-source projects. Keep the original copyright and permission notices in copies or substantial portions of the code.

The app and plugin both include the full license. Third-party components retain their respective licenses.
