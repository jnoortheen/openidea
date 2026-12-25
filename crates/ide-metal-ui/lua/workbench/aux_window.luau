-- Unified Auxiliary Window Entry Point (Settings, Diff, Clone, New Project, Connect, Deployment, Detached Editor)
local UI = require("ui")

STATE.mouse = STATE.mouse or { x = 0, y = 0, down = false, up = false, clicked = false }
STATE.settings_tree = STATE.settings_tree or { scroll_y = 0, selected_index = 1 }
STATE.search_input = STATE.search_input or { value = "", focused = false }
STATE.clone_url = STATE.clone_url or { value = "", focused = true }
STATE.clone_dest = STATE.clone_dest or { value = (ide.project_root() or "") .. "/cloned-repo", focused = false }
STATE.clone_status = STATE.clone_status or ""
STATE.ssh_host = STATE.ssh_host or { value = "", focused = true }
STATE.ssh_path = STATE.ssh_path or { value = "~", focused = false }
STATE.remote = STATE.remote or { loaded = false, current = nil, ports = {}, entries = {}, list = { scroll_y = 0, selected_index = 1 }, status = "" }
STATE.deploy = STATE.deploy or { entries = {}, list = { scroll_y = 0, selected_index = 1 }, status = "Click Compare to inspect remote differences." }
STATE.templates = STATE.templates or { loaded = false, items = {}, list = { scroll_y = 0, selected_index = 1 }, name_input = { value = "my-project", focused = false }, status = "" }
STATE.zoom_slider = STATE.zoom_slider or { dragging = false }
STATE.mcp = STATE.mcp or { loaded = false, status = nil, tools = {}, list = { scroll_y = 0, selected_index = 1 } }
STATE.plugins = STATE.plugins or { loaded = false, items = {}, list = { scroll_y = 0, selected_index = 1 } }

local function refresh_mcp()
    STATE.mcp.loaded = true
    local st, err = ide.invoke("mcp_server_status", {})
    STATE.mcp.status = (not err and type(st) == "table") and st or nil
    STATE.mcp.error = err and tostring(err) or nil
    local probe, perr = ide.invoke("mcp_server_tools", {})
    local tools = {}
    if not perr and type(probe) == "table" and type(probe.tools) == "table" then
        for _, t in ipairs(probe.tools) do
            table.insert(tools, {
                id = tostring(t.name or ""),
                label = tostring(t.name or ""),
                secondary = tostring(t.description or ""),
            })
        end
    end
    STATE.mcp.tools = tools
end

local function refresh_plugins()
    STATE.plugins.loaded = true
    local snap, err = ide.invoke("plugin_list", {})
    STATE.plugins.error = err and tostring(err) or nil
    local items = {}
    if not err and type(snap) == "table" and type(snap.plugins) == "table" then
        for _, pl in ipairs(snap.plugins) do
            table.insert(items, {
                id = tostring(pl.id or ""),
                label = tostring(pl.name or pl.id or ""),
                secondary = tostring(pl.version or "") .. (pl.description and (" · " .. tostring(pl.description)) or ""),
                badge = pl.enabled and "ON" or "OFF",
                enabled = pl.enabled == true,
            })
        end
    end
    STATE.plugins.items = items
end

local SETTINGS_CATEGORIES = {
    { id = "appearance", label = "Appearance & Behavior", icon = "general/settings" },
    { id = "keymap", label = "Keymap" },
    { id = "editor", label = "Editor" },
    { id = "languages", label = "Languages & Frameworks" },
    { id = "tools", label = "Tools & MCP" },
    { id = "plugins", label = "Plugins" },
}

function on_event(ev)
    if ev.type == "mouse_move" or ev.type == "mouse_drag" then
        STATE.mouse.x, STATE.mouse.y = ev.x, ev.y
    elseif ev.type == "mouse_down" then
        STATE.mouse.x, STATE.mouse.y = ev.x, ev.y
        STATE.mouse.down = true
        STATE.mouse.clicked = true
        STATE.mouse.click_count = ev.click_count or 1
    elseif ev.type == "mouse_up" then
        STATE.mouse.up = true
        STATE.mouse.down = false
    elseif ev.type == "key_down" then
        if ev.key_code == 53 then -- Escape closes auxiliary window
            ide.close_window(WINDOW_ID or "aux")
            return
        end
        UI.input_handle_key(STATE.search_input, ev)
        UI.input_handle_key(STATE.clone_url, ev)
        UI.input_handle_key(STATE.clone_dest, ev)
        UI.input_handle_key(STATE.ssh_host, ev)
        UI.input_handle_key(STATE.ssh_path, ev)
        UI.input_handle_key(STATE.templates.name_input, ev)
    end
end

local function render_settings_body(rx, rw, active_id, p, mouse)
    local ui_font = { font = "ui" }
    if active_id == "appearance" then
        if UI.checkbox(rx + 20, 62, "Use Islands Dark theme", p.dark, mouse) then
            ide.theme_set(p.dark and "light" or "dark")
        end
        local loc = ide.locale_get()
        UI.draw_text(rx + 20, 102, "Language: " .. loc, 13, p.fg, ui_font)
        if UI.button(rx + 140, 96, 84, 26, { label = loc == "en" and "Switch zh" or "Switch en", variant = "secondary" }, mouse) then
            ide.locale_set(loc == "en" and "zh" or "en")
        end
        local zoom = ide.theme_zoom_get()
        UI.draw_text(rx + 20, 142, string.format("UI Zoom: %d%%", math.floor(zoom * 100 + 0.5)), 13, p.fg, ui_font)
        local norm = (zoom - 0.75) / 0.75
        local next_norm = UI.slider(rx + 140, 138, 180, 24, norm, STATE.zoom_slider, mouse)
        if math.abs(next_norm - norm) > 0.01 then
            ide.theme_zoom_set(0.75 + next_norm * 0.75)
        end
    elseif active_id == "keymap" then
        local rows = {
            { "Go to File", "Cmd+P" },
            { "Search Actions", "Cmd+Shift+A" },
            { "Find in Files", "Cmd+Shift+F" },
            { "Toggle Comment", "Cmd+/" },
            { "Duplicate Line", "Cmd+D" },
            { "Toggle Terminal", "Cmd+J" },
            { "Toggle Commit", "Cmd+G" },
            { "Toggle Theme", "Cmd+T" },
        }
        for i, row in ipairs(rows) do
            local ry = 60 + (i - 1) * 30
            UI.draw_text(rx + 20, ry + 4, row[1], 13, p.fg, ui_font)
            UI.kbd(rx + math.min(rw - 120, 260), ry + 2, row[2])
        end
    elseif active_id == "editor" then
        UI.draw_text(rx + 20, 64, "Font: Menlo (13pt) · Line Height: 20px · Rope Engine: ide-text", 13, p.fg_muted, ui_font)
        local show_gutter = ide.client_get("editor.gutter") ~= false
        if UI.checkbox(rx + 20, 98, "Show line numbers & folding gutter", show_gutter, mouse) then
            ide.client_set("editor.gutter", not show_gutter)
        end
        local match_brackets = ide.client_get("editor.brackets") ~= false
        if UI.checkbox(rx + 20, 128, "Highlight matching brackets", match_brackets, mouse) then
            ide.client_set("editor.brackets", not match_brackets)
        end
    elseif active_id == "tools" then
        if not STATE.mcp.loaded then
            refresh_mcp()
        end
        if UI.button(rx + rw - 92, 20, 72, 26, { label = "Refresh", variant = "secondary" }, mouse) then
            refresh_mcp()
        end
        local st = STATE.mcp.status
        local status_line = st
            and ((st.running and "Running" or "Stopped") .. (st.port and (" on " .. tostring(st.address or "127.0.0.1") .. ":" .. tostring(st.port)) or ""))
            or (STATE.mcp.error or "openidea-server not connected")
        UI.draw_text(rx + 20, 62, "MCP Server: " .. status_line, 13, p.fg, ui_font)
        UI.draw_text(rx + 20, 88, "Exposed Tools (" .. tostring(#STATE.mcp.tools) .. ")", 12.5, p.fg_muted, ui_font)
        if #STATE.mcp.tools == 0 then
            UI.empty_state(rx + 20, 114, rw - 40, 220, "No MCP tools reported", "Connect to openidea-server with MCP enabled")
        else
            UI.virtual_list(rx + 16, 114, rw - 32, 340, STATE.mcp.tools, STATE.mcp.list, { row_h = 28 }, mouse)
        end
    elseif active_id == "plugins" then
        if not STATE.plugins.loaded then
            refresh_plugins()
        end
        if UI.button(rx + rw - 92, 20, 72, 26, { label = "Refresh", variant = "secondary" }, mouse) then
            refresh_plugins()
        end
        UI.draw_text(rx + 20, 62, "Installed Plugins (" .. tostring(#STATE.plugins.items) .. ")", 13, p.fg_muted, ui_font)
        if #STATE.plugins.items == 0 then
            UI.empty_state(rx + 20, 92, rw - 40, 240, "No plugins loaded", STATE.plugins.error or "Click Refresh when connected to openidea-server")
        else
            local pres = UI.virtual_list(rx + 16, 92, rw - 32, 380, STATE.plugins.items, STATE.plugins.list, { row_h = 30 }, mouse)
            if pres.clicked_index then
                local pl = STATE.plugins.items[pres.clicked_index]
                if pl and #pl.id > 0 then
                    local _, err = ide.invoke("plugin_set_enabled", { id = pl.id, enabled = not pl.enabled })
                    if not err then
                        refresh_plugins()
                    end
                end
            end
        end
    else
        UI.draw_text(rx + 20, 64, "Configured via openidea-server & project settings.", 13, p.fg_muted, ui_font)
    end
end

function render(ctx)
    local p = UI.palette()
    ide.clear(p.bg_app.r, p.bg_app.g, p.bg_app.b, p.bg_app.a or 1.0)
    local kind = WINDOW_ID or "settings"
    local mouse = STATE.mouse

    if kind == "settings" then
        local left_w = 220
        UI.fill_rect(10, 10, left_w, ctx.height - 20, p.bg_elev, 10)
        UI.stroke_rect(10, 10, left_w, ctx.height - 20, 1, p.border, 10)
        UI.input(18, 18, left_w - 16, 28, STATE.search_input, { placeholder = "Search settings...", icon = "general/search" }, mouse)
        local sq = (STATE.search_input.value or ""):lower()
        local cats = SETTINGS_CATEGORIES
        if #sq > 0 then
            cats = {}
            for _, c in ipairs(SETTINGS_CATEGORIES) do
                if c.label:lower():find(sq, 1, true) or c.id:lower():find(sq, 1, true) then
                    table.insert(cats, c)
                end
            end
        end
        UI.virtual_list(12, 54, left_w - 4, ctx.height - 70, cats, STATE.settings_tree, { row_h = 28 }, mouse)

        local rx = left_w + 20
        local rw = ctx.width - rx - 10
        UI.fill_rect(rx, 10, rw, ctx.height - 20, p.bg_elev, 10)
        UI.stroke_rect(rx, 10, rw, ctx.height - 20, 1, p.border, 10)
        local active = cats[STATE.settings_tree.selected_index or 1] or cats[1] or SETTINGS_CATEGORIES[1]
        UI.draw_text(rx + 20, 24, active.label, 16, p.fg, { font = "ui", bold = true })
        render_settings_body(rx, rw, active.id, p, mouse)
    elseif kind == "clone" then
        UI.fill_rect(16, 16, ctx.width - 32, ctx.height - 32, p.bg_elev, 10)
        UI.stroke_rect(16, 16, ctx.width - 32, ctx.height - 32, 1, p.border, 10)
        UI.draw_text(32, 32, "Clone Repository", 16, p.fg, { font = "ui", bold = true })
        UI.draw_text(32, 68, "Repository URL", 12.5, p.fg_muted, { font = "ui" })
        UI.input(32, 90, ctx.width - 64, 30, STATE.clone_url, { placeholder = "https://github.com/org/repo.git" }, mouse)
        UI.draw_text(32, 134, "Destination Directory", 12.5, p.fg_muted, { font = "ui" })
        UI.input(32, 156, ctx.width - 64, 30, STATE.clone_dest, { placeholder = "/path/to/repo" }, mouse)
        if #STATE.clone_status > 0 then
            UI.draw_text(32, 200, STATE.clone_status, 12.5, p.fg_muted, { font = "ui" })
        end
        if UI.button(ctx.width - 124, ctx.height - 64, 92, 30, { label = "Clone", variant = "primary" }, mouse) then
            local url = STATE.clone_url.value or ""
            local dest = STATE.clone_dest.value or ""
            if #url > 0 and #dest > 0 then
                local _, err = ide.invoke("vcs_clone", {
                    request = ide.next_request_id(),
                    url = url,
                    dest = dest,
                    depth = nil,
                    onOutput = ide.next_channel_id(),
                })
                if err then
                    STATE.clone_status = "Clone failed: " .. tostring(err)
                else
                    STATE.clone_status = "Cloned into " .. dest
                end
            end
        end
    elseif kind == "connect" then
        if not STATE.remote.loaded then
            STATE.remote.loaded = true
            local cur, cerr = ide.invoke("remote_current", {})
            STATE.remote.current = (not cerr and type(cur) == "table") and cur or nil
            local ports, perr = ide.invoke("remote_forwarded_ports", {})
            STATE.remote.ports = (not perr and type(ports) == "table") and ports or {}
        end
        UI.fill_rect(16, 16, ctx.width - 32, ctx.height - 32, p.bg_elev, 10)
        UI.stroke_rect(16, 16, ctx.width - 32, ctx.height - 32, 1, p.border, 10)
        UI.draw_text(32, 32, "Remote Development (SSH)", 16, p.fg, { font = "ui", bold = true })
        local cur_str = STATE.remote.current and ("Connected: " .. tostring(STATE.remote.current.host or "remote"))
            or "Not connected to a remote host (launch with --ssh user@host or browse below)"
        UI.draw_text(32, 60, cur_str, 12.5, p.fg_muted, { font = "ui" })
        UI.input(32, 88, 260, 28, STATE.ssh_host, { placeholder = "user@hostname" }, mouse)
        UI.input(300, 88, math.max(120, ctx.width - 440), 28, STATE.ssh_path, { placeholder = "/remote/path" }, mouse)
        if UI.button(ctx.width - 130, 88, 98, 28, { label = "Browse", variant = "primary" }, mouse) then
            local entries, err = ide.invoke("remote_bootstrap_list", { ssh = STATE.ssh_host.value or "", path = STATE.ssh_path.value or "~" })
            if err or type(entries) ~= "table" then
                STATE.remote.status = "SSH browse error: " .. tostring(err or "failed")
                STATE.remote.entries = {}
            else
                STATE.remote.status = "Found " .. tostring(#entries) .. " remote entries"
                local items = {}
                for _, e in ipairs(entries) do
                    table.insert(items, { id = tostring(e.name or ""), label = tostring(e.name or ""), secondary = e.isDir and "dir" or "file" })
                end
                STATE.remote.entries = items
            end
        end
        if #STATE.remote.status > 0 then
            UI.draw_text(32, 126, STATE.remote.status, 12, p.fg_muted, { font = "ui" })
        end
        UI.virtual_list(28, 152, ctx.width - 56, math.max(80, ctx.height - 196), STATE.remote.entries, STATE.remote.list, { row_h = 26 }, mouse)
    elseif kind == "deployment" then
        UI.fill_rect(16, 16, ctx.width - 32, ctx.height - 32, p.bg_elev, 10)
        UI.stroke_rect(16, 16, ctx.width - 32, ctx.height - 32, 1, p.border, 10)
        UI.draw_text(32, 32, "Deployment (SFTP / Sync)", 16, p.fg, { font = "ui", bold = true })
        if UI.button(32, 66, 96, 28, { label = "Compare", variant = "secondary" }, mouse) then
            local entries, err = ide.invoke("deploy_compare", { path = ide.project_root(), server = nil, request = ide.next_request_id() })
            if err or type(entries) ~= "table" then
                STATE.deploy.status = "Compare error: " .. tostring(err or "no deployment server configured")
                STATE.deploy.entries = {}
            else
                STATE.deploy.status = tostring(#entries) .. " differences"
                local items = {}
                for _, e in ipairs(entries) do
                    table.insert(items, { id = tostring(e.path or ""), label = tostring(e.path or ""), badge = tostring(e.action or e.kind or "SYNC") })
                end
                STATE.deploy.entries = items
            end
        end
        if UI.button(136, 66, 96, 28, { label = "Upload", variant = "primary" }, mouse) then
            local _, err = ide.invoke("deploy_upload", { paths = { ide.project_root() }, server = nil, request = ide.next_request_id() })
            STATE.deploy.status = err and ("Upload error: " .. tostring(err)) or "Upload complete."
        end
        if UI.button(240, 66, 96, 28, { label = "Download", variant = "secondary" }, mouse) then
            local _, err = ide.invoke("deploy_download", { paths = { ide.project_root() }, server = nil, request = ide.next_request_id() })
            STATE.deploy.status = err and ("Download error: " .. tostring(err)) or "Download complete."
        end
        UI.draw_text(32, 106, STATE.deploy.status, 12.5, p.fg_muted, { font = "ui" })
        UI.virtual_list(28, 134, ctx.width - 56, math.max(80, ctx.height - 176), STATE.deploy.entries, STATE.deploy.list, { row_h = 26 }, mouse)
    elseif kind == "new-project" then
        if not STATE.templates.loaded then
            STATE.templates.loaded = true
            local catalog, err = ide.invoke("scaffold_catalog", {})
            local items = {}
            if not err and type(catalog) == "table" then
                for _, g in ipairs(catalog) do
                    table.insert(items, {
                        id = tostring(g.id or ""),
                        label = tostring(g.name or g.id or ""),
                        secondary = tostring(g.description or g.category or ""),
                    })
                end
            else
                STATE.templates.status = err and tostring(err) or "Connect openidea-server to load project templates."
            end
            STATE.templates.items = items
        end
        UI.fill_rect(16, 16, ctx.width - 32, ctx.height - 32, p.bg_elev, 10)
        UI.stroke_rect(16, 16, ctx.width - 32, ctx.height - 32, 1, p.border, 10)
        UI.draw_text(32, 32, "New Project (Templates)", 16, p.fg, { font = "ui", bold = true })
        UI.input(32, 64, ctx.width - 170, 28, STATE.templates.name_input, { placeholder = "Project name..." }, mouse)
        if UI.button(ctx.width - 130, 64, 98, 28, { label = "Create", variant = "primary" }, mouse) then
            local chosen = STATE.templates.items[STATE.templates.list.selected_index or 1]
            if chosen and #chosen.id > 0 then
                local path, err = ide.invoke("scaffold_create", {
                    req = {
                        generator = chosen.id,
                        location = ide.project_root(),
                        name = STATE.templates.name_input.value or "my-project",
                        values = {},
                    },
                    request = ide.next_request_id(),
                    onEvent = ide.next_channel_id(),
                })
                STATE.templates.status = err and ("Create failed: " .. tostring(err)) or ("Created at " .. tostring(path))
            end
        end
        if #STATE.templates.status > 0 then
            UI.draw_text(32, 100, STATE.templates.status, 12, p.fg_muted, { font = "ui" })
        end
        UI.virtual_list(28, 126, ctx.width - 56, math.max(80, ctx.height - 168), STATE.templates.items, STATE.templates.list, { row_h = 28 }, mouse)
    else
        UI.fill_rect(12, 12, ctx.width - 24, ctx.height - 24, p.bg_elev, 10)
        UI.stroke_rect(12, 12, ctx.width - 24, ctx.height - 24, 1, p.border, 10)
        UI.empty_state(12, 12, ctx.width - 24, ctx.height - 24, "Auxiliary Window: " .. kind, "Press Esc to close")
    end

    STATE.mouse.clicked = false
    STATE.mouse.up = false
end
