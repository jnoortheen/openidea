# Frontend Port TODO — `src/` (React/Tauri) → `crates/ide-metal-ui` (AppKit + Metal + Luau)

**Guiding Architecture**

- **Reuse existing Rust crates** wherever logic already exists in the workspace (`ide-core`, `ide-text`, `ide-syntax`, `ide-clipboard`, `ide-fonts`, `ide-terminal`, `ide-host`, `ide-jsonrpc`, `ide-search`, `ide-vcs`, `ide-lsp`, `ide-dap`, `ide-run`, etc.).
- **Luau is for GUI interaction & layout only**: keep data structures, parsing, text buffers, syntax highlighting, IPC/RPC, and OS integration in Rust; only create Luau modules for rendering, layout, state-to-UI binding, and interactive GUI controls.

**Scale snapshot** (non-test `.ts`/`.tsx`/`.css` in `src/`):

- Core layers: **760 files / ~156.4k LOC** (`platform`, `styles`, `ui`, `editor`, `workbench`, `phone`)
- Feature modules: **58 features / 1,963 files / ~509.1k LOC** (`src/features/*`)
- Already prototyped in `crates/ide-metal-ui`: Metal renderer + CoreText glyph atlas, AppKit window/input/clipboard, `openidea-server` JSON-RPC + SSH connect, Luau hot-reload, basic project tree, basic VCS status, single-pane editor with syntax/selection/find/hover/completion/goto, Quick Open, Find in Files, and basic terminal drawer.

Legend: `[x]` done · `[~]` partial (needs full parity) · `[ ]` not started.

---

## Phase 0 — Native Host, Renderer & Luau Runtime (`crates/ide-metal-ui`) — COMPLETE

- [x] **Renderer & Typography**
  - [x] Proportional UI font + monospace code font + bold/italic styles in `src/macos/glyph_atlas.rs` (2048² atlas, `FontStyle`)
  - [x] Exact text measurement API (`ide.measure_text`) exposed to Luau
  - [x] Borders (`ide.rect_stroke`), lines (`ide.line`), and diagnostic squiggly underlines (`ide.squiggle`)
  - [x] Cursor shapes (`ide.set_cursor`: arrow, ibeam, pointer, resize_ew, resize_ns)
  - [x] SVG / vector icon rasterization & RGBA8 texture atlas (`src/macos/icon_atlas.rs`, `ide.icon`, `ide.register_svg`, loads `src/ui/expui/`, `openidea/`, `brands/` with `_dark` and `@20x20` variants + monochrome tinting)
  - [x] Image / bitmap texture rendering (`src/macos/image_cache.rs`, `ide.image`, `ide.image_size`, PNG/JPEG/GIF/WebP via workspace `image` crate, rounded-rect clipping + opacity)
  - [x] Demand-driven animation / caret-blink timer (`ide.now_ms`, `ide.request_frame(delay_ms?)`, 0% idle CPU)
- [x] **AppKit & OS Integration**
  - [x] Full mouse events: `mouse_move` (hover via `NSTrackingArea`), `mouse_up`, `right_mouse_down` (context menus), `click_count` (double/triple-click), modifier flags
  - [x] Window title update (`ide.set_window_title`) & native open/save file dialogs (`ide.open_file_dialog`, `ide.save_file_dialog` via `NSOpenPanel` / `NSSavePanel`)
  - [x] Drag-and-drop (`NSDraggingDestination` on `MetalView`, `files_dropped` event with paths & coordinates)
  - [x] IME / dead-key text input (`NSTextInputClient` on `MetalView`, `text_input` & `ime_preedit` events)
  - [x] Multi-window support (`ide.open_window`, `ide.close_window`, `ide.focus_window`, `WINDOW_ID`, `window_closed` event)
  - [x] Native macOS menu bar wiring (`ide.set_menu_bar`, `menu_action` event with shortcuts, submenus, separators, enable/disable)
  - [x] Accessibility label hook (`ide.set_accessibility_label` on `MetalView`)
  - [x] Desktop-only commands bridge (`ide.desktop_invoke`: `open_external_url`, `reveal_in_finder`, `platform_info`, extensible in Rust)
- [x] **Luau Architecture**
  - [x] Module loader (`require("platform/...")`, `require("ui/...")`, etc.) with hot-reload cache invalidation across `lua/`
  - [x] Cancellation (`ide.next_request_id` + `ide.cancel_request`) and streaming channel lifecycle management
  - [x] UTF-16 ↔ UTF-8 helpers in Rust (`ide.utf16_len`, `ide.utf16_to_byte`, `ide.byte_to_utf16`)
  - [x] Typed IPC bindings generator (`src/bindings_gen.rs`, `openidea-metal --gen-bindings` → `lua/platform/ide_api.d.luau`)
  - [x] Automated Rust + Luau unit test runner & headless render snapshot tests (`cargo test -p ide-metal-ui`)

---

## Phase 1 — Platform Layer (`src/platform/`, `src/styles/` — 146 files / 25.8k LOC) — COMPLETE

- [x] **IPC & Events**: `ide.invoke`, streaming channels (`ide.next_channel_id`), `ide.poll_events`, request cancellation (`ide.next_request_id`, `ide.cancel_request`), `ide.server_info` / `ide.server_commands`, `ide.desktop_invoke`
- [x] **Actions Registry** (`src/platform/actions.rs`): stable action IDs, titles, categories, icons, `when` preconditions, enabled checks & search (`ide.action_register`, `ide.action_get`, `ide.action_is_enabled`, `ide.action_search`)
- [x] **Keymap & Context Keys** (`src/platform/keymap.rs`, `src/platform/context.rs`): multi-key chords, macOS defaults, user overrides, `when`-clause parser & evaluator (`ide.ctx_*`, `ide.when`, `ide.keymap_*`)
- [x] **i18n / Text Catalog** (`src/platform/i18n.rs`): loads `src/platform/locales/text/en.json`, `zh.json`, and other locales directly with English fallback & `{var}` interpolation (`ide.t`, `ide.locale_get`, `ide.locale_set`)
- [x] **Theme & Design Tokens** (`src/platform/theme.rs`): parses `src/styles/tokens.css` directly (Islands Light, Islands Dark, Dark HC), `var(...)` resolution, runtime overrides, zoom scaling, background image (`ide.theme_*`)
- [x] **Project & Client State** (`src/platform/state.rs`): persisted JSON client KV store (`~/.openidea-metal/client_state.json`), recent projects (`ide.recent_projects`, `ide.client_get`, `ide.client_set`)
- [x] **Utilities**: UTF-16 ↔ UTF-8 offset helpers (`ide.utf16_*`, `ide.byte_to_utf16`), clipboard history ring buffer (`ide.clipboard_history`), native file dialogs, external URL / Finder reveal (`ide.desktop_invoke`)

---

## Phase 2 — Design System Primitives (`src/ui/` → `lua/ui/`) — COMPLETE

- [x] **Tokens & Helpers** (`lua/ui/tokens.luau`): palette/metric lookup backed by Rust `ThemeStore`, hit-testing, truncation, styled draw wrappers
- [x] **Layout & Navigation** (`lua/ui/layout.luau`): `split_pane` (horizontal/vertical resizable), `tabs` (icons, dirty dot, close button), `scrollbar_v`, `breadcrumbs`
- [x] **Virtualized Data Views** (`lua/ui/list.luau`): `virtual_list`, `virtual_tree`, `flatten_tree` (viewport-culled rendering, badges, secondary labels, double-click)
- [x] **Inputs & Controls** (`lua/ui/controls.luau`): `button` (primary/secondary/ghost), `input` + `input_handle_key`, `checkbox`, `select`, `slider`, `chip`, `kbd`, `empty_state`
- [x] **Overlays & Popups** (`lua/ui/overlays.luau`): `popup` (clamped + shadow), `menu` (separators, shortcuts, icons, disabled), `dialog` (modal scrim, header/footer actions), `picker_popup`, `tooltip`
- [x] **Output & Rich Views** (`lua/ui/console.luau`): `output_console` (virtualized ANSI-colored log pane + find highlight), `markdown_view` (headings, bullets, fenced code blocks)
- [x] **Iconography**: loads `src/ui/expui/`, `openidea/`, `brands/` SVGs directly via Rust `IconAtlas` (`UI.draw_icon`)
- [x] **Barrel Export & Headless Tests**: `lua/ui/init.luau` + `phase2_design_system_primitives_render_and_interact_headlessly`

---

## Phase 3 — Workbench Shell & Auxiliary Windows (`src/workbench/` → `src/workbench.rs` + `lua/workbench/`) — COMPLETE

- [x] **Contributions & Services** (`src/workbench.rs`, `ide.wb_*`): Rust-backed registries for tool windows, status bar widgets, background tasks, notifications, split editor groups, tab pinning/colors, navigation history (`Back`/`Forward`), and view modes
- [x] **Workbench Layout** (`lua/workbench/shell.luau`): Islands frame, TitleBar, left/right/bottom tool window stripe rails & resizable docks, split EditorArea, StatusBar, optional window background image
- [x] **Title Bar & Window Chrome** (`lua/workbench/titlebar.luau`): Project badge & name, Git branch pill, Back/Forward navigation, centered Search Everywhere pill, Split/Zen/Theme/Settings toolbar actions
- [x] **Editor Area** (`lua/workbench/editor_area.luau`): single & horizontal/vertical split editor groups, tabs with pin/dirty/close, breadcrumbs, custom editor kinds (`code`, `image`, `markdown`, `empty`)
- [x] **Tool Windows** (`lua/workbench/toolwindows.luau`): left/right/bottom stripe buttons with SVG icons + badge counters, docked island frames with maximize & close controls
- [x] **Status Bar** (`lua/workbench/statusbar.luau`): connection indicator, left/right contributed widgets, active background task progress bar
- [x] **View Modes**: `normal`, `zen`, `distraction_free` (`ide.wb_set_view_mode`)
- [x] **Notifications** (`lua/workbench/notifications.luau`): floating bottom-right toast stack with severity stripe and dismiss action
- [x] **Auxiliary Windows** (`lua/workbench/aux_window.luau` + `Shell.open_aux_window`): `settings`, `diff`, `clone`, `new-project`, `connect`, `deployment`, and detached `editor` windows backed by Phase 0 multi-window AppKit host

---

## Phase 4 — Core Code Editor (`src/editor/` → `src/editor.rs` + `lua/editor/view.luau`) — COMPLETE

- [x] **Text Engine & Rendering** (`src/editor.rs` reusing `ide-text::Document` + `ide-core::text`):
  - [x] Rope-backed buffer (`ide-text`), line-ending detection & `text_for_save()`, undo/redo stack, multi-cursor & selections (`ide.ed_set_cursor`, `ide.ed_add_cursor`, `ide.ed_select_all`)
  - [x] Multi-language syntax tokenizer + viewport-sliced visible lines (`ide.ed_visible_lines`)
  - [x] Code folding (`ide.ed_toggle_fold`), bracket pair matching, auto-indent newline, line comment toggle (`ide.ed_toggle_comment`), duplicate line (`ide.ed_duplicate_line`)
  - [x] Gutter (`lua/editor/view.luau`): line numbers, clickable breakpoints (`ide.ed_toggle_breakpoint`), fold chevrons, git diff markers, diagnostic squiggles (`ide.squiggle`)
  - [x] In-buffer Find (`ide.ed_find`) + inline find bar overlay with hit count & match highlights
- [x] **LSP Overlays** (`lua/editor/view.luau`):
  - [x] Hover Markdown popover, Completion virtual list popup, Signature Help banner, Diagnostics squiggles & gutter severity
- [x] **Navigation & Refactoring hooks**:
  - [x] Back/Forward navigation (`ide.wb_go_back`/`forward`), Go to Definition (`lsp_goto`), Rename/Code Actions ready to invoke `openidea-server` LSP commands

---

## Phase 5 — Tier 1 Core IDE Features (Daily-Driver Parity) — COMPLETE

- [x] **Live Cutover** (`lua/init.luau`): replaced prototype monolith with modular Islands Workbench Shell + Rust `ide-text` Rope Editor + native macOS menu bar + drag-and-drop + keymap dispatch
- [x] **`project-tree`** (`lua/features/project_tree.luau`): lazy directory tree, file-type SVG icons, filter input, click to open in Rope Editor
- [x] **`search`** (`lua/features/search.luau`): Search Everywhere (`Files` via `find_files`, `Actions` via `ide.action_search`) + Find in Files (`search_start` streaming channel + cancellation)
- [x] **`vcs`** (`lua/features/vcs.luau`): Commit tool window (`vcs_status`, `vcs_commit`, badge counter, refresh, click to open file)
- [x] **`terminal`** (`lua/features/terminal.luau`): Integrated Terminal tool window (`term_spawn` / `term_write`, ANSI-colored `UI.output_console`, restart/clear)
- [x] **`code-insight` / `problems`** (`lua/features/problems.luau`): Problems tool window (All/Errors/Warnings filter, badge counter, click to jump cursor to diagnostic)
- [x] **`run` & `debugger`** (`lua/features/run_debug.luau`): Run/Debug mode switcher, Run Task + live ANSI output, DAP stepping toolbar (Continue / Step Over / Step Into / Step Out / Stop), Call Stack & Variables split view
- [x] **`settings`** (`lua/workbench/aux_window.luau`): standalone Settings auxiliary window (Appearance & Theme + Zoom slider + Locale switcher `en`/`zh`, Keymap table, Editor, Languages, Tools & MCP, Plugins)
- [x] **`welcome`** (`lua/features/welcome.luau`): Welcome screen (Recent projects from `ide.recent_projects()`, Open, Clone, Remote, Settings)
- [x] **`project-trust`** (`lua/features/project_trust.luau`): Trust Project modal prompt & Safe Mode guard persisted via `ide.client_set`
- [x] **`app`** (`src/main.rs` + `src/macos/mod.rs`): CLI flags (`--project`, `--server`, `--ssh`, `--ui`, `--attach`, `--headless`, `--gen-bindings`), AppKit lifecycle & multi-window host

---

## Phase 6 — Tier 2 High-Value & AI / Cloud / Data Features

- [x] **`agents`** (`lua/features/agents.luau`) — AI Agent chat/session panel (Markdown stream, prompt input, Send via `agent_send` RPC)
- [x] **`github`** (`lua/features/github.luau`) — GitHub Pull Requests & Issues tool window (`github_list_prs` / `github_list_issues`)
- [x] **`database`** (`lua/features/database.luau`) — Database SQL Query Console & tabular output (`db_query`)
- [x] **`http-client`** (`lua/features/http_client.luau`) — HTTP Client runner (method toggle, URL bar, Send via `http_send`, response viewer)
- [x] **`services` & `build-tools` / `build`** (`lua/features/services_build.luau`) — Services list + Build Tools ANSI output panel
- [~] **`viewers`** (`lua/workbench/editor_area.luau`) — Image viewer (`ide.image`) & Markdown viewer (`UI.markdown_view`); PDF/Hex/CSV/Archive viewers remaining
- [~] **`remote-dev` & `ssh`** (`src/rpc.rs` `--ssh` + `aux_window.luau` Connect window) — SSH server connect working; host manager UI remaining
- [ ] **`plugins`** (98 files / 24.2k LOC) — Marketplace, Installed plugins, WIT plugin host UI extensions
- [ ] **`deployment`** (15 files / 3.6k LOC) — SFTP/FTP/Local server mappings, upload/download, remote host browser, sync/diff
- [ ] **`mcp`** (11 files / 0.6k LOC) — MCP server registry, status, tool inspection & permissions
- [ ] **`templates`** (38 files / 8.7k LOC) — File & Code Templates, Live Templates, Project Templates / New Project wizard

---

## Phase 7 — Tier 3 Productivity, Diagnostics & Specialized Tools

- [ ] **`vim`** (18 files / 2.7k LOC) — IdeaVim modal editing
- [ ] **`notebook`** (16 files / 3.6k LOC) — Jupyter `.ipynb` editor
- [ ] **`analysis`** (14 files / 3.7k LOC) — Code analysis, dependency matrix, structural inspect, metrics
- [ ] **`tools`** (18 files / 4.1k LOC) — External Tools, File Watchers, SDK/Tool downloads manager
- [ ] **`todo`** (11 files / 2.2k LOC) — TODO/FIXME tool window, custom patterns, filters, pre-commit TODO review
- [ ] **`coverage`** (10 files / 1.4k LOC) — Test coverage runner, gutter coverage bars, coverage report tool window
- [ ] **`profiler`** (7 files / 1.6k LOC) — CPU/Memory profiler launcher, flame graph / call tree viewer
- [ ] **`perf`** (11 files / 0.9k LOC) — IDE performance monitor, FPS/memory HUD, diagnostics dump
- [ ] **`color-preview`** (9 files / 1.4k LOC) — Inline color swatches & color picker integration
- [ ] **`logcat`** (9 files / 1.3k LOC) — Android Logcat viewer
- [ ] **`scratch`** (6 files / 0.7k LOC) — Scratch files & scratch buffers
- [ ] **`macros`** (5 files / 0.7k LOC) — Record/play/save editor macros
- [ ] **`run-anything`** (4 files / 0.5k LOC) — Double-Ctrl Run Anything launcher
- [ ] **`dependencies`** (3 files / 0.5k LOC) — Package Search / Dependency upgrade UI
- [ ] **`libraries`** (2 files / 0.5k LOC) — External Libraries / SDK source browsing
- [ ] **`plots`** (4 files / 0.2k LOC) — Scientific / Python Plots tool window
- [ ] **`whats-new`** (4 files / 0.4k LOC) — What's New / Release Notes tab
- [ ] **`lsp-messages`** (1 file / 0.1k LOC) — LSP protocol inspector / message log

---

## Phase 8 — Tier 4 Language & Framework-Specific Features

- [ ] **`dotnet`** (23 files / 4.8k LOC) — Solution Explorer, NuGet, MSBuild/dotnet tooling, Aspire dashboard
- [ ] **`aspnet`** (4 files / 0.8k LOC) — ASP.NET endpoints/scaffolding
- [ ] **`unity`** (7 files / 1.0k LOC) — Unity editor connection, play/pause, logs
- [ ] **`graphql`** (7 files / 2.6k LOC) — GraphQL schema explorer & query runner
- [ ] **`cucumber`** (5 files / 2.1k LOC) — Cucumber/Gherkin step navigation & runner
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

- [x] **M1 (Daily Editor)**: Phases 0–4 + `project-tree`, `search`, `vcs`, `terminal`, `settings` → live in `lua/init.luau`
- [x] **M2 (Full Core IDE)**: Phase 5 complete (`run`, `debugger`, `code-insight`, `welcome`, `project-trust`, `settings`, `vcs`)
- [~] **M3 (Power Features)**: Phase 6 (`agents`, `github`, `database`, `http-client`, `services`/`build-tools`, `viewers`, `remote-dev` done; `plugins`, `deployment`, `mcp`, `templates` remaining)
- [ ] **M4 (Feature Parity & Retire WebView)**: Phases 7–8 + perf budgets (`pnpm perf` equivalent) + macOS/Linux/Windows backend decision
