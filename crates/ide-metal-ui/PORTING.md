# Frontend Port TODO — `src/` (React/Tauri) → `crates/ide-metal-ui` (AppKit + Metal + Luau)

**Guiding Architecture**

- **Reuse existing Rust crates** wherever logic already exists in the workspace (`ide-core`, `ide-text`, `ide-syntax`, `ide-clipboard`, `ide-fonts`, `ide-terminal`, `ide-host`, `ide-jsonrpc`, `ide-search`, `ide-vcs`, `ide-lsp`, `ide-dap`, `ide-run`, etc.).
- **Luau is for GUI interaction & layout only**: keep data structures, parsing, text buffers, syntax highlighting, IPC/RPC, and OS integration in Rust; only create Luau modules for rendering, layout, state-to-UI binding, and interactive GUI controls.

**Scale snapshot** (non-test `.ts`/`.tsx`/`.css` in `src/`):

- Core layers: **760 files / ~156.4k LOC** (`platform`, `styles`, `ui`, `editor`, `workbench`, `phone`)
- Feature modules: **58 features / 1,963 files / ~509.1k LOC** (`src/features/*`)
- Current state in `crates/ide-metal-ui`: Metal renderer + CoreText glyph/SVG/image atlases, AppKit window/input/clipboard, `openidea-server` JSON-RPC + SSH connect, Luau hot-reload, Islands workbench shell, single-pane `ide-text` rope editor, basic project tree, and Search Everywhere (Files/Actions). Many Phase 3–6 items exist as thin shells or have broken/unwired RPCs (audited below).

Legend: `[x]` done · `[~]` partial (needs full parity / wiring / bug fixes) · `[ ]` not started (or stubbed/non-functional).

---

## Phase 0 — Native Host, Renderer & Luau Runtime (`crates/ide-metal-ui`) — IN PROGRESS

- [~] **Renderer & Typography**
  - [~] Proportional UI font + monospace code font + bold/italic styles in `src/macos/glyph_atlas.rs` (2048² atlas, `FontStyle`) — _missing font fallback/cascade (CJK/emoji), atlas eviction, `ide-fonts` reuse; `ide.char_width` still hardcoded_
  - [~] Exact text measurement API (`ide.measure_text`) exposed to Luau — _sums single-char advances; no kerning/ligatures/fallback_
  - [x] Borders (`ide.rect_stroke`), lines (`ide.line`), and diagnostic squiggly underlines (`ide.squiggle`)
  - [x] Cursor shapes (`ide.set_cursor`: arrow, ibeam, pointer, resize_ew, resize_ns)
  - [~] SVG / vector icon rasterization & RGBA8 texture atlas (`src/macos/icon_atlas.rs`, `ide.icon`, `ide.register_svg`) — _`ide.icon` works; `ide.register_svg` unused & doesn't invalidate cache; SVG parser ignores `<g>` inheritance, `transform`, `style`, gradients; no eviction; repo-relative asset discovery_
  - [x] Image / bitmap texture rendering (`src/macos/image_cache.rs`, `ide.image`, `ide.image_size`) — _32 MB / 24-entry LRU cache with 2s mtime throttle_
  - [~] Demand-driven animation / caret-blink timer (`ide.now_ms`, `ide.request_frame(delay_ms?)`) — _implemented in Rust, never called in `lua/`; single `AtomicBool` drops shorter delays while a longer timer is pending_
- [~] **AppKit & OS Integration**
  - [~] Full mouse events: `mouse_move`, `mouse_up`, `click_count`, modifier flags — _no `right_mouse_down` event (`MouseDown { button: 1 }` is ignored in `lua/init.luau`); `MouseMove`/`MouseDrag` lack modifiers; 40px titlebar drag zone hardcoded on all `MetalView`s_
  - [~] Window title update (`ide.set_window_title`) & native open/save file dialogs (`ide.open_file_dialog`, `ide.save_file_dialog`) — _`save_file_dialog` unused in `lua/`; `set_window_title` always targets main window (`ACTIVE_VIEW_PTR`)_
  - [x] Drag-and-drop (`NSDraggingDestination` on `MetalView`, `files_dropped` event with paths & coordinates)
  - [~] IME / dead-key text input (`NSTextInputClient` on `MetalView`, `text_input` & `ime_preedit` events) — _unhandled in `lua/`; double-delivery via both `TextInput` and `KeyDown`; hardcoded candidate rect and stubbed range callbacks_
  - [~] Multi-window support (`ide.open_window`, `ide.close_window`, `ide.focus_window`, `WINDOW_ID`, `window_closed`) — _secondary windows share `PlatformState` with main window and clean up via `NSWindowDelegate::windowWillClose:`; `focus_window`/`window_closed` still unused in `lua/`_
  - [x] Native macOS menu bar wiring (`ide.set_menu_bar`, `menu_action` event with shortcuts, submenus, separators, enable/disable)
  - [~] Accessibility label hook (`ide.set_accessibility_label` on `MetalView`) — _implemented in Rust, never called in `lua/`_
  - [~] Desktop-only commands bridge (`ide.desktop_invoke`: `open_external_url`, `reveal_in_finder`, `platform_info`) — _implemented in Rust, never called in `lua/`_
  - [ ] Reuse `ide-clipboard` instead of manual `NSPasteboard` text wrapper in `src/macos/mod.rs`
- [~] **Luau Architecture**
  - [x] Module loader (`require("platform/...")`, `require("ui/...")`, etc.) with hot-reload cache invalidation across `lua/`
  - [~] Cancellation (`ide.next_request_id` + `ide.cancel_request`) and streaming channel lifecycle management — _no per-channel routing/lifecycle (single 1024-item queue with silent drop); `ide.invoke` and `ide.cancel_request` block AppKit main thread via `rt.block_on`_
  - [~] UTF-16 ↔ UTF-8 helpers in Rust (`ide.utf16_len`, `ide.utf16_to_byte`, `ide.byte_to_utf16`) — _implemented in Rust, never called in `lua/`_
  - [~] Typed IPC bindings generator (`src/bindings_gen.rs`, `openidea-metal --gen-bindings` → `lua/platform/ide_api.d.luau`) — _generates command names only (`invoke` uses `any`); omits `action_get`, `theme_clear_overrides`_
  - [~] Automated Rust + Luau unit test runner & headless render snapshot tests (`cargo test -p ide-metal-ui`) — _headless tests only assert `commands.len() > N` with static mock inputs (no interaction or golden snapshot checks) and write temp files into tracked `lua/`_

---

## Phase 1 — Platform Layer (`src/platform/`, `src/styles/` — 146 files / 25.8k LOC) — IN PROGRESS

- [~] **IPC & Events**: `ide.invoke`, `open_project` startup handshake, `ide.next_channel_id`, `ide.poll_events`, `ide.next_request_id`, `ide.cancel_request`, `ide.server_info` wired — _`ServerClient::window_id` hardcoded to `"main"`; `server_commands`/`desktop_invoke` unused in `lua/`; `invoke` still blocks main thread_
- [~] **Actions Registry** (`src/platform/actions.rs`): `action_register` & `action_search` wired — _`action_get` and `action_is_enabled` unused in `lua/`; no unit tests_
- [~] **Keymap & Context Keys** (`src/platform/keymap.rs`, `src/platform/context.rs`): `ctx_set`, `keymap_bind`, `keymap_dispatch` wired — _single-key bindings shadow multi-key chords sharing a prefix; no unbind or override persistence; `ctx_clear`/`ctx_get`/`when`/`keymap_clear_pending` unused in `lua/`_
- [x] **i18n / Text Catalog** (`src/platform/i18n.rs`): loads `src/platform/locales/text/en.json`, `zh.json`, etc. with English fallback & `{var}` interpolation (`ide.t`, `ide.locale_get`, `ide.locale_set`) — _minor: repo-relative discovery_
- [~] **Theme & Design Tokens** (`src/platform/theme.rs`): loads `src/styles/tokens.css` (Islands Light, Dark, Dark HC, `var(...)`, `transparent`, `color-mix(...)`, `px`/`rem`/`em`) — _`theme_get`/`theme_override`/`theme_clear_overrides`/`theme_bg_image_set` unused in `lua/`_
- [x] **Project & Client State** (`src/platform/state.rs`): `client_get`, `client_set`, `recent_projects`, plus persisted `theme`/`locale`/`zoom` restored on startup (in-memory during `cfg!(test)`)
- [~] **Utilities**: `open_file_dialog` wired — _`utf16_*`, `byte_to_utf16`, `clipboard_history`, `save_file_dialog`, `desktop_invoke` never called in `lua/`_

---

## Phase 2 — Design System Primitives (`src/ui/` → `lua/ui/`) — IN PROGRESS

- [x] **Tokens & Helpers** (`lua/ui/tokens.luau`): palette/metric lookup backed by Rust `ThemeStore`, hit-testing, truncation, styled draw wrappers
- [~] **Layout & Navigation** (`lua/ui/layout.luau`): `split_pane`, `inset`, `vstack`, `hstack`, `card`, and `toolbar` layout helpers interactive; `tabs` clickable (drops overflow tabs, ignores `tab.color`, no reorder/context menu); `scrollbar_v` is visual-only (no drag/click); `breadcrumbs` unused in app
- [~] **Virtualized Data Views** (`lua/ui/list.luau`): `virtual_list` & `virtual_tree` viewport-culled with click/double-click/expand — _missing keyboard navigation, wheel handling, and scrollbar dragging_
- [~] **Inputs & Controls** (`lua/ui/controls.luau`): `button`, `checkbox`, `slider` interactive; `input` has UTF-8 codepoint-safe backspace, `Cmd+V` paste, and `Cmd+Backspace` clear — _still append-only (no caret movement/selection/IME); `select` is a trigger button with no dropdown_
- [~] **Overlays & Popups** (`lua/ui/overlays.luau`): `popup`, `dialog`, `picker_popup` render & return clicks — _`dialog` scrim doesn't swallow clicks or handle Esc; `menu` and `tooltip` unused in app_
- [~] **Output & Rich Views** (`lua/ui/console.luau`): `output_console` (basic SGR 30–37 only, no selection/copy) & `markdown_view` (`#`/`##`/bullets/fences only, no wrapping/inline formatting/links/scroll)
- [x] **Iconography**: loads `src/ui/expui/`, `openidea/`, `brands/` SVGs directly via Rust `IconAtlas` (`UI.draw_icon`)
- [~] **Barrel Export & Headless Tests**: `lua/ui/init.luau` exists; headless test only checks draw command count with a static non-clicking mouse

---

## Phase 3 — Workbench Shell & Auxiliary Windows (`src/workbench/` → `src/workbench.rs` + `lua/workbench/`) — IN PROGRESS

- [~] **Contributions & Services** (`src/workbench.rs`, `ide.wb_*`): Rust registries implemented, but `wb_toggle_pin_tab`, `wb_set_tab_color`, `wb_set_task`, `wb_finish_task`, `wb_register_tool_window` are never called in `lua/`
- [x] **Workbench Layout** (`lua/workbench/shell.luau`): Islands frame, TitleBar, left/right/bottom tool window stripe rails & resizable docks, split EditorArea, StatusBar, optional window background image
- [~] **Title Bar & Window Chrome** (`lua/workbench/titlebar.luau`): project badge & name, Git branch pill, Back/Forward nav, Split Editor toggle, separate Run/Debug, Search, New Task, and Settings buttons — _missing centered Search Everywhere pill, Zen, and Theme buttons_
- [~] **Editor Area** (`lua/workbench/editor_area.luau`): single & split layout, tabs with close + live dirty dot (`wb_set_tab_dirty`), image/markdown views — _no breadcrumbs, no tab pinning/colors, inactive split click doesn't focus group; markdown viewer reads disk every frame and doesn't scroll_
- [~] **Tool Windows** (`lua/workbench/toolwindows.luau`): stripe rails, badges, and hide work — _maximize control stubbed (`max_clicked = false`); overflow `...` and header chevron non-functional_
- [~] **Status Bar** (`lua/workbench/statusbar.luau`): renders connection indicator, right-aligned widgets, and task progress bar — _entire bar non-interactive (`local _ = mouse`); left-aligned widgets dropped; no Luau caller populates tasks_
- [ ] **View Modes**: `normal`, `zen`, `distraction_free` — _layout branches exist in `shell.luau`, but no button/menu/shortcut triggers `wb_set_view_mode` (and entering `zen` has no exit path)_
- [~] **Notifications** (`lua/workbench/notifications.luau`): floating bottom-right toast stack with severity stripe and dismiss — _missing auto-dismiss timer and history panel_
- [~] **Auxiliary Windows** (`lua/workbench/aux_window.luau`): `settings`, `clone` (`vcs_clone`), `connect` (`remote_current`/`remote_bootstrap_list`), `deployment` (`deploy_compare`/`deploy_upload`/`deploy_download`), and `new-project` (`scaffold_catalog`/`scaffold_create`) wired — _`diff` and detached `editor` remaining_

---

## Phase 4 — Core Code Editor (`src/editor/` → `src/editor.rs` + `lua/editor/view.luau`) — IN PROGRESS

- [~] **Text Engine & Rendering** (`src/editor.rs` reusing `ide-text::Document` + `ide-core::text`):
  - [~] Rope-backed buffer (`ide-text`), line-ending detection & `text_for_save()`, undo/redo stack, multi-cursor, click + mouse-drag + double/triple-click selection, auto-scroll to cursor — _missing caret blink, horizontal scroll, IME; comment/duplicate/auto-indent only apply to primary cursor_
  - [~] Multi-language syntax tokenizer + viewport-sliced visible lines (`ide.ed_visible_lines`) — _UTF-8 byte-safe token slicing + UTF-16 column positioning fixed; still uses single-line tokenizer rather than `ide-syntax`_
  - [x] Code folding (`ide.ed_toggle_fold`) — _collapses brace/indent blocks in `visible_lines()` using `visual_row` mapping_
  - [~] Gutter (`lua/editor/view.luau`): line numbers, clickable breakpoints, fold chevrons, `ed_set_git_marks` binding, and LSP-driven diagnostic squiggles wired — _git marks not yet populated from VCS diff_
  - [~] In-buffer Find (`ide.ed_find`) + inline find bar — _highlights matches, `i/N` hit count, `<`/`>` prev/next jump + scroll, and close button; missing case/regex toggle and replace_
- [~] **LSP Overlays** (`lua/editor/view.luau` + `lua/init.luau`): `lsp_snapshot_diagnostics` (on open/save), `lsp_hover`, and `lsp_snapshot_completion` (clickable + Up/Down/Enter/Esc) wired — _missing automatic mouse-hover trigger, signature help RPC, and live `didChange` incremental sync_
- [~] **Navigation & Refactoring hooks**: Go to Definition (`Cmd+B` → `lsp_goto`) wired — _Back/Forward unwired (tab-only); Rename and Code Actions remaining_

---

## Phase 5 — Tier 1 Core IDE Features (Daily-Driver Parity) — IN PROGRESS

- [x] **Live Cutover** (`lua/init.luau`): Islands Workbench Shell, Rope Editor, `open_project` handshake, all Phase 5/6 tool windows registered, LSP open/save diagnostics + hover/completion/goto, terminal input routing, native menu bar, drag-and-drop, and keymap dispatch live
- [~] **`project-tree`** (`lua/features/project_tree.luau`): lazy directory tree, file-type SVG icons, live filter input, click-to-open work — _hardcodes 3 empty dummy root nodes; no create/rename/delete/context menu_
- [x] **`search`** (`lua/features/search.luau`): Search Everywhere (`Files` via `find_files`, `Actions` via `ide.action_search`) + Find in Files (`search_start` with `SearchQuery`/`SearchEvent` streaming + jump to line)
- [~] **`vcs`** (`lua/features/vcs.luau`): `vcs_branch_info`, `vcs_status` (`Vec<FileStatus>`), and `vcs_commit` (`CommitOptions` + `RequestId`) wired — _missing staging/diff/branch switcher_
- [~] **`terminal`** (`lua/features/terminal.luau`): `term_spawn` (`TerminalOptions` + `onOutput` channel) and click-to-focus keyboard input (`term_write`) wired — _missing PTY resize, VT100/xterm cursor/escape emulation, selection/copy_
- [~] **`code-insight` / `problems`** (`lua/features/problems.luau`): populated from `lsp_snapshot_diagnostics` on open/save with All/Errors/Warnings filter and jump-to-line — _missing live diagnostic updates on edit (`didChange`)_
- [~] **`run` & `debugger`** (`lua/features/run_debug.luau`): `"run"` tool window registered; wired to `run_configs`/`run_start` output streaming and `debug_resume`/`debug_step`/`debug_stop` — _missing config picker, debug launch (`debug_start`), and DAP frames/variables event listeners_
- [~] **`settings`** (`lua/workbench/aux_window.luau`): _live category search filter; `appearance` (dark/light, `en`/`zh`, zoom) persists & propagates live; `editor` checkboxes persist; `tools` (MCP status & tools) and `plugins` (installed list & enable/disable toggle) wired to server; keymap still static_
- [~] **`welcome`** (`lua/features/welcome.luau`): _lists `recent_projects()` and switches projects via `open_project` on click; Clone/Remote/Open folder wizard remaining_
- [~] **`project-trust`** (`lua/features/project_trust.luau`): _syncs `projectTrusted` context key on startup and persists trust decisions; Safe Mode enforcement & server trust RPCs remaining_
- [x] **`app`** (`src/main.rs` + `src/macos/mod.rs` + `scripts/bundle-metal-app.sh`): CLI flags (`--project`, `--server`, `--ssh`, `--ui`, `--attach`, `--headless`, `--gen-bindings`), AppKit lifecycle, multi-window host, and standalone macOS `.app` bundle resource discovery

---

## Phase 6 — Tier 2 High-Value & AI / Cloud / Data Features

- [~] **`agents`** (`lua/features/agents.luau`) — _wired to `agent_providers`, `agent_create`, and `agent_prompt`; needs streaming event subscription (`agent_subscribe`), chat scrolling, and provider/model selector_
- [~] **`github`** (`lua/features/github.luau`) — _tool window registered; wired to `gh_pr_list` and `gh_api`; needs PR detail/diff view and review actions_
- [~] **`database`** (`lua/features/database.luau`) — _wired to `db_sources` and `db_execute` (`SqlStatement` + `DbStatementOutcome[]`); needs data source switcher, schema tree, and tabular grid_
- [~] **`http-client`** (`lua/features/http_client.luau`) — _tool window registered; wired to `http_execute`; needs headers/body editor, `.http` file parsing, and environments_
- [~] **`services` & `build-tools` / `build`** (`lua/features/services_build.luau`) — _wired to `run_list`, `build_model`, and `build_run` streaming output; Docker/K8s tree remaining_
- [~] **`viewers`** (`lua/workbench/editor_area.luau`) — _Image viewer & cached Markdown viewer (no longer reads disk per frame); PDF/Hex/CSV/Archive viewers remaining_
- [~] **`remote-dev` & `ssh`** (`src/rpc.rs` `--ssh` + `lua/workbench/aux_window.luau`) — _SSH CLI connect + Remote Development Connect window (`remote_current`, `remote_forwarded_ports`, `remote_bootstrap_list`) wired; saved host manager UI remaining_
- [~] **`plugins`** (`lua/workbench/aux_window.luau`) — _Installed plugins list (`plugin_list`) + enable/disable toggle (`plugin_set_enabled`) wired in Settings; Marketplace (`plugin_catalog`) & WIT plugin host UI extensions remaining_
- [~] **`deployment`** (`lua/workbench/aux_window.luau`) — _Deployment window wired to `deploy_compare`, `deploy_upload`, and `deploy_download`; server mapping editor & remote host browser remaining_
- [~] **`mcp`** (`lua/workbench/aux_window.luau`) — _MCP server status (`mcp_server_status`) & exposed tools list (`mcp_server_tools`) wired in Settings > Tools & MCP; permissions & server config editing remaining_
- [~] **`templates`** (`lua/workbench/aux_window.luau`) — _New Project template wizard wired to `scaffold_catalog` and `scaffold_create`; File & Live Templates remaining_

---

## Phase 7 — Tier 3 Productivity, Diagnostics & Specialized Tools

- [~] **`vim`** (`lua/features/vim.luau`) — _IdeaVim modal editing (Normal/Insert/Visual, `h/j/k/l`, `0/$`, `gg/G`, `i/a/o`, `dd/yy/x/p/u`, status bar mode indicator); word motions & ex-commands remaining_
- [~] **`notebook`** (`lua/features/notebook.luau`) — _Jupyter `.ipynb` tab viewer & cell runner wired to `notebook_open`, `notebook_execute`, `notebook_interrupt`, `notebook_restart`, `notebook_save`; inline cell editing & rich outputs remaining_
- [ ] **`analysis`** (14 files / 3.7k LOC) — Code analysis, dependency matrix, structural inspect, metrics
- [ ] **`tools`** (18 files / 4.1k LOC) — External Tools, File Watchers, SDK/Tool downloads manager
- [~] **`todo`** (`lua/features/todo.luau`) — _TODO/FIXME/HACK/XXX tool window wired to `search_start` regex streaming with filter tabs & click-to-jump; custom patterns remaining_
- [ ] **`coverage`** (10 files / 1.4k LOC) — Test coverage runner, gutter coverage bars, coverage report tool window
- [ ] **`profiler`** (7 files / 1.6k LOC) — CPU/Memory profiler launcher, flame graph / call tree viewer
- [~] **`perf`** (`lua/features/lsp_inspector.luau`) — _runtime status & open-buffer HUD in LSP & Perf tool window; FPS/memory profiler graph remaining_
- [ ] **`color-preview`** (9 files / 1.4k LOC) — Inline color swatches & color picker integration
- [ ] **`logcat`** (9 files / 1.3k LOC) — Android Logcat viewer
- [~] **`scratch`** (`lua/init.luau` `scratch.new`) — _in-memory scratch buffers wired via Command Palette; persistent scratch file directory remaining_
- [~] **`macros`** (`lua/init.luau` `macro.toggleRecord` / `macro.play`) — _editor keystroke macro recording & replay wired; named macro persistence remaining_
- [ ] **`run-anything`** (4 files / 0.5k LOC) — Double-Ctrl Run Anything launcher
- [~] **`dependencies`** (`lua/features/languages.luau`) — _Dependencies tab wired to `dependency_versions`; upgrade actions remaining_
- [ ] **`libraries`** (2 files / 0.5k LOC) — External Libraries / SDK source browsing
- [ ] **`plots`** (4 files / 0.2k LOC) — Scientific / Python Plots tool window
- [ ] **`whats-new`** (4 files / 0.4k LOC) — What's New / Release Notes tab
- [~] **`lsp-messages`** (`lua/features/lsp_inspector.luau`) — _LSP Servers inspector (`lsp_servers`) wired; raw JSON-RPC message log remaining_

---

## Phase 8 — Tier 4 Language & Framework-Specific Features

- [ ] **`dotnet`** (23 files / 4.8k LOC) — Solution Explorer, NuGet, MSBuild/dotnet tooling, Aspire dashboard
- [ ] **`aspnet`** (4 files / 0.8k LOC) — ASP.NET endpoints/scaffolding
- [ ] **`unity`** (7 files / 1.0k LOC) — Unity editor connection, play/pause, logs
- [ ] **`graphql`** (7 files / 2.6k LOC) — GraphQL schema explorer & query runner
- [~] **`cucumber`** (`lua/features/languages.luau`) — _Cucumber step sources (`cucumber_sources`) wired with click-to-open; test runner remaining_
- [ ] **`python-packages`** (4 files / 1.2k LOC) — Python Packages tool window (pip/uv/conda)
- [ ] **`python-console`** (6 files / 0.6k LOC) — Interactive Python REPL console
- [ ] **`pytest`** (1 file / 0.2k LOC) — Pytest-specific runner integration
- [ ] **`django`** (6 files / 1.1k LOC) — Django manage.py console, endpoints, templates
- [ ] **`jinja`** (2 files / 0.2k LOC) — Jinja2 template support
- [ ] **`web`** (8 files / 0.6k LOC) — HTML/CSS/JS live preview, browser tools, npm scripts
- [ ] **`thymeleaf`** (2 files / 0.4k LOC) — Thymeleaf template support
- [ ] **`jni`** (3 files / 0.4k LOC) — JNI Java ↔ C/C++ navigation
- [ ] **`rails`** (3 files / 0.3k LOC) — Rails generators/routes/console

---

## Phase 9 — Mobile / Companion (Optional / Separate Scope)

- [ ] **`src/phone/`** (14 files / 1.9k LOC) — Mobile companion web UI (likely stays web or native iOS, not Metal desktop)
- [ ] **`mobile-pairing`** (4 files / 0.4k LOC) — QR code pairing UI in desktop IDE to connect the phone companion

---

## Suggested Cutover & Verification Milestones

- [~] **M1 (Daily Editor)**: Phases 0–4 + `project-tree`, `search`, `vcs`, `terminal`, `settings` — _basic shell & file editing live; blocked on `open_project`, non-blocking IPC, LSP wiring, real Find/VCS/Terminal RPCs, and editor folding/selection/IME_
- [ ] **M2 (Full Core IDE)**: Phase 5 complete (`run`, `debugger`, `code-insight`, `welcome`, `project-trust`, `settings`, `vcs`)
- [ ] **M3 (Power Features)**: Phase 6 (`agents`, `github`, `database`, `http-client`, `services`/`build-tools`, `viewers`, `remote-dev`, `plugins`, `deployment`, `mcp`, `templates`)
- [ ] **M4 (Feature Parity & Retire WebView)**: Phases 7–8 + perf budgets (`pnpm perf` equivalent) + macOS/Linux/Windows backend decision
