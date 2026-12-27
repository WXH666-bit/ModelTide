# ModelTide 开发指南

## 工作约定

- 默认在当前分支工作。除非用户明确要求，不创建或切换分支、工作树。先看 `git status` 和相关差异，只提交本次改动，保留用户已有工作。
- 在目标和授权范围内自主推进。遇到普通技术问题，先定位原因并尝试可行方案。重大方向选择、不可逆操作、明显超出预期的资源开销或缺少必要信息时，再请用户决定。
- 界面优先使用布局表达含义，避免额外标签和说明。备份、快照、校验、兜底逻辑和抽象要对应明确需求、已观察到的问题或具体的数据损失风险。
- 正式测试放在 `tests/`，Rust 模块测试沿用 `tests/unit/` 的约定。临时脚本、测试数据、日志和截图放在 `tests/tmp/`，不提交。工具产物沿用 `target/`、`dist/`、`release/`。

## 代码入口

| 需要修改的功能 | 从这里开始 |
| --- | --- |
| Windows 顶部挂件、命中区域和托盘 | `rust/main.rs`、`rust/widget.rs`、`rust/face.rs`、`rust/menu.rs` |
| 详情窗口、设置和页面切换 | `rust/details.rs`、`rust/window.rs`、`src/ui/bridge.ts`、`src/ui/index.tsx`、`src/ui/panel.tsx` |
| 日志解析、SQLite 索引、时间分桶和刷新 | `rust/parser.rs`、`rust/store.rs`、`rust/query.rs`、`rust/service.rs`、`src/ui/useUsage.ts` |
| 启动侦测、跟随 Codex 和更新 | `rust/watcher.rs`、`rust/platform.rs`、`rust/update.rs`、`scripts/installer.nsi` |
| 本地通信和 MCP | `rust/ipc.rs`、`rust/mcp.rs`、`src/types.ts` |
| 中英文案和三种主题 | `src/localization.json`、`src/themes.json`、`src/ui/theme.css` |

挂件和统计服务共用 Rust 主进程。详情和设置按需启动 WebView2。修改窗口生命周期时区分首次打开、收起后 30 秒内重开、超时退出和挂件退出。检查隐藏时是否暂停轮询，以及重开时的页面、焦点和置顶状态。

## 数据与环境

- 原始日志和用户数据只读。不要用真实的 Codex 目录、个人安装目录、设置或索引做可写测试。优先复用现有隔离环境和合成数据，只重置影响结果的可变状态。
- 手动验证时，在测试进程中将 `MODELTIDE_DATA_DIR` 和 `MODELTIDE_CODEX_DIR` 分别指向 `tests/tmp/` 下不同的绝对路径，设置 `MODELTIDE_TEST_STANDALONE=1`。启动项和跟随行为沿用 `tests/native.mjs` 的模拟进程和测试注册表。普通安装会写入当前用户的注册表和快捷方式。
- 不为重试复制整个项目、数据集或依赖。确需隔离时只复制必要文件并说明原因。保留 Cargo 默认的项目内编译缓存。清理前核对路径和归属，只清理本次创建且不再需要的文件。

## 构建与验证

在 Windows x64 项目根目录使用 PowerShell。开发依赖 Rust stable MSVC、Visual Studio C++ 生成工具、Windows SDK 和 Node.js 24+。界面测试需要 WebView2 和 Edge，生成安装器需要 NSIS 3。依赖缺失或锁文件变化时运行 `npm ci`。

| 目的 | 命令 |
| --- | --- |
| Rust 格式、编译和前端类型 | `cargo fmt --all -- --check`、`cargo check --release --locked --bins`、`npm run typecheck` |
| Rust 和 TypeScript 测试 | `npm test` |
| 生成本地运行目录 | `npm run build` 输出到 `dist/` |
| 详情、设置、范围切换和 MCP | 构建后按影响范围运行 `npm run test:range-refresh`、`npm run test:ui` |
| 生成分发目录和插件 | `npm run package` 输出到 `release/win-unpacked/` 和 `release/modeltide-plugin/` |
| 启动侦测和进程退出 | 打包后运行 `npm run test:native` |
| 生成单文件安装器 | 打包后运行 `npm run installer`。可用 `MODELTIDE_MAKENSIS` 指定编译器 |

- 按可独立验收的功能组织工作，先做轻量检查，再按逻辑差异、状态转换和数据风险补测。高成本 GUI、多进程和重启验证要有明确目的。已通过且不受改动影响的检查不重复，不为补充对照而回退已修复的代码。
- 用户指定的正式范围、基线、消融和随机种子要完整执行。探索性高成本验证尽量合批，默认最多三轮，正式运行另计。连续两次修正后仍失败时重新评估原因，先做轻量诊断。有明确新证据且轻量验证通过时才在预算内继续。出现异常耗时、不收敛或缺乏有效方向时暂停相关运行，继续独立工作并报告影响。
- 在 `tests/VALIDATION.md` 简记有交付价值的验证范围、结果、必要失败信息和未覆盖边界。正式实验保留复现所需的版本、数据、配置、种子和指标。跨会话复用仍有效的结果，不归档整套运行目录或重复计算未变文件的哈希。未验证项不能标为通过。

## 推送与交付

- 普通分支推送触发 `.github/workflows/windows-build.yml`。按提交 SHA 确认构建和测试结果，在 `ModelTide-Windows-x64` 产物中查找安装器和 `SHA256SUMS.txt`。
- 仅在用户要求发布时推送版本标签。工作流从 `v主版本.次版本.补丁版本` 标签同步版本，测试成功后发布 GitHub Release。已发布版本的覆盖需要单独明确授权。
- 本地安装器位于 `release/ModelTide-<版本>-Setup-x64.exe`。交付安装器、运行安装和关闭后台是独立操作。仅关闭后台时保留用户的跟随启动、登录启动和统计设置，并确认对应安装目录的进程已退出。
