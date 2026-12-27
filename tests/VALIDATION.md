# Validation

## Widget stacking on startup (local changes on d30887d)

- Windows 11 25H2 at 150% scaling. In a background Win32 probe, `SetWindowPos(HWND_TOPMOST)` returned success twice while the window remained behind the foreground app without `WS_EX_TOPMOST`. Creating a window with the style in the same probe placed it above the foreground app.
- The isolated release watcher launched the updated widget with a synthetic Codex process. The widget was topmost and received the screen-edge hit on first observation and again after hiding and reshowing it. Disabling always-on-top removed the style. Foreground focus stayed unchanged.
- Formatting, all three widget tests and the release build passed. The new test checks both preferences before first show. Standalone mode bypasses foreground filtering, so this did not restart the real Codex app or exercise the actual tray flyout.

## Reopening details from the widget (local changes on 2e3a72f)

- Windows x64 release build, isolated WebView2 profile and synthetic usage on E:. A DOM observer measured 311–317 ms from the loading shell to the mounted panel across three launches before bundling the panel eagerly. Two launches with the change took 19 and 27 ms for that step. The full first launch still took 2.60 and 3.25 seconds to populate the usage total, including WebView2 startup.
- With the actual widget and a Win32 test driver, the settings, usage, usage and settings windows became visible within 19, 21, 16 and 15 ms of dispatching the respective open events. The same WebView2 document showed the expected content in 13, 16, 12 and 11 ms. These are local window visibility and DOM timings. Physical input and display latency were outside the measurement.
- Esc and the collapse button restored the topmost widget. WebView2 still reported a visible document after hiding, so polling now pauses on collapse. No state reads occurred during a 2.45 s hidden interval, and the next open picked up a theme change from the host. The details process exited after 30.34 s with the widget still visible.
- Formatting, type checking, the release build, both Rust widget tests, `test:range-refresh` and `test:ui` passed. The browser regression covers reopening the interval editor, settings and today's usage, including repeated opens of the same view. A standalone details process still exits on Escape. Mixed-DPI monitor changes were not exercised.

## Daily query boundaries (local changes on 45c7d27)

- Windows x64, Rust 1.101.0, release mode. The library, usage tests and the TypeScript test for the v0.1.9 SQLite index passed. The 7-day and 30-day queries used 8 and 31 UTC boundaries respectively. Tests cover exclusive end times, ties, empty days, model filtering, fractional offsets, 23/25-hour days, skipped and repeated midnights and a skipped date. A historical clock rollback in Goose Bay crossed back into the preceding date. That case retains per-event conversion, as does the hourly view.
- The existing September 2026 benchmark used 30,000 synthetic events in America/Los_Angeles. All 30 days had 120,000 tokens each and the total was 3,600,000. The two standalone 30-day timings were 30.40 and 32.37 ms. Scan times also differed from the earlier run, so we compared both implementations under the same conditions.
- With the same SQLite connection and input, 15 alternating pairs of uncached calls to each implementation returned matching results. Median times went from 22.15 to 16.28 ms for 30 days, 4.13 to 2.39 ms for 7 days and 0.86 to 0.85 ms for today. Both query plans used the event_time index. These are local measurements. No personal usage logs were involved.

## v0.2.0 — Windows release build

- The first Windows run on `7e405a8` passed type checking, the Rust and TypeScript suites and packaging. The UI test could not connect to the isolated WebView2 session (`ECONNREFUSED`). Elevated hosts ignore WebView2 environment overrides.
- The details host now supplies the profile through the WebView2 API. Only isolated test sessions accept a numeric debugging port. A local release build passed `npm run test:ui` with this change, including the MCP tools and shutdown on collapse. The release metadata tests passed and the four packaged programs and plugin report 0.2.0.
- On `cbc58ce`, the runner connected to WebView2 and found the local target via CDP. The immediate Playwright lookup still reported `Missing local WebView2 page`. The harness now waits for the matching page after attachment. The local packaged smoke test passed with both normal attachment and a simulated delay that exposed no context, then a blank page, then the actual WebView2 page.

## Rust desktop migration (local build from 8c9cb11, version still 0.1.9)

- Windows x64 with MSVC, Rust 1.101.0, Node 24.24.0 for tooling, system WebView2. No release tag or change to the personal installation. Test directories and logs were isolated under `tests/tmp/`. Cargo uses its normal NTFS registry cache because unpacking timestamped crate files on this exFAT volume failed with Windows error 87.
- `npm run typecheck`, `cargo fmt --all -- --check` and `npm test` passed. Eight Rust tests cover the parser, incremental scanning, calendar buckets, refresh scheduling, widget rendering and hit areas, visibility, updater selection, downloads, cancellation and verification. The separate benchmark below also passed. All 22 TS tests passed, including the previous engine as a test fixture and two RPC tests running the Rust host. The compatibility test resumes a v0.1.9 SQLite index, retains a deleted source, finishes a partial line, excludes inherited tokens and replays an archived copy without duplication.
- `test:ui` and `test:range-refresh` passed. Tested React through the actual WebView2 host, all three themes, both languages, model and date filters, custom refresh intervals, settings reload, MCP client handshake and all three tools, manual refresh, stale responses, retry and Escape. A previous async page predicate accepted an unresolved Promise and checked the other ranges early (12,900,000 instead of 12,900,120). The test now polls resolved values and verifies identical publication times and totals across all three ranges.
- `test:native` passed the synthetic startup matrix, multiple instances, rapid reopening, manual quit suppression, detail shutdown and watcher coordination. The watcher measured 6.77 MiB working set and 0.90 MiB private bytes after Codex closed. Rendered all three widget themes and checked their pixel alpha. A 150% desktop smoke check found the original WPF widget at the same top edge. Moving only the isolated 696 × 246 test window horizontally confirmed top-edge hit testing, transparent click-through and a visible native context menu. The original widget stayed running.
- `npm run package` and `npm run installer` passed. The runtime manifest accounts for 12 files (13,402,912 bytes), including the React assets and four native executables. The NSIS installer is 2,533,681 bytes. No bundled Node or Electron runtime. `test:packaged` passed with an empty PATH. `test:startup-install` verified the isolated sign-in registry key. `test:update-install` passed an in-place update, restart, installer cleanup, and settings/index preservation. The additional open-MCP test initially timed out with the earlier test-only MCP binary that lacked the shutdown listener. Replacing just that binary in the existing fixture let the new test confirm it exits before replacement.
- For the performance sample run `cargo test --release --test usage benchmark -- --ignored --nocapture`. The fixture uses 30 files with 1,000 synthetic events each in September 2026, America/Los_Angeles, 4 models, 3,600,000 total tokens. Initial scan 1.071 s, unchanged scan 7.16 ms, first and second uncached 30-day queries 15.85 and 15.38 ms. The earlier Node sample on the same machine and workload shape measured 1.71 s, 8.43 ms, 1.31 s and 1.44 s respectively. The final collapsed Rust widget with this index and no details used about 21 MiB working set. Single local measurements, no guarantee of identical results on other data or machines.
- Still unverified are physical hover and drag across mixed-DPI displays, 100% and 200% desktop scaling, an actual sign-in after reboot, full real Codex shutdown/reopen, and a live GitHub release download. Update transport was exercised with fixtures. No personal Codex logs were used.

## v0.1.9 — Glass detail and settings windows

- Local TypeScript and esbuild passed. Electron UI/MCP passed all three themes, date and model filters, bilingual settings, refresh and shutdown. After removing the usage footer from settings, the focused browser regression passed slow queries, retained snapshots and visibility of all four default switches.
- Windows at 150% scale, isolated sessions and a white test window with black stripes. The first fixture read virtualized coordinates and a child HWND. The next sampled a theme preview. After using physical coordinates, top-level window handles and blank header space, the light overview, light settings and violet overview all preserved white corners with stripe contrast of 2–4 levels through the panel.
- Koffi 3.3.7 moved to runtime dependencies. The installed build and mixed-DPI transitions were not tested.

## v0.1.9 — Top-edge widget and cached range switching

Based on cae0925. Local Windows development builds, isolated synthetic sessions and settings. No installer or release changes.

- TypeScript, esbuild and native compilation passed. Eight targeted locale and refresh tests passed. The slow-range regression passed cold loading, instant return to a cached range, stale responses, timezone changes, errors, retry and indexing while a chart is visible.
- Native theme rendering passed for violet, dark and light, including handle transparency and action hit areas. The combined theme run then hit a late preset notification removing the custom interval editor. Protected the selection immediately and reran the affected Electron UI/MCP suite successfully. The combined HTML contact sheet was not regenerated.
- A standalone WPF smoke test with 120 synthetic tokens passed work-area centering, top-edge hit testing, click-through outside the handle, simulated enter/leave, delayed close, re-entry, and retraction. A separate Electron smoke test passed settings launch and synchronous switching between preloaded today, 7-day and 30-day totals and matching charts.
- Follow-up on the visible gray frame at 150% scale: sampled a live 696 × 246 light widget over a synthetic white window with black stripes. All four corner samples changed from 208 to 255 (white) after clipping the acrylic layer. Stripe contrast behind the glass stayed at 4 levels. The running development widget intercepted the first edge check, so the test window was moved clear of it for hit testing. Enter, leave, re-entry and click-through passed. Physical mouse use over Codex, monitor transitions with mixed scaling, and installed builds remain unverified.

## v0.1.8 — unified configurable refresh

Input: main based on 57821e7f58d61ddf3ea093bd30362be000fb687d; package version 0.1.8. Existing dependencies and isolated test directories reused; personal logs, settings and installation were not modified.

- Collector owns the refresh schedule (30 minutes by default, 1–1440 whole minutes); one incremental scan warms today/7-day/30-day snapshots, then publishes one statistics version. Common snapshots are pinned; other queries have a six-entry bound. Light status polls do not scan or aggregate.
- Added coalescing, local-day/timezone invalidation, interval changes, stale-data/error handling, immediate startup/manual refresh and sleep catch-up. MCP query arguments remain compatible. The widget omits unchanged usage payloads; renderer queries only on selection or statistics-version changes.
- Tray and bilingual panel offer interval settings. Removed the final coverage-warning sentence from the panel footer while retaining backend accuracy metadata, coverage dates, timezone and update time.
- `npm run typecheck`: passed. `npm test`: 21/21 passed; targeted `node --import tsx --test tests/refresh.test.ts tests/theme-settings.test.ts` passed after scheduler changes, with the RPC test rechecked after the shutdown change. Controllable-clock tests cover scheduling, DST/midnight, timezone changes, bounded caches, coalescing, failure/retry, sleep and stopping. RPC checks cover interval validation/persistence/restart, conditional snapshots and refresh acknowledgement/version publication.
- `node scripts/build.mjs` and `node scripts/build-native.mjs`: passed. `npm run test:range-refresh`: passed slow historical queries, unchanged state/appearance causing no queries, manual version notification, rapid switches, loading, timezone and retry.
- `npm run test:ui`: passed against final panel, including preset/custom interval save and persistence, Chinese/English, footer removal, themes/ranges/filtering/timezones, MCP reconciliation, manual refresh of all three ranges and Escape exit. The first run exposed a delayed settings notification overwriting typed custom minutes; editing now retains the draft and the regression passed. Screenshots reviewed in tests/tmp/ui.
- `npm run test:native`: passed against v0.1.8 native binaries and final collector: startup switch matrix, watcher-only sign-in, Codex exit/reopen, multiple Codex processes, manual exit, updating and owner shutdown. Adjusted asynchronous-refresh assertions to wait for publication. No personal installation or registry entries were changed.
- Local Electron packaging succeeded; Node license fetch encountered ECONNRESET. Native tests used the available Node executable and current collector. Published installer/artifacts are built by GitHub Actions, not the incomplete local packaging attempt.
- Manual installer automatic shutdown of a running watcher remains outside this change. The existing tray updater coordinates shutdown; manual upgrades must stop the watcher first.

## v0.1.7 — slow history refresh release

The user authorized pushing the validated fix below and building the installer in GitHub Actions. Package and root lock versions are 0.1.7; dependencies are unchanged. The existing typecheck, slow-query reproduction/regression and UI/MCP results below apply to the unchanged functional source. The tag workflow reruns required checks and publishes the installer; the local deliverable is downloaded from that same release rather than rebuilding a second installer.

## 2026-11-09 — slow history queries no longer lose every response (unreleased)

Input: working-tree fix on `29d1aebb09f93ac4e8eba81585cf57817b817fee` (installed release 0.1.6). Read-only queries against the running collector showed approximately 2.2-second weekly and 4.3–4.6-second monthly cold queries. The panel's two-second state notifications previously incremented a request sequence each time, invalidating every slower response while retaining today's data under a newly selected range label.

- Reproduced against the unmodified renderer using `MODELTIDE_EXPECT_RANGE_BUG=1 node tests/range-refresh.mjs`: selected seven days, but today's total and hourly chart remained after multiple refresh notifications. This uses synthetic 120/360/840-token results with proportionally scaled notification/query delays; no personal log content is saved in the fixture.
- The fix allows one in-flight request per active selection and accepts its response despite intervening refresh notifications. Changing range/model/timezone invalidates the previous selection; results carry their request key, so old totals and charts are not displayed under a new label. Existing loading/error/retry states are used.
- `node scripts/build.mjs` and `npm run typecheck`: passed.
- `npm run test:range-refresh`: passed slow weekly/monthly responses, at most one concurrent request per stable selection, loading-state consistency, rapid selection changes, timezone changes, and failure/retry. Added to Windows CI. The initial browser fixture needed file-module access enabled; fixed its local test launch before reproducing the defect.
- `npm run test:ui`: passed existing ranges, model filtering, empty states, settings/themes/languages, MCP tools, incremental updates and detail-process exit.
- Initial debugger-assisted checks did not reproduce the issue; actual collector timings plus deterministic response-starvation reproduction established the cause. No change to background throttling was needed.
- Existing dependencies/runtime were reused. Temporary scripts and reports are under `tests/tmp/`; no installed application files, personal preferences or raw logs were modified. No release or push is included in this fix.

## v0.1.6 — watcher-only startup release packaging

Input: the previously validated watcher-only startup changes below, now authorized for release as 0.1.6. The release-version script updated only root package versions in the dependency lock; dependencies and functional test evidence were reused.

- `npm run package` and `npm run installer`: passed for 0.1.6.
- `npm run test:updater`: 37 checks passed for the new version metadata.
- `npm run test:packaged`: passed with empty PATH, bundled Node, saved English/Beijing/light preferences, loaded logo and clean exit.
- `npm run test:update-install`: passed upgrading the existing isolated 0.1.5 installation to 0.1.6, including version verification, preferences, synthetic 120-token usage, automatic restart and cache/process cleanup.
- `npm run test:startup-install`: passed restoring the watcher-only sign-in entry on reinstall without launching the collector.
- Desktop installer: `C:/Users/18246/Desktop/ModelTide-0.1.6-Setup-x64.exe`. SHA-256 matched the tested local installer after copying. The personal installation was not modified.

## 2026-11-07 — watcher-only sign-in startup (unreleased)

Input: working-tree changes on `9f30d8bdd0750757246635c9bce043d6f59581fb`, package version still 0.1.5. Existing dependencies and the existing isolated installer runtime were reused. No personal installation, preferences or Windows startup entries were modified. Test registry operations use `HKCU\Software\ModelTide\Tests\<test identity>` and remove their entries afterward.

- `npm run typecheck` and `npm test`: passed (15 cases).
- `npm run test:native`: passed all four sign-in/follow combinations, idle watcher with Codex already present, enabling follow while Codex is open, following without sign-in registration, migration of the old direct-widget entry, saved-preference repair, manual-open behavior with following disabled, and prior shutdown/restart/multiple-instance/update regressions. Watcher-only working set was 36,151,296 bytes and private memory 28,573,696 bytes in this synthetic run; not a guaranteed bound.
- `npm run test:ui`: passed UI, locale/theme, MCP, incremental updates and clean detail exit. The initial run's window closed during a theme wait; one rerun passed without source changes. No matching application crash was found in the Windows application log.
- `npm run test:updater`: 37 checks passed. `npm run test:packaged`: passed with empty PATH and bundled Node.
- `npm run package` built current sources; a transient Node-license ECONNRESET was resolved by rerunning only `node scripts/bundle-runtime.mjs` and `node scripts/package-plugin.mjs`. `npm run installer` passed; this is a local test artifact, not a new release or desktop delivery.
- `npm run test:update-install`: passed current installer replacement, automatic restart, settings and 120-token fixture preservation, cache cleanup and final process cleanup. The first attempt at an additional immediate reinstall found a leftover test widget: existing cleanup waited only for its collector. Cleanup now sends the existing update-stop signal and waits for the restarted owner too; the affected integration suite passed on rerun.
- `npm run test:startup-install`: passed a separate silent reinstall with saved sign-in=true/follow=false preferences and missing startup entries. The installer itself restored only the watcher entry without running the collector or altering preferences. It reuses the existing installation rather than copying Electron/Node into a new test runtime. Added to Windows CI after the update-install test.
- `git diff --check`: passed. No commit, push, tag or public release was made for these changes.

## v0.1.5 — theme release packaging

Input: theme changes developed on `de6c0df0a8ea5b939f05aa35d10b0faa027d779d`, now authorized for release as 0.1.5. Dependencies and previously passed theme/locale/accounting/UI/native-render checks below were reused; only the package version and release smoke assertions changed during this packaging step.

- `npm run package`: application compilation and native theme-resource embedding passed. The Node license fetch encountered ECONNRESET; only `node scripts/bundle-runtime.mjs` and `node scripts/package-plugin.mjs` were retried, successfully, without rebuilding the application or reinstalling dependencies.
- `npm run test:updater`: 37 checks passed for 0.1.5 metadata.
- `npm run test:packaged`: passed with empty PATH, bundled Node, saved English/Beijing/light-theme preferences, loaded mascot, and clean shutdown. The rendered document uses the saved light theme.
- `npm run installer` and `npm run test:update-install`: passed using the final 0.1.5 installer and the existing isolated 0.1.4 installation. Theme, other preferences, synthetic usage (120 tokens), process shutdown/restart and installer-cache cleanup were preserved. No personal installation was modified.
- Desktop deliverable: `C:/Users/18246/Desktop/ModelTide-0.1.5-Setup-x64.exe`. Older desktop installers are retained.

## Local themes — unreleased, no package build

Input: working-tree theme changes on top of `de6c0df0a8ea5b939f05aa35d10b0faa027d779d`. Package version remains 0.1.4. Per the user's pause, these changes were not committed, pushed or packaged. Tests transpile only small runtime fixtures under `tests/tmp/themes`; existing dependencies, source assets and Electron are reused. The installed personal application and desktop installer are unchanged.

- `npm run typecheck`: passed. `npm test`: original accounting/locale/release tests plus theme contrast passed (14 tests at that point). After adding the collector-restart case, `node node_modules/tsx/dist/cli.mjs --test tests/theme.test.ts tests/theme-settings.test.ts`: 2/2 passed. The latter checks legacy/default themes, invalid IDs, persisted selection, a full collector restart and fallback from an unknown saved theme.
- `npm run test:themes`: passed. Test-only C# compilation includes the current Widget, Theme, Locale and updater sources; it renders the WPF widget and actual WinForms tray menu for all three themes, verifies exclusive menu selection and translated labels, and samples the widget background after each switch. The first fixture lacked the application's version attribute; adding that attribute fixed the test setup without changing production version handling.
- UI/MCP regression passed against the temporary runtime. All three radio choices apply and persist, both languages work, light theme survives renderer reload, and external collector settings calls (simulating the tray) update the open details window within four seconds. Existing range/filter/empty-state/time-zone/MCP/incremental-update/Escape behavior passed. After adding the external-change assertions, only the affected UI suite was rerun with `MODELTIDE_TEST_RUNTIME=tests/tmp/themes/runtime`; unchanged native/unit evidence was reused.
- Real browser visual inspection: all three themes, settings previews, light/dark tray menus and native widget renders were reviewed. Small labels were raised to at least 11 CSS px, chart ticks enlarged, and the font-dependent gear glyph replaced with an SVG. Text-role contrast is at least 4.5:1 on the catalog's background, control, metrics, selected and footer surfaces.
- `inspect.mjs --app` on the three saved rendered overview snapshots at 390px: 0 FAIL, 1 WARN each. Violet is explicitly allowed because the user requested the existing dragon mascot palette. The warning concerns the proportion of 11–12px metadata; it is retained for the fixed 420×560 desktop panel, whose actual Electron screenshots were separately reviewed. An initial 420px inspector run used its built-in 263px height, so those cropped images were superseded by the supported 390px review; it is not treated as an actual app viewport.
- `lint.mjs --app src/ui`: 0 FAIL, 4 WARN. Retained warnings are the period label above the total, actual model ranks, the existing 1px inset comic outline, and em dashes used for missing data/date ranges; none is decorative filler added by this change.
- Visual critique: the token total remains the first answer; panel edges align; the data and selections share one accent; fixture totals reconcile (12.9M); missing values remain dashes; chart labels do not collide; there is no navigation to fold in this compact app. The existing layout and mascot were retained instead of drawing a new screen direction. Preview data is synthetic test usage, not personal usage.

## v0.1.4 — exit and restart with Codex

Input: changes based on `5b211e03edc5aeffdca457084630c36cd4b5efea`, package version `0.1.4`, built in `E:/projects/ModelTide`. Existing dependencies and isolated test installations were reused. Only mutable synthetic SQLite state is reset between native test runs.

- `npm run typecheck`, `npm test` (13 cases), and `npm run package`: passed.
- `npm run test:native`: passed using an isolated, windowless Codex stub. Covers no widget while Codex is absent, process-based detection, multiple instances, last-instance shutdown, collector and widget exit, detail exit, reopening, quick restart, manual-quit suppression, partial settings writes, restored saved follow preference, disabling the watcher, and coordination with the update event. Synthetic usage remains 120 tokens across a restart. The real Codex app and personal installation were not closed or modified.
- The first native test attempt exposed a test harness mistake: a process terminated by a signal can have `exitCode === null`. The test now checks process liveness. After correction and mutable-index reset, the final suite passed.
- `npm run test:ui`, `npm run test:packaged`, `npm run test:visibility` (8 cases), and `npm run test:updater` (37 cases): passed. The visibility policy remains independent of the follow-Codex lifecycle option.
- After the synthetic Codex instance exited, the remaining watcher measured 35,577,856 bytes working set (~33.9 MiB) and 27,947,008 bytes private memory (~26.7 MiB). This is a point-in-time measurement, not a guaranteed upper limit. Neither the widget nor collector remained alive.
- `npm run installer` and `npm run test:update-install`: passed with the final v0.1.4 installer, reusing the isolated installation. Settings, 120 synthetic tokens, process coordination, automatic restart and installer-cache cleanup all passed. No personal installation or startup registry values were changed.
- The lifecycle test is now part of GitHub Actions and does not require Codex installed on the runner. The installer-update fixture also uses a synthetic Codex process so follow-Codex behavior is exercised in CI.

Existing manual DPI, multiple-monitor and Windows sign-in acceptance limits remain. Synthetic process tests do not claim a live end-to-end shutdown of the user's Codex.

## v0.1.3 — updater, install location and widget visibility

Input: release changes based on `dcc2291`, package version `0.1.3`, built in `E:/projects/ModelTide`. Dependencies and earlier unchanged accounting checks were reused.

- `npm run typecheck`, `npm run package`, `npm run installer`: passed for the final build.
- `npm run test:updater`: 37 checks passed for stable version metadata. The updater checks and installer coordination described in the development entry below remain covered.
- `npm run test:visibility`: 8 native policy cases passed: Codex active, another app active, Codex absent/minimized, and the corresponding desktop-visible modes.
- `npm run test:native`, `npm run test:ui`, and `node node_modules/tsx/dist/cli.mjs --test tests/locale.test.ts`: passed. Legacy settings default to Codex-only; both language controls persist the new flag and restore it on reload. Checkbox assertions wait for the asynchronous settings response. Inspected the final Chinese settings screenshot.
- Inspected the installer directory page with Computer Use and entered `E:/Apps/ModelTide` successfully, then closed the test installer without installing. The unchanged NSIS directory-page input was verified on the development candidate before the stable version build. `InstallDirRegKey` supplies the existing install location; explicit update destinations still use `/D`.
- `npm run test:update-install`: passed against the final stable installer in the reused isolated directory on E:. Process shutdown/restart, original preferences (including desktop visibility), synthetic usage and cached-installer cleanup passed. Source move exposed stale synthetic SQLite state; the test now resets only that mutable index. E: is exFAT, so the test copies the one disposable installer when hard links are unavailable; it reuses the application/dependencies. A temporary executable file lock on exFAT exposed an unhandled cache-deletion exception; bounded cleanup retries now handle both sharing and access errors without crashing a successful update.
- The user uninstalled the personal application during this work. Test applications stayed isolated; the personal application was not reinstalled or started. The desktop installer is the deliverable. Existing manual DPI/multiple-monitor/full Codex transition limits still apply; policy tests do not claim live manipulation of Codex.

## Local 0.1.3-dev.1 — tray updater (not pushed or released)

Input: working-tree updater changes based on `dcc2291`, package version `0.1.3-dev.1`. Existing dependencies and UI/accounting regression evidence were reused; accounting and renderer interaction code are unchanged.

- `npm run typecheck`, `npm run build`: passed. Native executables now carry the package's informational version.
- `npm run test:updater`: 37 checks passed. Covers numeric version comparison, same-version/downgrade suppression, stable promotion from a prerelease, malformed/draft/prerelease metadata, exact repository asset URLs, checksum presence/duplicates, streamed download integrity, truncated/disconnected downloads, cancellation including a stalled stream, partial-file cleanup, rate limiting/retry, NSIS paths with spaces, and update coordination events. Uses synthetic HTTP responses; report in `tests/tmp/updater/report.txt`.
- `node node_modules/tsx/dist/cli.mjs --test tests/locale.test.ts`: 2/2 passed.
- `npm run test:native` and `npm run test:packaged`: passed, including watcher/manual-quit behavior, preserved English/Beijing preferences, bundled Node with an empty PATH, details and clean exit.
- `npm run installer` and `npm run test:update-install`: passed with the real NSIS installer. One isolated runtime in `tests/tmp/update-install/app with spaces` was necessary because the normal unpacked runtime is the user's application. The test reuses that install, hard-links the installer to avoid duplicating the archive, opens details, runs the verified helper, waits for native/watcher/collector/details shutdown, updates in place, and verifies a new collector PID, unchanged preferences, the same synthetic usage total, automatic restart, and removal of the installer cache link. No production settings, logs, startup registry values or installed-app registration were changed by this test. Report in `tests/tmp/update-install/report.json`.
- Inspected the English native tray: current development version and Check for updates are visible. Downloads and installer application use the native process/helper only; Electron is not required to check updates.
- A transient connection reset fetching the build-time Node license was resolved by retrying that packaging stage only. No dependency tree or test environment was recopied for the retry.
- Restored the local production widget and watcher using the existing settings. No commit, push, version tag, or GitHub Release was created for this work. Live installation of an unpublished future GitHub release is not claimed; network download cases are synthetic and the installer/restart test uses the local built installer.

## v0.1.2 — unified, immediate-save time-zone picker

Input: changes on top of `cdc54934a86209c8ab42201610e001bef7fb8181`, recorded in the v0.1.2 commit. Only renderer interaction, shared copy, documentation and UI checks changed; existing dependencies and accounting tests are reused.

- `npm run typecheck`: passed.
- `node node_modules/tsx/dist/cli.mjs --test tests/locale.test.ts`: 2/2 passed.
- `node scripts/build.mjs` and `npm run test:ui`: passed. Selecting Beijing or Kathmandu saves without a second action, updates the active query timezone and closes the picker. Invalid search text leaves the existing timezone unchanged. A custom zone (Europe/Rome) uses the same picker. Saved language and timezone survive renderer reload. Existing range/filter/MCP/incremental-update checks pass.
- Inspected Chinese collapsed settings and English expanded search screenshots at the actual panel size. No horizontal overflow. Temporary screenshots and test reports remain in `tests/tmp/ui/`.

## v0.1.1 — locales, regional time zones, MIT

Input: changes on top of `122ad905d56a46e11fec18af606274481c61c931`, recorded with this validation in the v0.1.1 commit. Existing dependencies and isolated fixtures were reused.

- `npm run typecheck`: passed.
- `npm test`: 13/13 passed, including translation key/placeholder parity, all 27 IANA presets, Beijing boundaries, India/Nepal fractional offsets, hourly reconciliation, and existing DST/accounting/release-version regression tests.
- `npm run test:ui`: passed against the final renderer. Covers Chinese/English switching and persistence, region search, English invalid-zone feedback, no overflow, existing MCP/range/filter/update behavior, and details exiting on Escape. Inspected English panel/settings screenshots in `tests/tmp/ui/`.
- `npm run test:native`: passed. Legacy preferences default to Chinese; English and Beijing settings persist; localized responses, watcher startup/manual quit/disable, and collector cleanup pass.
- `npm run test:packaged`: passed with an empty PATH and saved English/Beijing preferences, bundled Node, translated details, loaded logo, and clean exit.
- Built the native widget and inspected its English Today label, shared tray menu, and 27-zone submenu with Beijing selected using Computer Use. Restored the production widget and watcher with the user's Los Angeles timezone and follow-Codex preference preserved.
- MIT text is included at repository root, in the packaged application resources, in the local plugin, and among Release assets. One README contains both languages.

The existing manual display/startup acceptance limitations below remain; this change does not claim new multi-monitor or Windows reboot coverage.

Baseline before native migration (2026-11-05): Electron 45.2.3, Windows x64, 150% display scale, one 64×88 DIP window. Whole process group: working sets 304052 KiB (~297 MiB), private bytes 142712 KiB (~139 MiB). After opening details: working sets 372224 KiB (~364 MiB), private bytes 171136 KiB (~167 MiB). These are measured process-group totals, including browser, renderer, GPU and utility; summed working sets can include shared pages.

Initial engine suite: 8/8 passed (`npm test`). Initial Electron UI suite: all assertions passed (`npm run test:ui`), including ranges, filters, empty state, timezone settings, MCP handshake/three tools and incremental refresh. The native migration reuses the same engine, dependencies and test fixtures; changed integration and visuals are rechecked below.

## Final validation — 2026-11-05

Logo update, later on 2026-11-05: built-in image_gen generated a transparent chibi dragon mascot from the user's reference. Exported a 256 px PNG and eight ICO sizes (16/20/24/32/48/64/128/256). `npm run typecheck` and `npm run test:ui` passed, including a new assertion that the actual logo loads at 256×256. Inspected the panel screenshot and icons extracted by Windows from both packaged EXEs: all show the new mascot. Packaging initially encountered the running startup watcher's file lock; stopped that owned process, completed packaging, then relaunched the widget and watcher with the user's followCodex=true setting preserved. Statistics code and dependencies did not change; prior engine results remain applicable. The source identifiers below describe the earlier functional validation, before this visual-only update.

- `npm run typecheck`: passed after the native migration and tray settings integration.
- `npm test`: 8/8 passed. Covers cumulative duplicates, model changes, contained cache/reasoning counts, incomplete lines, incremental reads, restart, archive movement, forks, counter resets, unknown data, day/month boundaries, DST 23/25-hour days, empty ranges and excluding chat bodies from the database.
- `npm run test:ui`: passed against the final renderer/collector/MCP code. Covers ranges, model filtering, custom empty states, timezone settings, no horizontal overflow, one detail window, all three MCP tools, appended usage visible within 15 seconds, and the Electron process exiting on Escape. No renderer errors. Latest report: tests/tmp/ui/report.json.
- `node scripts/build-native.mjs` and `node scripts/build-native.mjs release/win-unpacked`: passed for the final native code.
- `node tests/native.mjs`: passed after the final native changes. With Codex already running, the watcher launches the native widget/collector; it survives an incomplete settings write, preserves manual quit without respawning, exits when disabled, and the collector exits with its owner. Tests use isolated synthetic data and do not alter startup registry values. Latest report: tests/tmp/native/report.json.
- Packaged application: launched successfully. Used computer-use to inspect the 48×84 DIP native dragon-girl widget and its shared tray/right-click menu, including both startup settings. Inspected packaged details with real aggregate data and verified no ModelTide-Details processes remained after Escape. Production starts with both startup settings disabled.
- Real logs: production indexing completed for 23 local files, with partial coverage explicitly reported. Three read-only samples with 18, 37 and 58 indexed events independently reconciled input/output sums to the source log's final cumulative counters. No source log was changed or copied into a writable test environment.
- Memory after real-log initial indexing, collapsed: native 72,863,744 bytes working set / 58,945,536 private bytes; collector 76,128,256 working set / 73,613,312 private bytes. Combined ~142.1 MiB working set / ~126.4 MiB private bytes, about 52% less working set than the Electron mini baseline. This is a point-in-time measurement; shared pages may be counted more than once and initial indexing costs more than idle. No Electron detail process was resident.
- Local plugin: `codex plugin marketplace add` and `codex plugin add modeltide@modeltide-local` succeeded; CLI reported installed and enabled, version 0.1.0. No public upload.

Input identifiers (SHA-256; dependencies reused):

- native/Widget.cs: `3768383F0D8FE6B74BE2E100C8243C1C56F09ABCC51811F2861F9BE2F64A5622`
- native/Watcher.cs: `53BF674D0088EF7214A827758C3FB6E42CF19114802CAF1A967D1C747E431B8F`
- release/win-unpacked/resources/collector.cjs: `42450497AFA976447884B7B854327982ED803BC6533712C7612B12643E5ED34D`

Manual acceptance still required: 100%/200% scaling, multiple monitors, dragging across different DPI displays, Codex minimize/close/reopen transitions, and startup after a Windows sign-in. Automated watcher testing verifies detection of the currently running Codex and manual-quit suppression; it does not close the user's Codex or reboot Windows. Default docking was corrected to recompute the bottom position when Codex changes height. The desktop integration remains an independent tracked overlay, not an injected Codex sidebar component.
