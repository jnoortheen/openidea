# Frontend Port Guide — `src/` (React/Tauri WebView) → Native Shell (`nsh`)

Target stack: **[Native Shell (`longbridge/nsh`)](https://github.com/longbridge/nsh)** — Rust-first cross-platform native UI framework (AppKit on macOS, Win32/Direct2D on Windows, GTK4/GPUI on Linux, UIKit/Android on mobile; Apache-2.0) with QuickJS TSX views, `nsh/base` elements (`<Editor>`, `<Terminal>`, dock areas, tabs, dialogs, menus, toast stack, scrollbars), and `nshm` Rust native modules.

## Guiding Architecture

1. **Reuse existing Rust workspace crates via `nshm`**:
   - Expose `ide-host` (in-process for local desktop, or JSON-RPC via `openidea-server` for SSH/remote dev), `ide-core`, `ide-text`, `ide-syntax`, `ide-terminal`, `ide-search`, `ide-vcs`, `ide-lsp`, `ide-dap`, `ide-run`, etc. through a thin `nshm` crate (`crates/ide-nsh-host` or `nshm-openidea`).
   - Keep zero domain logic in TSX; reuse the exact command contracts and types from `src/bindings.ts`.
2. **Reuse `nsh/base` built-in IDE elements instead of hand-rolling primitives**:
   - **Code Editor**: Use `nsh/base` `<Editor>` (`nsh_base::editor()`), which already provides virtualized rendering, incremental syntax highlighting, multi-caret editing, folding, search, diagnostics, native IME, and accessibility.
   - **Terminal**: Use `nsh/base` `<Terminal />` wired directly to `term_spawn` / `term_write` / `term_resize` / `onOutput` channels.
   - **Workbench & Controls**: Use `nsh` core primitives (`View`, `Text`, `Image`, `Shader`) + `nsh/base` (`Button`, `Dialog`, `Tabs`, `NavStack`, `Scrollbar`, `ToastStack`, dock areas, menus, inputs) styled with OpenIDEA's Islands Light / Dark / Dark HC design tokens (`src/styles/tokens.css`).
3. **Reuse pure TypeScript logic from `src/`**:
   - Port pure-TS stores, IPC helpers, `src/bindings.ts` types, `when`-clause evaluator, action registry, keymap chords, and i18n catalogs (`src/platform/locales/text/*.json`) directly into the NSH TSX app instead of rewriting them in another language.
   - Strip browser-only dependencies (`document`/`window`, CSS Modules, CodeMirror 6, `xterm.js`, Tauri WebView APIs).

**Scale snapshot** (non-test `.ts`/`.tsx`/`.css` in `src/`):

- Core layers: **760 files / ~156.4k LOC** (`platform`, `styles`, `ui`, `editor`, `workbench`, `phone`)
- Feature modules: **58 features / 1,963 files / ~509.1k LOC** (`src/features/*`)

Legend: `[x]` done · `[~]` partial · `[ ]` not started.

---

## Phase 0 — NSH Workspace Scaffold & `nshm` Host Bridge

- [ ] **NSH App Scaffold (`nsh-ui/` or `app-nsh/`)**
  - [ ] Initialize NSH project (`nsh.toml`, TSX entry, Islands theme tokens, Tailwind/style config)
  - [ ] Verify desktop targets: macOS (AppKit), Windows (Win32/Direct2D), Linux (GTK4/GPUI)
  - [ ] Multi-window & native menu bar verification (Settings, Diff, Detached Editor, Clone, Remote Connect)
  - [ ] Asset pipeline for `src/ui/{expui,openidea,brands}/` SVGs and `src/platform/locales/text/*.json`
- [ ] **`nshm` Native Host Module (`crates/ide-nsh-host`)**
  - [ ] Local in-process `ide-host::Host` bridge (zero WebView, zero duplicate document buffers) + remote `openidea-server` JSON-RPC/SSH client mode
  - [ ] Typed `invoke(cmd, args)` matching `src/bindings.ts` command names and payload shapes (camelCase wire args)
  - [ ] Streaming channels (`onEvent`, `onOutput`, `onProgress`) + request cancellation (`RequestId` + `cancel_request`)
  - [ ] Desktop OS helpers: native open/save dialogs, clipboard, reveal in Finder/Explorer, open external URL, drag-and-drop file paths
  - [ ] CLI flags & packaging (`--project`, `--ssh`, `--attach`, standalone `.app` / installer packaging via `nsh`)

---

## Phase 1 — Platform Layer (`src/platform/`, `src/styles/` — 146 files / 25.8k LOC)

- [ ] **IPC & Events**: thin NSH adapter replacing `@tauri-apps/api` (`invoke`, `Channel`, `IdeEvent` listeners, `open_project` handshake)
- [ ] **Actions Registry**: port `src/platform/actions/` (stable action IDs, titles, categories, icons, `when` preconditions, search)
- [ ] **Keymap & Context Keys**: port `src/platform/keymaps/` + `when`-clause evaluator, multi-key chords, macOS/Windows/Linux defaults, user overrides
- [ ] **i18n / Text Catalog**: load `src/platform/locales/text/en.json` & `zh.json` with `{var}` interpolation and English fallback
- [ ] **Theme & Design Tokens**: map `src/styles/tokens.css` (Islands Light, Islands Dark, Dark HC, `--space-*`, zoom scaling, background image) to NSH theme tokens
- [ ] **Client & Project State**: persisted client state (theme, locale, zoom, recent projects, workspace layout) replacing `localStorage`

---

## Phase 2 — Design System Primitives (`src/ui/` → NSH Islands Kit)

- [ ] **Skin `nsh/base` Elements to Islands Light / Dark** ([nsh.dev/elements/](https://nsh.dev/elements/)):
  - [ ] Buttons (primary, secondary, ghost, icon button with tooltip & accessibility label)
  - [ ] Inputs, checkboxes, selects, sliders, chips, `kbd` badges, empty states
  - [ ] Tabs (icons, dirty dot, pin, tab color, overflow, close)
  - [ ] Virtualized Lists, Trees, and Data Tables (keyboard nav, drag-and-drop, context menus, `Scrollbar`)
  - [ ] Overlays: `Dialog`, `Menu`, popovers, command/picker popups, tooltips, `ToastStack`
  - [ ] Rich views: ANSI log viewer, Markdown renderer, SVG icon component (`expui/`, `openidea/`, `brands/` with `_dark` variants)

---

## Phase 3 — Workbench Shell & Auxiliary Windows (`src/workbench/`)

- [ ] **Contributions & Services**: port `src/workbench/contributions.ts` registries (tool windows, status bar widgets, background tasks, notifications, split editor groups, navigation history)
- [ ] **Workbench Layout**: Islands frame, Title Bar, left/right/bottom tool window stripe rails & resizable dock areas (`nsh/base` dock areas), split Editor Area, Status Bar
- [ ] **Title Bar**: Project switcher, Git branch widget, Back/Forward nav, Search Everywhere trigger, Run/Debug/Build toolbar, Split/Zen/Settings actions
- [ ] **Editor Area**: single & horizontal/vertical split groups, tabs (pin/dirty/color/close), breadcrumbs, custom editor kinds (`code`, `image`, `markdown`, `notebook`, `diff`)
- [ ] **View Modes**: `normal`, `zen`, `distraction_free`
- [ ] **Auxiliary Windows**: `settings`, `diff`, `clone`, `new-project`, `connect`, `deployment`, detached `editor`

---

## Phase 4 — Core Code Editor (`src/editor/` → `nsh/base` `<Editor>`)

- [ ] **Wire `<Editor>` to `ide-host` Documents (`doc_open`, `doc_change`, `doc_save`, `doc_close`)**:
  - [ ] UTF-16 coordinate alignment (`ide-core::text`), line-ending preservation, undo/redo, dirty state sync
  - [ ] Multi-cursor, folding, bracket matching, auto-indent, line comment toggle, duplicate line, in-buffer Find & Replace
  - [ ] Gutter: line numbers, clickable breakpoints, fold chevrons, VCS diff marks, diagnostic severity icons
- [ ] **LSP Overlays & Navigation**:
  - [ ] Diagnostics squiggles (`lsp_snapshot_diagnostics` + live push notifications)
  - [ ] Hover Markdown popover (`lsp_hover`), Completion popup (`lsp_completion`), Signature Help, Code Actions & Quick Fixes, Rename
  - [ ] Go to Definition / Declaration / Type / Implementations (`lsp_goto`) + Back/Forward cursor history

---

## Phase 5 — Tier 1 Core IDE Features (Daily-Driver Parity)

- [ ] **`project-tree`**: lazy directory tree, live filter, file-type SVG icons, create/rename/delete/drag-and-drop/context menu
- [ ] **`search`**: Search Everywhere (`Files`, `Classes`, `Symbols`, `Actions` via `find_files`/actions) + Find/Replace in Files (`search_start` streaming + cancel)
- [ ] **`vcs`**: Commit tool window (`vcs_status`, `vcs_commit`, staging, partial commit), Git log, branch switcher (`vcs_branch_info`/`vcs_branches`), inline/side-by-side Diff
- [ ] **`terminal`**: `nsh/base` `<Terminal />` wired to `term_spawn`, `term_write`, `term_resize`, multi-tab terminals, shell integration
- [ ] **`code-insight` / `problems`**: Problems tool window (file + workspace diagnostics, severity filters, quick-fix trigger, jump to line)
- [ ] **`run` & `debugger`**: Run config picker (`run_configs`), live ANSI output (`run_start`), DAP toolbar (`debug_start`/`debug_resume`/`debug_step`/`debug_stop`), Call Stack, Variables, Watches, Breakpoints
- [ ] **`settings`**: live searchable Settings window (Appearance/Theme/Zoom/Locale, Keymap, Editor, Languages, Tools & MCP, Plugins)
- [ ] **`welcome`**: Recent Projects switcher (`open_project`), Open Folder, Clone (`vcs_clone`), New Project (`scaffold_catalog`), Remote Dev
- [ ] **`project-trust`**: startup trust prompt, Safe Mode guard, persisted trust state

---

## Phase 6 — Tier 2 High-Value & AI / Cloud / Data Features

- [ ] **`agents`**: AI Agent sessions (`agent_providers`, `agent_create`, `agent_prompt`, streaming updates, diffs/approvals)
- [ ] **`github`**: Pull Requests (`gh_pr_list`), PR diff/review, Issues (`gh_api`)
- [ ] **`database`**: Data sources (`db_sources`), schema explorer, SQL console (`db_execute`), virtualized result grid
- [ ] **`http-client`**: `.http` request runner (`http_requests`, `http_execute`), environments, response/headers viewer
- [ ] **`services` & `build-tools`**: active runs (`run_list`), build model & output (`build_model`, `build_run`), Docker/Compose (`docker_*`)
- [ ] **`viewers`**: Image, Markdown, PDF, Hex, CSV, Archive viewers
- [ ] **`remote-dev` & `ssh`**: SSH host manager, `remote_connect`, `remote_bootstrap_list`, `remote_forwarded_ports`, DevContainers
- [ ] **`plugins`**: Installed plugins (`plugin_list`, `plugin_set_enabled`), Marketplace (`plugin_catalog`), WIT plugin UI contributions
- [ ] **`deployment`**: SFTP/FTP/Local server mappings, `deploy_compare`, `deploy_upload`, `deploy_download`, sync
- [ ] **`mcp`**: MCP server status (`mcp_server_status`), exposed tools (`mcp_server_tools`), permissions & config
- [ ] **`templates`**: New Project wizard (`scaffold_catalog`, `scaffold_create`), File & Live Templates

---

## Phase 7 — Tier 3 Productivity, Diagnostics & Specialized Tools

- [ ] **`vim`** — IdeaVim modal editing on `<Editor>`
- [ ] **`notebook`** — Jupyter `.ipynb` editor & runner (`notebook_*`)
- [ ] **`analysis`** — Code analysis, dependency matrix, structural inspect, metrics
- [ ] **`tools`** — External Tools, File Watchers, SDK/Tool downloads manager
- [ ] **`todo`** — TODO/FIXME tool window (`search_start` regex), custom patterns, pre-commit review
- [ ] **`coverage`** — Test coverage runner (`coverage_*`), gutter coverage bars, report tool window
- [ ] **`profiler`** — CPU/Memory profiler (`profiler_*`), flame graph / call tree viewer
- [ ] **`perf`** — IDE performance monitor, FPS/memory HUD, diagnostics dump
- [ ] **`color-preview`** — Inline color swatches & color picker integration
- [ ] **`logcat`** — Android Logcat viewer
- [ ] **`scratch`** — Scratch files & scratch buffers
- [ ] **`macros`** — Record/play/save editor macros
- [ ] **`run-anything`** — Double-Ctrl Run Anything launcher
- [ ] **`dependencies`** — Package Search / Dependency upgrade UI (`dependency_versions`)
- [ ] **`libraries`** — External Libraries / SDK source browsing
- [ ] **`plots`** — Scientific / Python Plots tool window
- [ ] **`whats-new`** — What's New / Release Notes tab
- [ ] **`lsp-messages`** — LSP servers & protocol inspector (`lsp_servers`)

---

## Phase 8 — Tier 4 Language & Framework-Specific Features

- [ ] **`dotnet` / `aspnet` / `unity`** — Solution Explorer, NuGet, MSBuild/dotnet tooling, ASP.NET endpoints, Unity integration
- [ ] **`graphql`** — GraphQL schema explorer & query runner
- [ ] **`cucumber`** — Cucumber/Gherkin step navigation (`cucumber_sources`) & runner
- [ ] **`python-packages` / `python-console` / `pytest` / `django` / `jinja`** — Python tooling, REPL, routes (`python_route_sources`)
- [ ] **`web` / `thymeleaf` / `jni` / `rails`** — HTML/CSS/JS tools, npm scripts, template & framework support

---

## Phase 9 — Mobile / Companion (Shared NSH Target)

- [ ] **`src/phone/`** — Target iOS/Android directly with NSH (sharing platform/IPC code with desktop)
- [ ] **`mobile-pairing`** — QR code pairing UI in desktop IDE to connect the phone companion

---

## Cutover & Verification Milestones

- [ ] **M0 (NSH Spike)**: `nshm` bridge + `open_project` + `<Editor>` + `<Terminal>` + `project-tree` running natively on macOS
- [ ] **M1 (Daily Editor)**: Phases 0–4 + `project-tree`, `search`, `vcs`, `terminal`, `settings`
- [ ] **M2 (Full Core IDE)**: Phase 5 complete (`run`, `debugger`, `code-insight`, `welcome`, `project-trust`)
- [ ] **M3 (Power Features)**: Phase 6 complete (`agents`, `github`, `database`, `http-client`, `services`, `viewers`, `remote-dev`, `plugins`, `deployment`, `mcp`, `templates`)
- [ ] **M4 (Feature Parity & Retire WebView)**: Phases 7–9 + memory/startup perf budgets across macOS, Windows, and Linux
