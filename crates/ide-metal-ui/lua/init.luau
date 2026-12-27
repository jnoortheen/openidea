-- OpenIDEA Metal + Luau Workbench (Phases 0–5)
-- Modular Islands UI backed by Rust platform, workbench, ide-text rope editor, and openidea-server RPC.
local UI = require("ui")
local Shell = require("workbench/shell")
local EditorView = require("editor/view")
local ProjectTree = require("features/project_tree")
local Vcs = require("features/vcs")
local Terminal = require("features/terminal")
local Problems = require("features/problems")
local RunDebug = require("features/run_debug")
local Search = require("features/search")
local Welcome = require("features/welcome")
local ProjectTrust = require("features/project_trust")
local Agents = require("features/agents")
local GitHub = require("features/github")
local Database = require("features/database")
local HttpClient = require("features/http_client")
local ServicesBuild = require("features/services_build")
local Todo = require("features/todo")
local LspInspector = require("features/lsp_inspector")
local Notebook = require("features/notebook")
local Languages = require("features/languages")
local Vim = require("features/vim")

-- Persistent state across hot-reloads
STATE.wb = STATE.wb or {}
STATE.mouse = STATE.mouse or { x = 0, y = 0, down = false, up = false, clicked = false, click_count = 1 }
STATE.project = STATE.project or {}
STATE.vcs = STATE.vcs or {}
STATE.terminal = STATE.terminal or {}
STATE.problems = STATE.problems or {}
STATE.run_debug = STATE.run_debug or {}
STATE.search = STATE.search or {}
STATE.welcome = STATE.welcome or { open = false }
STATE.trust = STATE.trust or { show_prompt = false, safe_mode = false }
STATE.agents = STATE.agents or {}
STATE.github = STATE.github or {}
STATE.database = STATE.database or {}
STATE.http_client = STATE.http_client or {}
STATE.services_build = STATE.services_build or {}
STATE.todo = STATE.todo or {}
STATE.lsp_inspector = STATE.lsp_inspector or {}
STATE.notebooks = STATE.notebooks or {}
STATE.languages = STATE.languages or {}
STATE.vim = STATE.vim or { enabled = false, mode = "normal" }
STATE.scratch_count = STATE.scratch_count or 0
STATE.macro = STATE.macro or { recording = false, events = {} }
STATE.editor_views = STATE.editor_views or {}
STATE.open_buf_ids = STATE.open_buf_ids or {}
STATE.doc_ids = STATE.doc_ids or {}

-- Ensure openidea-server has the project open for this window in --stdio mode.
if ide.server_info() ~= nil then
    local root = ide.project_root()
    if root and #root > 0 and STATE.project_opened ~= root then
        local _, err = ide.invoke("open_project", { path = root })
        if not err then
            STATE.project_opened = root
        end
    end
end
ProjectTrust.sync_context(STATE.trust)

local function detect_tab_kind(path)
    local ext = (path:match("%.([^.]+)$") or ""):lower()
    if ext == "png" or ext == "jpg" or ext == "jpeg" or ext == "webp" or ext == "gif" then
        return "image"
    elseif ext == "md" or ext == "mdx" then
        return "markdown"
    elseif ext == "ipynb" then
        return "notebook"
    end
    return "code"
end

local function refresh_diagnostics(buf_id, content)
    if ide.server_info() == nil or not buf_id then
        return
    end
    local text = content or ide.ed_text_for_save(buf_id)
    if not text then
        return
    end
    local res, err = ide.invoke("lsp_snapshot_diagnostics", {
        path = buf_id,
        text = text,
        request = ide.next_request_id(),
    })
    if err or type(res) ~= "table" then
        return
    end
    local mapped = {}
    for _, d in ipairs(res) do
        if type(d) == "table" and type(d.range) == "table" and type(d.range.start) == "table" then
            local sev = type(d.severity) == "string" and d.severity:lower() or "warning"
            local s_line = d.range.start.line or 0
            local s_col = d.range.start.col or 0
            local e_col = (d.range["end"] and d.range["end"].col) or (s_col + 1)
            table.insert(mapped, {
                line = s_line,
                start_col = s_col,
                end_col = math.max(s_col + 1, e_col),
                severity = sev,
                message = d.message or "",
            })
        end
    end
    ide.ed_set_diagnostics(buf_id, mapped)
end

local function open_file(path)
    if not path or #path == 0 then
        return
    end
    local full = path
    if full:sub(1, 1) ~= "/" then
        full = ide.project_root() .. "/" .. full
    end
    local kind = detect_tab_kind(full)
    local title = full:match("([^/]+)$") or full
    if kind == "code" then
        if not ide.ed_info(full) then
            local content, err = ide.read_file(full)
            if err then
                ide.wb_notify("error", "Open failed", tostring(err))
                return
            end
            ide.ed_open(full, full, content or "")
            table.insert(STATE.open_buf_ids, full)
            if ide.server_info() ~= nil then
                local doc_res, doc_err = ide.invoke("doc_open", { path = full })
                if not doc_err and type(doc_res) == "table" and doc_res.id then
                    STATE.doc_ids[full] = doc_res.id
                end
                refresh_diagnostics(full, content or "")
            end
        end
        STATE.editor_views[full] = STATE.editor_views[full] or {
            scroll_y = 0,
            scroll_x = 0,
            find_open = false,
            find_input = { value = "", focused = false },
        }
    end
    ide.wb_open_tab({ id = full, path = full, title = title, kind = kind })
    ide.set_window_title(title .. " — OpenIDEA Metal")
    ide.ctx_set("editorFocus", kind == "code")
end

local function active_buf_id()
    local snap = ide.wb_snapshot()
    for _, g in ipairs(snap.groups or {}) do
        if g.id == snap.active_group_id and g.active_tab_id then
            return g.active_tab_id
        end
    end
    return nil
end

local function save_active_file()
    local id = active_buf_id()
    if not id then
        return
    end
    local text = ide.ed_text_for_save(id)
    if not text then
        return
    end
    local ok, err = ide.write_file(id, text)
    if ok then
        ide.ed_mark_saved(id)
        ide.wb_notify("info", "Saved", id:match("([^/]+)$") or id)
        refresh_diagnostics(id, text)
    else
        ide.wb_notify("error", "Save failed", tostring(err))
    end
end

local function run_action(action_id, payload)
    if action_id == "search.quickOpen" then
        Search.open(STATE.search, "files")
    elseif action_id == "search.actions" then
        Search.open(STATE.search, "actions")
    elseif action_id == "search.findInFiles" then
        Search.open(STATE.search, "text")
    elseif action_id == "file.save" then
        save_active_file()
    elseif action_id == "file.openDialog" then
        local paths = ide.open_file_dialog({ title = "Open File", directory = ide.project_root(), multiple = true })
        for _, p in ipairs(paths or {}) do
            open_file(p)
        end
    elseif action_id == "editor.closeTab" then
        local id = active_buf_id()
        if id then
            ide.wb_close_tab(id)
            ide.ed_close(id)
            STATE.editor_views[id] = nil
            local doc_id = STATE.doc_ids[id]
            if doc_id then
                ide.invoke("doc_close", { doc = doc_id })
                STATE.doc_ids[id] = nil
            end
            for i = #STATE.open_buf_ids, 1, -1 do
                if STATE.open_buf_ids[i] == id then
                    table.remove(STATE.open_buf_ids, i)
                end
            end
        end
    elseif action_id == "editor.find" then
        local id = active_buf_id()
        if id and STATE.editor_views[id] then
            local vs = STATE.editor_views[id]
            vs.find_open = not vs.find_open
            vs.find_input.focused = vs.find_open
        end
    elseif action_id == "editor.undo" then
        local id = active_buf_id()
        if id then
            ide.ed_undo(id)
        end
    elseif action_id == "editor.redo" then
        local id = active_buf_id()
        if id then
            ide.ed_redo(id)
        end
    elseif action_id == "editor.toggleComment" then
        local id = active_buf_id()
        if id then
            ide.ed_toggle_comment(id)
        end
    elseif action_id == "editor.duplicateLine" then
        local id = active_buf_id()
        if id then
            ide.ed_duplicate_line(id)
        end
    elseif action_id == "editor.selectAll" then
        local id = active_buf_id()
        if id then
            ide.ed_select_all(id)
        end
    elseif action_id == "editor.copy" then
        local id = active_buf_id()
        if id then
            local sel = ide.ed_selected_text(id)
            if sel and #sel > 0 then
                ide.clipboard_set(sel)
            end
        end
    elseif action_id == "editor.cut" then
        local id = active_buf_id()
        if id then
            local sel = ide.ed_selected_text(id)
            if sel and #sel > 0 then
                ide.clipboard_set(sel)
                ide.ed_backspace(id)
            end
        end
    elseif action_id == "editor.paste" then
        local id = active_buf_id()
        if id then
            local clip = ide.clipboard_get()
            if clip and #clip > 0 then
                ide.ed_insert(id, clip)
            end
        end
    elseif action_id == "editor.gotoDefinition" then
        local id = active_buf_id()
        local doc_id = id and STATE.doc_ids[id]
        local info = id and ide.ed_info(id)
        if doc_id and info and info.cursors and info.cursors[1] then
            local c = info.cursors[1].head
            local locs, err = ide.invoke("lsp_goto", {
                doc = doc_id,
                pos = { line = c.line, col = c.col },
                kind = "definition",
                exact = nil,
            })
            if not err and type(locs) == "table" and locs[1] and locs[1].path then
                local loc = locs[1]
                open_file(loc.path)
                local target = loc.path:sub(1, 1) == "/" and loc.path or (ide.project_root() .. "/" .. loc.path)
                if type(loc.range) == "table" and type(loc.range.start) == "table" then
                    ide.ed_set_cursor(target, loc.range.start.line or 0, loc.range.start.col or 0, false)
                end
            else
                ide.wb_notify("info", "Go to Definition", "No definition found")
            end
        end
    elseif action_id == "editor.hover" then
        local id = active_buf_id()
        local doc_id = id and STATE.doc_ids[id]
        local info = id and ide.ed_info(id)
        if doc_id and info and info.cursors and info.cursors[1] and STATE.editor_views[id] then
            local c = info.cursors[1].head
            local res, err = ide.invoke("lsp_hover", {
                request = ide.next_request_id(),
                doc = doc_id,
                pos = { line = c.line, col = c.col },
            })
            if not err and type(res) == "table" and res.markdown then
                STATE.editor_views[id].hover = {
                    x = math.max(80, STATE.mouse.x),
                    y = math.max(80, STATE.mouse.y),
                    markdown = res.markdown,
                }
            end
        end
    elseif action_id == "editor.completion" then
        local id = active_buf_id()
        local info = id and ide.ed_info(id)
        if id and info and info.cursors and info.cursors[1] and STATE.editor_views[id] then
            local c = info.cursors[1].head
            local text = ide.ed_text_for_save(id) or ""
            local res, err = ide.invoke("lsp_snapshot_completion", {
                path = id,
                text = text,
                pos = { line = c.line, col = c.col },
                request = ide.next_request_id(),
            })
            if not err and type(res) == "table" and #res > 0 then
                local items = {}
                for _, it in ipairs(res) do
                    if type(it) == "table" and it.label then
                        table.insert(items, {
                            id = it.label,
                            label = it.label,
                            secondary = it.detail or it.labelDescription or "",
                            insert_text = it.insertText or it.label,
                        })
                    end
                end
                if #items > 0 then
                    STATE.editor_views[id].completions = {
                        items = items,
                        state = { scroll_y = 0, selected_index = 1 },
                    }
                end
            end
        end
    elseif action_id == "toolwindow.vcs.toggle" then
        ide.wb_toggle_tool_window("vcs")
        Vcs.refresh(STATE.vcs)
    elseif action_id == "toolwindow.terminal.toggle" then
        ide.wb_toggle_tool_window("terminal")
        Terminal.ensure_started(STATE.terminal)
    elseif action_id == "toolwindow.problems.toggle" then
        ide.wb_toggle_tool_window("problems")
    elseif action_id == "toolwindow.run.toggle" then
        ide.wb_toggle_tool_window("run")
    elseif action_id == "toolwindow.run.start" then
        STATE.run_debug.mode = "run"
        ide.wb_toggle_tool_window("run")
    elseif action_id == "toolwindow.debug.toggle" then
        STATE.run_debug.mode = "debug"
        ide.wb_toggle_tool_window("run")
    elseif action_id == "theme.toggle" then
        ide.theme_set(ide.theme_is_dark() and "light" or "dark")
    elseif action_id == "settings.open" then
        Shell.open_aux_window("settings")
    elseif action_id == "vcs.clone" then
        Shell.open_aux_window("clone")
    elseif action_id == "remote.connect" then
        Shell.open_aux_window("connect")
    elseif action_id == "project.newProject" then
        Shell.open_aux_window("new-project")
    elseif action_id == "deploy.open" then
        Shell.open_aux_window("deployment")
    elseif action_id == "vim.toggle" then
        Vim.toggle(STATE.vim)
    elseif action_id == "scratch.new" then
        STATE.scratch_count = (STATE.scratch_count or 0) + 1
        local sid = "scratch://" .. tostring(STATE.scratch_count) .. ".txt"
        local title = "scratch_" .. tostring(STATE.scratch_count) .. ".txt"
        ide.ed_open(sid, title, "")
        table.insert(STATE.open_buf_ids, sid)
        STATE.editor_views[sid] = { scroll_y = 0, scroll_x = 0, find_open = false, find_input = { value = "", focused = false } }
        ide.wb_open_tab({ id = sid, path = sid, title = title, kind = "code" })
    elseif action_id == "macro.toggleRecord" then
        STATE.macro.recording = not STATE.macro.recording
        if STATE.macro.recording then
            STATE.macro.events = {}
            ide.wb_notify("info", "Macro", "Recording macro...")
        else
            ide.wb_notify("info", "Macro", "Recorded " .. tostring(#STATE.macro.events) .. " keystrokes")
        end
    elseif action_id == "macro.play" then
        local id = active_buf_id()
        if id and #STATE.macro.events > 0 then
            for _, mev in ipairs(STATE.macro.events) do
                if mev.key_code == 36 then
                    ide.ed_newline(id)
                elseif mev.key_code == 51 then
                    ide.ed_backspace(id)
                elseif mev.text and #mev.text > 0 then
                    ide.ed_insert(id, mev.text)
                end
            end
        end
    elseif action_id == "welcome.toggle" then
        STATE.welcome.open = not STATE.welcome.open
    elseif action_id == "welcome.close" then
        STATE.welcome.open = false
    elseif action_id == "welcome.openProject" then
        STATE.welcome.open = false
        if type(payload) == "string" and #payload > 0 then
            local _, err = ide.invoke("open_project", { path = payload })
            if not err then
                STATE.project_opened = payload
                STATE.project.roots = nil
                Vcs.refresh(STATE.vcs)
                ide.wb_notify("info", "Project Opened", payload:match("([^/]+)$") or payload)
            else
                ide.wb_notify("error", "Open Project Failed", tostring(err))
            end
        end
    elseif action_id == "project.trustPrompt" then
        STATE.trust.show_prompt = true
    elseif action_id == "toolwindow.agents.toggle" then
        ide.wb_toggle_tool_window("agents")
    elseif action_id == "toolwindow.github.toggle" then
        ide.wb_toggle_tool_window("github")
    elseif action_id == "toolwindow.database.toggle" then
        ide.wb_toggle_tool_window("database")
    elseif action_id == "toolwindow.http.toggle" then
        ide.wb_toggle_tool_window("http")
    elseif action_id == "toolwindow.services.toggle" then
        ide.wb_toggle_tool_window("services")
    end
end

-- One-time registration of actions, extra keybindings, and native macOS menu bar
if not STATE.initialized then
    STATE.initialized = true
    local core_actions = {
        { id = "search.quickOpen", title = "Go to File...", category = "Navigate" },
        { id = "search.actions", title = "Search Actions...", category = "Navigate" },
        { id = "search.findInFiles", title = "Find in Files...", category = "Search" },
        { id = "file.openDialog", title = "Open File...", category = "File" },
        { id = "file.save", title = "Save File", category = "File" },
        { id = "editor.closeTab", title = "Close Active Tab", category = "Editor" },
        { id = "editor.find", title = "Find in File", category = "Editor" },
        { id = "editor.undo", title = "Undo", category = "Edit" },
        { id = "editor.redo", title = "Redo", category = "Edit" },
        { id = "editor.toggleComment", title = "Toggle Line Comment", category = "Edit" },
        { id = "editor.duplicateLine", title = "Duplicate Line", category = "Edit" },
        { id = "editor.gotoDefinition", title = "Go to Definition", category = "Navigate" },
        { id = "editor.hover", title = "Show Quick Documentation (Hover)", category = "Navigate" },
        { id = "editor.completion", title = "Trigger Code Completion", category = "Edit" },
        { id = "toolwindow.vcs.toggle", title = "Toggle Commit Tool Window", category = "View" },
        { id = "toolwindow.terminal.toggle", title = "Toggle Terminal", category = "View" },
        { id = "toolwindow.problems.toggle", title = "Toggle Problems", category = "View" },
        { id = "toolwindow.run.toggle", title = "Toggle Run / Debug", category = "Run" },
        { id = "theme.toggle", title = "Toggle Light / Dark Theme", category = "Appearance" },
        { id = "settings.open", title = "Open Settings...", category = "Preferences" },
        { id = "vcs.clone", title = "Clone Repository...", category = "VCS" },
        { id = "remote.connect", title = "Connect to Remote Host...", category = "Remote" },
        { id = "project.newProject", title = "New Project from Template...", category = "File" },
        { id = "deploy.open", title = "Deployment Sync & Upload...", category = "Tools" },
        { id = "vim.toggle", title = "Toggle IdeaVim Modal Editing", category = "Editor" },
        { id = "scratch.new", title = "New Scratch Buffer", category = "File" },
        { id = "macro.toggleRecord", title = "Start / Stop Macro Recording", category = "Edit" },
        { id = "macro.play", title = "Play Last Recorded Macro", category = "Edit" },
        { id = "welcome.toggle", title = "Toggle Welcome Screen", category = "View" },
        { id = "project.trustPrompt", title = "Manage Project Trust...", category = "Security" },
        { id = "toolwindow.agents.toggle", title = "Toggle AI Agents", category = "AI" },
        { id = "toolwindow.github.toggle", title = "Toggle GitHub Pull Requests", category = "VCS" },
        { id = "toolwindow.database.toggle", title = "Toggle Database Console", category = "Database" },
        { id = "toolwindow.http.toggle", title = "Toggle HTTP Client", category = "Tools" },
        { id = "toolwindow.services.toggle", title = "Toggle Services & Build Tools", category = "Tools" },
    }
    for _, a in ipairs(core_actions) do
        ide.action_register(a)
    end
    ide.keymap_bind("Cmd+O", "file.openDialog")
    ide.keymap_bind("Cmd+Z", "editor.undo")
    ide.keymap_bind("Cmd+Shift+Z", "editor.redo")
    ide.keymap_bind("Cmd+/", "editor.toggleComment")
    ide.keymap_bind("Cmd+D", "editor.duplicateLine")
    ide.keymap_bind("Cmd+A", "editor.selectAll")
    ide.keymap_bind("Cmd+C", "editor.copy")
    ide.keymap_bind("Cmd+X", "editor.cut")
    ide.keymap_bind("Cmd+V", "editor.paste")
    ide.keymap_bind("Cmd+B", "editor.gotoDefinition")
    ide.keymap_bind("Ctrl+Space", "editor.completion")

    ide.set_menu_bar({
        {
            title = "File",
            submenu = {
                { id = "project.newProject", title = "New Project..." },
                { id = "file.openDialog", title = "Open...", key = "o", cmd = true },
                { id = "file.save", title = "Save", key = "s", cmd = true },
                { separator = true },
                { id = "settings.open", title = "Settings...", key = ",", cmd = true },
                { id = "vcs.clone", title = "Clone Repository..." },
                { id = "remote.connect", title = "Remote Development..." },
                { id = "deploy.open", title = "Deployment..." },
            },
        },
        {
            title = "Edit",
            submenu = {
                { id = "editor.undo", title = "Undo", key = "z", cmd = true },
                { id = "editor.redo", title = "Redo", key = "z", cmd = true, shift = true },
                { separator = true },
                { id = "editor.find", title = "Find", key = "f", cmd = true },
                { id = "search.findInFiles", title = "Find in Files", key = "f", cmd = true, shift = true },
                { id = "editor.toggleComment", title = "Toggle Line Comment", key = "/", cmd = true },
            },
        },
        {
            title = "View",
            submenu = {
                { id = "search.quickOpen", title = "Go to File...", key = "p", cmd = true },
                { id = "search.actions", title = "Command Palette...", key = "a", cmd = true, shift = true },
                { separator = true },
                { id = "toolwindow.vcs.toggle", title = "Commit", key = "g", cmd = true },
                { id = "toolwindow.terminal.toggle", title = "Terminal", key = "j", cmd = true },
                { id = "toolwindow.problems.toggle", title = "Problems" },
                { id = "toolwindow.run.toggle", title = "Run & Debug" },
                { separator = true },
                { id = "theme.toggle", title = "Toggle Light / Dark Theme", key = "t", cmd = true },
            },
        },
    })
end

local function drain_server_events()
    local events = ide.poll_events() or {}
    for _, ev in ipairs(events) do
        if ev.method == "channel" and type(ev.params) == "table" then
            local cid = ev.params.id
            local payload = ev.params.data
            if cid and STATE.terminal.channel_id == cid and type(payload) == "string" then
                Terminal.append_output(STATE.terminal, payload)
            elseif cid and STATE.search.search_channel == cid and type(payload) == "table" then
                if payload.type == "file" and type(payload.file) == "table" then
                    local fpath = payload.file.path or payload.file.relPath
                    local rel = payload.file.relPath or fpath
                    if fpath then
                        for _, m in ipairs(payload.file.matches or {}) do
                            local line_num = m.line or 0
                            table.insert(STATE.search.items, {
                                id = fpath .. ":" .. tostring(line_num),
                                label = (rel:match("([^/]+)$") or rel) .. ":" .. tostring(line_num + 1),
                                secondary = m.text or rel,
                                path = fpath,
                                line = line_num,
                                kind = "file",
                            })
                        end
                    end
                end
            elseif cid and STATE.todo.channel_id == cid and type(payload) == "table" then
                if payload.type == "file" and type(payload.file) == "table" then
                    local fpath = payload.file.path or payload.file.relPath
                    local rel = payload.file.relPath or fpath
                    if fpath then
                        STATE.todo.items = STATE.todo.items or {}
                        for _, m in ipairs(payload.file.matches or {}) do
                            local line_num = m.line or 0
                            table.insert(STATE.todo.items, {
                                id = fpath .. ":" .. tostring(line_num),
                                label = (rel:match("([^/]+)$") or rel) .. ":" .. tostring(line_num + 1),
                                secondary = m.text or rel,
                                path = fpath,
                                line = line_num,
                            })
                        end
                    end
                end
            elseif cid and STATE.services_build.build_channel == cid then
                local text = type(payload) == "table" and (payload.message or payload.line or payload.data) or payload
                if type(text) == "string" and #text > 0 then
                    STATE.services_build.build_lines = STATE.services_build.build_lines or {}
                    table.insert(STATE.services_build.build_lines, text)
                end
            elseif cid and STATE.run_debug.channel_id == cid then
                local text = type(payload) == "table" and (payload.data or payload.text) or payload
                if type(text) == "string" and #text > 0 then
                    STATE.run_debug.output_lines = STATE.run_debug.output_lines or {}
                    for part in (text .. "\n"):gmatch("(.-)\n") do
                        if #part > 0 then
                            table.insert(STATE.run_debug.output_lines, part)
                        end
                    end
                end
            end
        end
    end
end

function on_event(ev)
    if ev.type == "mouse_move" then
        STATE.mouse.x, STATE.mouse.y = ev.x, ev.y
    elseif ev.type == "mouse_down" then
        STATE.mouse.x, STATE.mouse.y = ev.x, ev.y
        STATE.mouse.down = true
        STATE.mouse.clicked = true
        STATE.mouse.click_count = ev.click_count or 1
        STATE.mouse.shift = ev.shift
        STATE.mouse.alt = ev.alt
        local tr = STATE.terminal.last_rect
        STATE.terminal.focused = (tr ~= nil and UI.hit(ev.x, ev.y, tr.x, tr.y, tr.w, tr.h))
    elseif ev.type == "mouse_up" then
        STATE.mouse.up = true
        STATE.mouse.down = false
    elseif ev.type == "mouse_drag" then
        STATE.mouse.x, STATE.mouse.y = ev.x, ev.y
    elseif ev.type == "scroll" then
        local delta = -ev.dy * 2.0
        local pr = STATE.project.last_rect
        if pr and UI.hit(ev.x, ev.y, pr.x, pr.y, pr.w, pr.h) and STATE.project.tree then
            STATE.project.tree.scroll_y = math.max(0, (STATE.project.tree.scroll_y or 0) + delta)
        else
            local id = active_buf_id()
            if id and STATE.editor_views[id] then
                STATE.editor_views[id].scroll_y = math.max(0, (STATE.editor_views[id].scroll_y or 0) + delta)
            end
        end
    elseif ev.type == "menu_action" then
        run_action(ev.id)
    elseif ev.type == "files_dropped" then
        for _, p in ipairs(ev.paths or {}) do
            open_file(p)
        end
    elseif ev.type == "key_down" then
        if Search.handle_key(STATE.search, ev, function(item)
            if item.kind == "action" then
                run_action(item.id)
            elseif item.path then
                open_file(item.path)
                if item.line then
                    local full = item.path:sub(1, 1) == "/" and item.path or (ide.project_root() .. "/" .. item.path)
                    ide.ed_set_cursor(full, item.line, 0, false)
                end
            end
        end) then
            return
        end

        local km = ide.keymap_dispatch(ev)
        if km and km.status == "matched" and km.action_id then
            run_action(km.action_id)
            return
        end

        -- Route typing to focused inline find / VCS commit / project filter / active editor
        local id = active_buf_id()
        if id and STATE.editor_views[id] and STATE.editor_views[id].find_open and STATE.editor_views[id].find_input.focused then
            if ev.key_code == 53 then
                STATE.editor_views[id].find_open = false
            else
                UI.input_handle_key(STATE.editor_views[id].find_input, ev)
            end
            return
        end
        if STATE.vcs.commit_msg and STATE.vcs.commit_msg.focused then
            UI.input_handle_key(STATE.vcs.commit_msg, ev)
            return
        end
        if STATE.project.filter and STATE.project.filter.focused then
            UI.input_handle_key(STATE.project.filter, ev)
            return
        end
        if STATE.agents.prompt and STATE.agents.prompt.focused then
            if ev.key_code == 36 then
                Agents.send_prompt(STATE.agents)
            else
                UI.input_handle_key(STATE.agents.prompt, ev)
            end
            return
        end
        if STATE.database.query and STATE.database.query.focused then
            UI.input_handle_key(STATE.database.query, ev)
            return
        end
        if STATE.http_client.url and STATE.http_client.url.focused then
            UI.input_handle_key(STATE.http_client.url, ev)
            return
        end
        if STATE.terminal.focused and STATE.terminal.term_id then
            if ev.ctrl and ev.text and ev.text:lower() == "c" then
                Terminal.send_input(STATE.terminal, "\x03")
            elseif ev.key_code == 36 then
                Terminal.send_input(STATE.terminal, "\r")
            elseif ev.key_code == 51 then
                Terminal.send_input(STATE.terminal, "\x7f")
            elseif ev.key_code == 48 then
                Terminal.send_input(STATE.terminal, "\t")
            elseif ev.text and #ev.text > 0 and not ev.cmd then
                Terminal.send_input(STATE.terminal, ev.text)
            end
            return
        end

        if id and ide.ed_info(id) then
            local vs = STATE.editor_views[id]
            if vs and vs.completions and #vs.completions.items > 0 then
                if ev.key_code == 53 then -- Escape
                    vs.completions = nil
                    return
                elseif ev.key_code == 125 then -- Down
                    vs.completions.state.selected_index = math.min(#vs.completions.items, (vs.completions.state.selected_index or 1) + 1)
                    return
                elseif ev.key_code == 126 then -- Up
                    vs.completions.state.selected_index = math.max(1, (vs.completions.state.selected_index or 1) - 1)
                    return
                elseif ev.key_code == 36 then -- Enter
                    local chosen = vs.completions.items[vs.completions.state.selected_index or 1]
                    if chosen and (chosen.insert_text or chosen.label) then
                        ide.ed_insert(id, chosen.insert_text or chosen.label)
                    end
                    vs.completions = nil
                    return
                end
            end
            if vs and vs.hover and ev.key_code == 53 then
                vs.hover = nil
                return
            end
            if Vim.handle_key(STATE.vim, id, ev) then
                return
            end
            if STATE.macro.recording then
                table.insert(STATE.macro.events, { key_code = ev.key_code, text = ev.text })
            end
            if ev.key_code == 36 then -- Enter
                ide.ed_newline(id)
            elseif ev.key_code == 48 then -- Tab
                ide.ed_insert(id, "    ")
            elseif ev.key_code == 51 then -- Backspace
                ide.ed_backspace(id)
            elseif ev.key_code == 117 then -- Forward Delete
                ide.ed_delete_forward(id)
            elseif ev.key_code == 123 then -- Left
                ide.ed_move_cursor(id, ev.cmd and "home" or "left", ev.shift == true)
            elseif ev.key_code == 124 then -- Right
                ide.ed_move_cursor(id, ev.cmd and "end" or "right", ev.shift == true)
            elseif ev.key_code == 126 then -- Up
                ide.ed_move_cursor(id, ev.cmd and "doc_start" or "up", ev.shift == true)
            elseif ev.key_code == 125 then -- Down
                ide.ed_move_cursor(id, ev.cmd and "doc_end" or "down", ev.shift == true)
            elseif ev.text and #ev.text > 0 and not ev.cmd and not ev.ctrl then
                ide.ed_insert(id, ev.text)
            end
        end
    end
end

function render(ctx)
    drain_server_events()

    local id = active_buf_id()
    if id then
        local info = ide.ed_info(id)
        if info then
            ide.wb_set_tab_dirty(id, info.dirty == true)
        end
        if info and info.cursors and info.cursors[1] then
            local c = info.cursors[1].head
            ide.wb_set_status_widget({
                id = "cursor",
                text = "Ln " .. tostring(c.line + 1) .. ", Col " .. tostring(c.col + 1),
                align_right = true,
                priority = 10,
            })
            ide.wb_set_status_widget({
                id = "lang",
                text = (STATE.vim.enabled and ("VIM:" .. STATE.vim.mode:upper() .. "  ·  ") or "")
                    .. info.language .. "  ·  " .. info.line_ending:upper() .. "  ·  UTF-8",
                align_right = true,
                priority = 20,
            })
        end
    end

    local server_info = ide.server_info()
    Shell.render(ctx, STATE.wb, {
        branch = STATE.vcs.branch or "main",
        connected = server_info ~= nil,
    }, {
        render_tool_window = function(tw_id, rect, mouse)
            if tw_id == "project" then
                ProjectTree.render(rect, STATE.project, open_file, mouse)
            elseif tw_id == "vcs" then
                Vcs.render(rect, STATE.vcs, open_file, mouse)
            elseif tw_id == "terminal" then
                Terminal.render(rect, STATE.terminal, mouse)
            elseif tw_id == "problems" then
                Problems.render(rect, STATE.problems, STATE.open_buf_ids, function(buf_id, line, col)
                    open_file(buf_id)
                    ide.ed_set_cursor(buf_id, line, col, false)
                end, mouse)
            elseif tw_id == "run" then
                RunDebug.render(rect, STATE.run_debug, mouse)
            elseif tw_id == "agents" then
                Agents.render(rect, STATE.agents, mouse)
            elseif tw_id == "github" then
                GitHub.render(rect, STATE.github, mouse)
            elseif tw_id == "database" then
                Database.render(rect, STATE.database, mouse)
            elseif tw_id == "http" then
                HttpClient.render(rect, STATE.http_client, mouse)
            elseif tw_id == "services" then
                ServicesBuild.render(rect, STATE.services_build, mouse)
            elseif tw_id == "todo" then
                Todo.render(rect, STATE.todo, function(path, line)
                    open_file(path)
                    local full = path:sub(1, 1) == "/" and path or (ide.project_root() .. "/" .. path)
                    ide.ed_set_cursor(full, line, 0, false)
                end, mouse)
            elseif tw_id == "lsp" then
                LspInspector.render(rect, STATE.lsp_inspector, #STATE.open_buf_ids, mouse)
            elseif tw_id == "languages" then
                local cur_id = active_buf_id()
                Languages.render(rect, STATE.languages, cur_id and STATE.doc_ids[cur_id] or nil, open_file, mouse)
            else
                UI.empty_state(rect.x, rect.y, rect.w, rect.h, tw_id, nil)
            end
        end,
        render_editor = function(rect, tab)
            if tab.kind == "notebook" then
                STATE.notebooks[tab.id] = STATE.notebooks[tab.id] or {}
                Notebook.render(rect, tab.path, STATE.notebooks[tab.id], STATE.mouse)
                return
            end
            local vs = STATE.editor_views[tab.id] or { scroll_y = 0, scroll_x = 0 }
            STATE.editor_views[tab.id] = vs
            EditorView.render(rect, tab.id, vs, STATE.mouse)
        end,
        on_action = run_action,
    }, STATE.mouse)

    Search.render(ctx.width, ctx.height, STATE.search, function(item)
        if item.kind == "action" then
            run_action(item.id)
        elseif item.path then
            open_file(item.path)
            if item.line then
                local full = item.path:sub(1, 1) == "/" and item.path or (ide.project_root() .. "/" .. item.path)
                ide.ed_set_cursor(full, item.line, 0, false)
            end
        end
    end, STATE.mouse)

    if STATE.welcome.open then
        Welcome.render({ x = 0, y = 0, w = ctx.width, h = ctx.height }, STATE.welcome, run_action, STATE.mouse)
    end
    ProjectTrust.render_prompt(ctx.width, ctx.height, STATE.trust, STATE.mouse)

    -- Clear single-frame edge triggers
    STATE.mouse.clicked = false
    STATE.mouse.up = false
end
