-- OpenIDEA Metal + Luau Prototype UI (Phase 6)
-- Edit and save this file while running for instant hot-reload!
-- Shortcuts:
--   Cmd+P          -> Quick Open (openidea-server `find_files`)
--   Cmd+Shift+F    -> Find in Files workspace grep (`search_start` streaming channel)
--   Cmd+G          -> Toggle sidebar between Project Files & Git Changes (`vcs_status`)
--   Cmd+F          -> Inline Find in file (`Enter` next, `Shift+Enter` prev, `Esc` close)
--   Cmd+K          -> LSP Hover docs popover (`lsp_hover`)
--   Cmd+J / Cmd+`  -> Toggle integrated Terminal drawer (`term_spawn` / `term_write`)
--   Cmd+W          -> Close active editor tab
--   Ctrl+Space     -> LSP Completion popup (`lsp_completion`)
--   Cmd+Click / F12-> Go to Definition (`lsp_goto`)
--   Drag / Shift+Click, Cmd+A/C/X/V -> Selection & native macOS clipboard
--   Cmd+S          -> Save | Cmd+T -> Light/Dark | Cmd+R -> Reload Luau | Cmd+Q -> Quit

local THEMES = {
    light = {
        frame_bg      = { 0.941, 0.945, 0.953, 1.0 },
        island_bg     = { 1.000, 1.000, 1.000, 1.0 },
        island_border = { 0.875, 0.882, 0.898, 1.0 },
        tab_active    = { 0.945, 0.957, 0.980, 1.0 },
        popup_bg      = { 0.995, 0.996, 1.000, 0.99 },
        popup_shadow  = { 0.000, 0.000, 0.000, 0.14 },
        row_selected  = { 0.882, 0.925, 0.988, 1.0 },
        selection_bg  = { 0.720, 0.840, 0.995, 0.72 },
        find_match    = { 0.990, 0.880, 0.420, 0.55 },
        find_current  = { 0.960, 0.640, 0.140, 0.75 },
        active_line   = { 0.953, 0.969, 0.996, 1.0 },
        accent        = { 0.212, 0.451, 0.878, 1.0 },
        text_primary  = { 0.125, 0.137, 0.157, 1.0 },
        text_muted    = { 0.450, 0.475, 0.515, 1.0 },
        status_bg     = { 0.965, 0.969, 0.976, 1.0 },
        term_bg       = { 0.984, 0.986, 0.990, 1.0 },
        error_bg      = { 0.900, 0.240, 0.240, 1.0 },
        dirty_dot     = { 0.880, 0.520, 0.120, 1.0 },
        syn_keyword   = { 0.000, 0.200, 0.702, 1.0 },
        syn_string    = { 0.024, 0.490, 0.090, 1.0 },
        syn_comment   = { 0.549, 0.549, 0.549, 1.0 },
        syn_number    = { 0.090, 0.314, 0.922, 1.0 },
        syn_type      = { 0.000, 0.384, 0.478, 1.0 },
    },
    dark = {
        frame_bg      = { 0.118, 0.122, 0.133, 1.0 },
        island_bg     = { 0.149, 0.157, 0.173, 1.0 },
        island_border = { 0.216, 0.227, 0.251, 1.0 },
        tab_active    = { 0.200, 0.220, 0.260, 1.0 },
        popup_bg      = { 0.176, 0.184, 0.204, 0.99 },
        popup_shadow  = { 0.000, 0.000, 0.000, 0.40 },
        row_selected  = { 0.196, 0.259, 0.369, 1.0 },
        selection_bg  = { 0.220, 0.370, 0.580, 0.72 },
        find_match    = { 0.620, 0.480, 0.140, 0.55 },
        find_current  = { 0.860, 0.560, 0.160, 0.80 },
        active_line   = { 0.184, 0.196, 0.220, 1.0 },
        accent        = { 0.380, 0.620, 0.980, 1.0 },
        text_primary  = { 0.863, 0.878, 0.902, 1.0 },
        text_muted    = { 0.525, 0.553, 0.600, 1.0 },
        status_bg     = { 0.133, 0.141, 0.157, 1.0 },
        term_bg       = { 0.125, 0.133, 0.149, 1.0 },
        error_bg      = { 0.950, 0.360, 0.360, 1.0 },
        dirty_dot     = { 0.940, 0.650, 0.240, 1.0 },
        syn_keyword   = { 0.812, 0.557, 0.427, 1.0 },
        syn_string    = { 0.416, 0.671, 0.451, 1.0 },
        syn_comment   = { 0.478, 0.494, 0.522, 1.0 },
        syn_number    = { 0.173, 0.722, 0.722, 1.0 },
        syn_type      = { 0.341, 0.667, 0.761, 1.0 },
    },
}

local KEYWORDS = {
    ["fn"] = true, ["let"] = true, ["mut"] = true, ["pub"] = true, ["struct"] = true,
    ["enum"] = true, ["impl"] = true, ["trait"] = true, ["use"] = true, ["mod"] = true,
    ["match"] = true, ["if"] = true, ["else"] = true, ["for"] = true, ["while"] = true,
    ["loop"] = true, ["return"] = true, ["async"] = true, ["await"] = true, ["unsafe"] = true,
    ["const"] = true, ["static"] = true, ["type"] = true, ["where"] = true, ["ref"] = true,
    ["true"] = true, ["false"] = true, ["nil"] = true, ["null"] = true, ["self"] = true,
    ["Self"] = true, ["local"] = true, ["function"] = true, ["end"] = true, ["then"] = true,
    ["do"] = true, ["and"] = true, ["or"] = true, ["not"] = true, ["in"] = true,
    ["import"] = true, ["export"] = true, ["from"] = true, ["class"] = true, ["interface"] = true,
    ["extends"] = true, ["implements"] = true, ["new"] = true, ["public"] = true,
    ["private"] = true, ["protected"] = true, ["void"] = true, ["def"] = true, ["elif"] = true,
}

local SIDEBAR_W = 260
local PAD = 10
local STATUS_H = 28
local TERM_H = 220
local TAB_BAR_H = 34
local ROW_H = 24
local LINE_H = 20
local TERM_LINE_H = 17
local CODE_FONT_SIZE = 13
local GUTTER_W = 54

local function theme()
    return THEMES[STATE.theme or "light"] or THEMES.light
end

local function next_request_id()
    STATE.req_id = (STATE.req_id or 0) + 1
    return STATE.req_id
end

local function basename(path)
    return path:match("([^/]+)$") or path
end

local function split_lines(text)
    local out = {}
    for line in (text .. "\n"):gmatch("(.-)\n") do
        table.insert(out, line)
    end
    if #out == 0 then
        out[1] = ""
    end
    return out
end

local function wrap_text(text, max_cols)
    local out = {}
    for raw in (text .. "\n"):gmatch("(.-)\n") do
        if #raw <= max_cols then
            table.insert(out, raw)
        else
            local i = 1
            while i <= #raw do
                table.insert(out, raw:sub(i, i + max_cols - 1))
                i = i + max_cols
            end
        end
    end
    return out
end

local function list_directory(dir)
    if STATE.server_project_open then
        local res, err = ide.invoke("fs_read_dir", { path = dir })
        if res and not err then
            local entries = {}
            for _, item in ipairs(res) do
                if item.name ~= ".git" and item.name ~= "target" and item.name ~= "node_modules" then
                    table.insert(entries, { name = item.name, is_dir = item.kind == "dir" })
                end
            end
            table.sort(entries, function(a, b)
                if a.is_dir ~= b.is_dir then return a.is_dir end
                return a.name < b.name
            end)
            return entries
        end
    end
    return ide.list_dir(dir)
end

-- Tab state management
local function save_current_tab_snapshot()
    if not STATE.tabs or not STATE.active_tab then
        return
    end
    local tab = STATE.tabs[STATE.active_tab]
    if not tab then
        return
    end
    tab.lines = STATE.lines
    tab.cursor_line = STATE.cursor_line
    tab.cursor_col = STATE.cursor_col
    tab.editor_scroll = STATE.editor_scroll
    tab.dirty = STATE.dirty
    tab.doc_id = STATE.doc_id
    tab.doc_version = STATE.doc_version
    tab.language = STATE.language
end

local function load_tab(idx)
    local tab = STATE.tabs[idx]
    if not tab then
        return
    end
    STATE.active_tab = idx
    STATE.active_file = tab.path
    STATE.lines = tab.lines
    STATE.cursor_line = tab.cursor_line
    STATE.cursor_col = tab.cursor_col
    STATE.editor_scroll = tab.editor_scroll
    STATE.dirty = tab.dirty
    STATE.doc_id = tab.doc_id
    STATE.doc_version = tab.doc_version
    STATE.language = tab.language
    STATE.sel_anchor = nil
    STATE.completion = nil
    STATE.hover = nil
    STATE.focus = "editor"
end

local function open_file(path, target_line, target_col)
    save_current_tab_snapshot()
    STATE.tabs = STATE.tabs or {}

    -- Reuse existing tab if already open
    for i, tab in ipairs(STATE.tabs) do
        if tab.path == path then
            load_tab(i)
            if target_line then
                STATE.cursor_line = target_line
                STATE.cursor_col = target_col or 0
                STATE.editor_scroll = math.max(0, (STATE.cursor_line - 6) * LINE_H)
            end
            return
        end
    end

    local lines, doc_id, doc_version, language, dirty = nil, nil, 0, nil, false
    if STATE.server_project_open then
        local info, err = ide.invoke("doc_open", { path = path })
        if info and not err then
            doc_id = info.id
            doc_version = info.version or 0
            language = info.language
            dirty = info.dirty or false
            lines = split_lines(info.text or "")
        end
    end
    if not lines then
        local content, err = ide.read_file(path)
        lines = content and split_lines(content) or { "Failed to read file: " .. tostring(err) }
    end

    local line = target_line or 1
    local col = target_col or 0
    table.insert(STATE.tabs, {
        path = path,
        name = basename(path),
        lines = lines,
        cursor_line = line,
        cursor_col = col,
        editor_scroll = math.max(0, (line - 6) * LINE_H),
        dirty = dirty,
        doc_id = doc_id,
        doc_version = doc_version,
        language = language,
    })
    load_tab(#STATE.tabs)
end

local function close_active_tab()
    if not STATE.tabs or #STATE.tabs == 0 or not STATE.active_tab then
        return
    end
    local tab = STATE.tabs[STATE.active_tab]
    if tab and tab.doc_id then
        ide.invoke("doc_close", { doc = tab.doc_id })
    end
    table.remove(STATE.tabs, STATE.active_tab)
    if #STATE.tabs == 0 then
        STATE.active_tab = nil
        STATE.active_file = nil
        STATE.doc_id = nil
        STATE.dirty = false
        STATE.lines = { "No open files. Press Cmd+P to open a file." }
        STATE.cursor_line = 1
        STATE.cursor_col = 0
    else
        load_tab(math.min(STATE.active_tab, #STATE.tabs))
    end
end

local function init_state()
    if STATE.initialized then
        return
    end
    STATE.initialized = true
    STATE.theme = "light"
    STATE.root = ide.project_root()
    STATE.cwd = STATE.root
    STATE.selected_index = 1
    STATE.tree_scroll = 0
    STATE.editor_scroll = 0
    STATE.cursor_line = 1
    STATE.cursor_col = 0
    STATE.sel_anchor = nil
    STATE.dirty = false
    STATE.diagnostics = {}
    STATE.server_project_open = false
    STATE.tabs = {}
    STATE.active_tab = nil
    STATE.tab_rects = {}
    STATE.quick_open = nil
    STATE.completion = nil
    STATE.find = nil  -- { query = "", matches = {}, current = 1 }
    STATE.hover = nil -- { lines = {} }
    STATE.sidebar_mode = "files" -- "files" | "git"
    STATE.git_changes = {}
    STATE.grep = nil -- { query = "", channel_id = nil, results = {}, selected = 1, done = true }
    STATE.focus = "editor"
    STATE.win_h = 760
    STATE.term = {
        open = false,
        id = nil,
        channel_id = nil,
        lines = { "Terminal ready. Press Cmd+J to toggle." },
        scroll = 0,
    }

    if ide.server_info() then
        local proj, err = ide.invoke("open_project", { path = STATE.root })
        if proj and not err then
            STATE.server_project_open = true
            STATE.project_name = proj.name
            ide.log("opened project via openidea-server: " .. tostring(proj.name))
        end
    end

    STATE.entries = list_directory(STATE.cwd)
    STATE.lines = { "Welcome to OpenIDEA Metal + Luau!" }

    for _, name in ipairs({ "Cargo.toml", "README.md" }) do
        local full = STATE.root .. "/" .. name
        if ide.read_file(full) then
            open_file(full)
            break
        end
    end
end

-- Find in file (`Cmd+F`)
local function refresh_find_matches()
    if not STATE.find then
        return
    end
    local q = STATE.find.query:lower()
    local matches = {}
    if #q > 0 then
        for ln, line in ipairs(STATE.lines) do
            local low = line:lower()
            local pos = 1
            while true do
                local s, e = low:find(q, pos, true)
                if not s then break end
                table.insert(matches, { line = ln, col = s - 1, len = e - s + 1 })
                pos = e + 1
            end
        end
    end
    STATE.find.matches = matches
    STATE.find.current = math.min(math.max(1, STATE.find.current), math.max(1, #matches))
    if matches[STATE.find.current] then
        local m = matches[STATE.find.current]
        STATE.cursor_line = m.line
        STATE.cursor_col = m.col
        STATE.editor_scroll = math.max(0, (m.line - 6) * LINE_H)
    end
end

local function step_find(delta)
    if not STATE.find or #STATE.find.matches == 0 then
        return
    end
    local n = #STATE.find.matches
    STATE.find.current = ((STATE.find.current - 1 + delta) % n) + 1
    local m = STATE.find.matches[STATE.find.current]
    STATE.cursor_line = m.line
    STATE.cursor_col = m.col
    STATE.editor_scroll = math.max(0, (m.line - 6) * LINE_H)
end

-- Selection & document editing helpers
local function normalized_selection()
    if not STATE.sel_anchor then return nil end
    local a = STATE.sel_anchor
    local b = { line = STATE.cursor_line, col = STATE.cursor_col }
    if a.line == b.line and a.col == b.col then return nil end
    if a.line < b.line or (a.line == b.line and a.col < b.col) then return a, b end
    return b, a
end

local function utf16_offset(line_idx, byte_col)
    local offset = 0
    for i = 1, line_idx - 1 do
        offset = offset + ide.utf16_len(STATE.lines[i] or "") + 1
    end
    local cur = STATE.lines[line_idx] or ""
    if byte_col > 0 then
        offset = offset + ide.utf16_len(cur:sub(1, byte_col))
    end
    return offset
end

local function cursor_lsp_pos()
    local line_str = STATE.lines[STATE.cursor_line] or ""
    return { line = STATE.cursor_line - 1, col = ide.utf16_len(line_str:sub(1, STATE.cursor_col)) }
end

local function send_doc_edit(from_u16, to_u16, insert_str)
    STATE.dirty = true
    if not STATE.doc_id then return end
    local new_ver, err = ide.invoke("doc_edit", {
        doc = STATE.doc_id,
        baseVersion = STATE.doc_version,
        changes = { changes = { { from = from_u16, to = to_u16, insert = insert_str } } },
    })
    if new_ver and not err then
        STATE.doc_version = new_ver
    else
        STATE.status_msg = "doc_edit error: " .. tostring(err)
    end
end

local function get_selected_text()
    local s, e = normalized_selection()
    if not s then return nil end
    if s.line == e.line then
        return (STATE.lines[s.line] or ""):sub(s.col + 1, e.col)
    end
    local parts = { (STATE.lines[s.line] or ""):sub(s.col + 1) }
    for ln = s.line + 1, e.line - 1 do
        table.insert(parts, STATE.lines[ln] or "")
    end
    table.insert(parts, (STATE.lines[e.line] or ""):sub(1, e.col))
    return table.concat(parts, "\n")
end

local function delete_selection()
    local s, e = normalized_selection()
    if not s then return false end
    local from_u16 = utf16_offset(s.line, s.col)
    local to_u16 = utf16_offset(e.line, e.col)
    STATE.lines[s.line] = (STATE.lines[s.line] or ""):sub(1, s.col) .. (STATE.lines[e.line] or ""):sub(e.col + 1)
    for _ = s.line + 1, e.line do
        table.remove(STATE.lines, s.line + 1)
    end
    STATE.cursor_line = s.line
    STATE.cursor_col = s.col
    STATE.sel_anchor = nil
    send_doc_edit(from_u16, to_u16, "")
    return true
end

local function save_active_file()
    if not STATE.active_file then return end
    if STATE.doc_id then
        local _, err = ide.invoke("doc_save", { doc = STATE.doc_id })
        if not err then
            STATE.dirty = false
            STATE.status_msg = "Saved via openidea-server"
        else
            STATE.status_msg = "Save failed: " .. tostring(err)
        end
    else
        local ok, err = ide.write_file(STATE.active_file, table.concat(STATE.lines, "\n"))
        if ok then
            STATE.dirty = false
            STATE.status_msg = "Saved locally"
        else
            STATE.status_msg = "Save failed: " .. tostring(err)
        end
    end
end

local function clamp_cursor()
    if #STATE.lines == 0 then STATE.lines[1] = "" end
    STATE.cursor_line = math.max(1, math.min(STATE.cursor_line, #STATE.lines))
    STATE.cursor_col = math.max(0, math.min(STATE.cursor_col, #(STATE.lines[STATE.cursor_line] or "")))
end

local function insert_text(str)
    delete_selection()
    clamp_cursor()
    local ln, col = STATE.cursor_line, STATE.cursor_col
    local line = STATE.lines[ln]
    local from_u16 = utf16_offset(ln, col)
    local pieces = split_lines(str)
    if #pieces == 1 then
        STATE.lines[ln] = line:sub(1, col) .. str .. line:sub(col + 1)
        STATE.cursor_col = col + #str
    else
        local before, after = line:sub(1, col), line:sub(col + 1)
        STATE.lines[ln] = before .. pieces[1]
        for i = 2, #pieces - 1 do
            table.insert(STATE.lines, ln + i - 1, pieces[i])
        end
        local last = pieces[#pieces]
        table.insert(STATE.lines, ln + #pieces - 1, last .. after)
        STATE.cursor_line = ln + #pieces - 1
        STATE.cursor_col = #last
    end
    send_doc_edit(from_u16, from_u16, str)
end

local function backspace()
    if delete_selection() then return end
    clamp_cursor()
    local ln, col = STATE.cursor_line, STATE.cursor_col
    if col > 0 then
        local line = STATE.lines[ln]
        local from_u16 = utf16_offset(ln, col - 1)
        local to_u16 = utf16_offset(ln, col)
        STATE.lines[ln] = line:sub(1, col - 1) .. line:sub(col + 1)
        STATE.cursor_col = col - 1
        send_doc_edit(from_u16, to_u16, "")
    elseif ln > 1 then
        local prev, cur = STATE.lines[ln - 1], STATE.lines[ln]
        local from_u16 = utf16_offset(ln - 1, #prev)
        STATE.lines[ln - 1] = prev .. cur
        table.remove(STATE.lines, ln)
        STATE.cursor_line = ln - 1
        STATE.cursor_col = #prev
        send_doc_edit(from_u16, from_u16 + 1, "")
    end
end

-- Terminal PTY
local function strip_ansi(s)
    s = s:gsub("\27%][^\7\27]*\7", "")
    s = s:gsub("\27%][^\7\27]*\27\\", "")
    s = s:gsub("\27%[[%d;?:]*[%a@`]", "")
    s = s:gsub("\27[%(%)][%w]", "")
    return s
end

local function append_term_output(raw)
    local clean = strip_ansi(raw)
    local lines = STATE.term.lines
    if #lines == 0 then lines[1] = "" end
    for i = 1, #clean do
        local ch = clean:sub(i, i)
        if ch == "\n" then
            table.insert(lines, "")
            if #lines > 500 then table.remove(lines, 1) end
        elseif ch == "\r" then
            if clean:sub(i + 1, i + 1) ~= "\n" then lines[#lines] = "" end
        elseif ch == "\8" then
            local cur = lines[#lines]
            if #cur > 0 then lines[#lines] = cur:sub(1, -2) end
        elseif string.byte(ch) >= 32 then
            lines[#lines] = lines[#lines] .. ch
        end
    end
end

local function ensure_terminal_spawned()
    if STATE.term.id then return end
    if not STATE.server_project_open then
        STATE.term.lines = { "Terminal requires openidea-server." }
        return
    end
    local chan_id = ide.next_channel_id()
    local info, err = ide.invoke("term_spawn", {
        options = { cwd = STATE.root, shell = nil, args = {}, env = {}, cols = 100, rows = 12 },
        onOutput = { ["$channel"] = chan_id },
    })
    if info and not err then
        STATE.term.id = info.id
        STATE.term.channel_id = chan_id
        STATE.term.lines = { "" }
        STATE.status_msg = "Terminal started (PTY #" .. tostring(info.id) .. ")"
    else
        STATE.term.lines = { "Could not start terminal: " .. tostring(err) }
    end
end

local function toggle_terminal()
    STATE.term.open = not STATE.term.open
    if STATE.term.open then
        STATE.focus = "terminal"
        ensure_terminal_spawned()
    else
        STATE.focus = "editor"
    end
end

-- Quick Open, Completion, Hover, Definition
local function refresh_quick_open()
    if not STATE.quick_open then return end
    local q = STATE.quick_open.query
    local items = {}
    if STATE.server_project_open then
        local matches, err = ide.invoke("find_files", { query = q, limit = 14 })
        if matches and not err then
            for _, m in ipairs(matches) do
                table.insert(items, { name = m.name or m.path, path = m.path })
            end
        end
    else
        local qlow = q:lower()
        for _, e in ipairs(STATE.entries) do
            if not e.is_dir and (qlow == "" or e.name:lower():find(qlow, 1, true)) then
                table.insert(items, { name = e.name, path = STATE.cwd .. "/" .. e.name })
            end
        end
    end
    STATE.quick_open.items = items
    STATE.quick_open.selected = math.min(math.max(1, STATE.quick_open.selected), math.max(1, #items))
end

local function trigger_completion()
    if not STATE.doc_id then
        STATE.status_msg = "LSP completion requires openidea-server"
        return
    end
    local res, err = ide.invoke("lsp_completion", {
        request = next_request_id(),
        doc = STATE.doc_id,
        pos = cursor_lsp_pos(),
        trigger = nil,
    })
    if err then
        STATE.status_msg = "Completion: " .. tostring(err)
        return
    end
    local items = res and res.items or {}
    if #items == 0 then
        STATE.status_msg = "No completions"
        STATE.completion = nil
        return
    end
    local trimmed = {}
    for i = 1, math.min(10, #items) do table.insert(trimmed, items[i]) end
    STATE.completion = { items = trimmed, selected = 1 }
end

local function accept_completion()
    if not STATE.completion then return end
    local item = STATE.completion.items[STATE.completion.selected]
    STATE.completion = nil
    if not item then return end
    local text = item.insertText or item.label or ""
    if #text > 0 then insert_text(text) end
end

local function trigger_hover()
    if not STATE.doc_id then
        STATE.status_msg = "LSP hover requires openidea-server"
        return
    end
    local res, err = ide.invoke("lsp_hover", {
        request = next_request_id(),
        doc = STATE.doc_id,
        pos = cursor_lsp_pos(),
    })
    if err then
        STATE.status_msg = "Hover: " .. tostring(err)
        return
    end
    local text = res and res.contents and res.contents.value or nil
    if not text or #text == 0 then
        STATE.status_msg = "No hover info"
        STATE.hover = nil
        return
    end
    local lines = wrap_text(text, 64)
    local capped = {}
    for i = 1, math.min(14, #lines) do table.insert(capped, lines[i]) end
    STATE.hover = { lines = capped }
end

local function goto_definition()
    if not STATE.doc_id then
        STATE.status_msg = "Go to Definition requires openidea-server"
        return
    end
    local locs, err = ide.invoke("lsp_goto", {
        doc = STATE.doc_id,
        pos = cursor_lsp_pos(),
        kind = "definition",
        exact = nil,
    })
    if err then
        STATE.status_msg = "Definition: " .. tostring(err)
        return
    end
    if locs and locs[1] and locs[1].path then
        local loc = locs[1]
        local line = (loc.range and loc.range.start and loc.range.start.line or 0) + 1
        local col = (loc.range and loc.range.start and loc.range.start.col or 0)
        open_file(loc.path, line, col)
        STATE.status_msg = "Jumped to definition"
    else
        STATE.status_msg = "No definition found"
    end
end

local function refresh_git_status()
    if not STATE.server_project_open then
        STATE.git_changes = {}
        STATE.status_msg = "Git status requires openidea-server"
        return
    end
    local items, err = ide.invoke("vcs_status", {})
    if items and not err then
        STATE.git_changes = items
        STATE.status_msg = string.format("Git: %d changed files", #items)
    else
        STATE.git_changes = {}
        STATE.status_msg = "Git status error: " .. tostring(err)
    end
end

local function toggle_git_sidebar()
    if STATE.sidebar_mode == "git" then
        STATE.sidebar_mode = "files"
    else
        STATE.sidebar_mode = "git"
        STATE.tree_scroll = 0
        refresh_git_status()
    end
end

local function start_workspace_grep()
    if not STATE.grep or #STATE.grep.query == 0 then
        return
    end
    if not STATE.server_project_open then
        STATE.status_msg = "Workspace grep requires openidea-server"
        return
    end
    local chan_id = ide.next_channel_id()
    STATE.grep.channel_id = chan_id
    STATE.grep.results = {}
    STATE.grep.selected = 1
    STATE.grep.done = false
    local _, err = ide.invoke("search_start", {
        request = next_request_id(),
        query = {
            pattern = STATE.grep.query,
            isRegex = false,
            caseSensitive = false,
            wholeWord = false,
            include = {},
            exclude = {},
            scope = { kind = "project" },
            maxMatches = 80,
        },
        onEvent = { ["$channel"] = chan_id },
    })
    if err then
        STATE.grep.done = true
        STATE.status_msg = "Search error: " .. tostring(err)
    end
end

local function drain_server_events()
    for _, ev in ipairs(ide.poll_events()) do
        if ev.method == "event" and ev.params and ev.params.event then
            local inner = ev.params.event
            if inner.type == "diagnostics" and inner.path and inner.items then
                STATE.diagnostics[inner.path] = inner.items
            end
        elseif ev.method == "channel" and ev.params then
            if STATE.term.channel_id and ev.params.id == STATE.term.channel_id and type(ev.params.data) == "string" then
                append_term_output(ev.params.data)
            elseif STATE.grep and STATE.grep.channel_id and ev.params.id == STATE.grep.channel_id and type(ev.params.data) == "table" then
                local se = ev.params.data
                if se.type == "file" and se.file and se.file.matches then
                    for _, m in ipairs(se.file.matches) do
                        if #STATE.grep.results < 80 then
                            table.insert(STATE.grep.results, {
                                path = se.file.path,
                                rel = se.file.relPath or se.file.path,
                                line = (m.line or 0) + 1,
                                text = (m.text or ""):gsub("^%s+", ""),
                            })
                        end
                    end
                elseif se.type == "done" then
                    STATE.grep.done = true
                end
            end
        end
    end
end

local function draw_color(c)
    return c[1], c[2], c[3], c[4]
end

local function draw_island(x, y, w, h, radius, bg_override)
    local t = theme()
    local bg = bg_override or t.island_bg
    ide.rect(x - 1, y - 1, w + 2, h + 2, t.island_border[1], t.island_border[2], t.island_border[3], t.island_border[4], radius + 1)
    ide.rect(x, y, w, h, bg[1], bg[2], bg[3], bg[4], radius)
end

local function draw_highlighted_line(x, y, line, cw, t)
    local n, i, pen_x = #line, 1, x
    while i <= n do
        local ch = line:sub(i, i)
        local two = line:sub(i, i + 1)
        if two == "//" or two == "--" or ch == "#" then
            ide.text(pen_x, y, line:sub(i), CODE_FONT_SIZE, draw_color(t.syn_comment))
            return
        end
        if ch == '"' or ch == "'" then
            local j = i + 1
            while j <= n do
                local cj = line:sub(j, j)
                if cj == "\\" then j = j + 2
                elseif cj == ch then j = j + 1 break
                else j = j + 1 end
            end
            local tok = line:sub(i, j - 1)
            ide.text(pen_x, y, tok, CODE_FONT_SIZE, draw_color(t.syn_string))
            pen_x = pen_x + #tok * cw
            i = j
        elseif ch:match("%d") then
            local j = i
            while j <= n and line:sub(j, j):match("[%w%.%_]") do j = j + 1 end
            local tok = line:sub(i, j - 1)
            ide.text(pen_x, y, tok, CODE_FONT_SIZE, draw_color(t.syn_number))
            pen_x = pen_x + #tok * cw
            i = j
        elseif ch:match("[%a_]") then
            local j = i
            while j <= n and line:sub(j, j):match("[%w_]") do j = j + 1 end
            local tok = line:sub(i, j - 1)
            local color = KEYWORDS[tok] and t.syn_keyword or ((tok:sub(1, 1):match("%u") and #tok > 1) and t.syn_type or t.text_primary)
            ide.text(pen_x, y, tok, CODE_FONT_SIZE, draw_color(color))
            pen_x = pen_x + #tok * cw
            i = j
        else
            local j = i + 1
            while j <= n do
                local cj = line:sub(j, j)
                if cj:match("[%w_\"'#]") or line:sub(j, j + 1) == "//" or line:sub(j, j + 1) == "--" then break end
                j = j + 1
            end
            local tok = line:sub(i, j - 1)
            ide.text(pen_x, y, tok, CODE_FONT_SIZE, draw_color(t.text_primary))
            pen_x = pen_x + #tok * cw
            i = j
        end
    end
end

local function screen_to_editor_pos(x, y)
    local ed_x = PAD + SIDEBAR_W + PAD
    local rel_y = y - (PAD + TAB_BAR_H + 8) + STATE.editor_scroll
    local rel_x = x - (ed_x + GUTTER_W)
    local cw = ide.char_width(CODE_FONT_SIZE)
    local line = math.max(1, math.min(math.floor(rel_y / LINE_H) + 1, #STATE.lines))
    local col = math.max(0, math.min(math.floor(rel_x / cw + 0.5), #(STATE.lines[line] or "")))
    return line, col
end

local function term_top_y()
    return (STATE.win_h or 760) - STATUS_H - PAD - TERM_H
end

function on_event(ev)
    init_state()

    if ev.type == "resize" then
        STATE.win_h = ev.height
        return
    end

    -- Modal: Workspace Grep (`Cmd+Shift+F`)
    if STATE.grep and ev.type == "key_down" then
        if ev.key_code == 53 then
            STATE.grep = nil
        elseif ev.key_code == 125 then
            STATE.grep.selected = math.min(#STATE.grep.results, STATE.grep.selected + 1)
        elseif ev.key_code == 126 then
            STATE.grep.selected = math.max(1, STATE.grep.selected - 1)
        elseif ev.key_code == 36 then
            if #STATE.grep.results > 0 and STATE.grep.done and STATE.grep.last_query == STATE.grep.query then
                local hit = STATE.grep.results[STATE.grep.selected]
                STATE.grep = nil
                if hit then open_file(hit.path, hit.line, 0) end
            else
                STATE.grep.last_query = STATE.grep.query
                start_workspace_grep()
            end
        elseif ev.key_code == 51 then
            if #STATE.grep.query > 0 then
                STATE.grep.query = STATE.grep.query:sub(1, -2)
            end
        elseif ev.text and #ev.text > 0 and not ev.cmd and not ev.ctrl then
            local b = string.byte(ev.text, 1)
            if b and b >= 32 and b ~= 127 then
                STATE.grep.query = STATE.grep.query .. ev.text
            end
        end
        return
    end

    -- Modal: Quick Open
    if STATE.quick_open and ev.type == "key_down" then
        if ev.key_code == 53 then STATE.quick_open = nil
        elseif ev.key_code == 125 then STATE.quick_open.selected = math.min(#STATE.quick_open.items, STATE.quick_open.selected + 1)
        elseif ev.key_code == 126 then STATE.quick_open.selected = math.max(1, STATE.quick_open.selected - 1)
        elseif ev.key_code == 36 then
            local item = STATE.quick_open.items[STATE.quick_open.selected]
            STATE.quick_open = nil
            if item then open_file(item.path) end
        elseif ev.key_code == 51 then
            if #STATE.quick_open.query > 0 then
                STATE.quick_open.query = STATE.quick_open.query:sub(1, -2)
                refresh_quick_open()
            end
        elseif ev.text and #ev.text > 0 and not ev.cmd and not ev.ctrl then
            local b = string.byte(ev.text, 1)
            if b and b >= 32 and b ~= 127 then
                STATE.quick_open.query = STATE.quick_open.query .. ev.text
                refresh_quick_open()
            end
        end
        return
    end

    -- Inline Find bar (`Cmd+F`)
    if STATE.find and ev.type == "key_down" and not ev.cmd then
        if ev.key_code == 53 then
            STATE.find = nil
            return
        elseif ev.key_code == 36 then
            step_find(ev.shift and -1 or 1)
            return
        elseif ev.key_code == 51 then
            if #STATE.find.query > 0 then
                STATE.find.query = STATE.find.query:sub(1, -2)
                refresh_find_matches()
            end
            return
        elseif ev.text and #ev.text > 0 and not ev.ctrl then
            local b = string.byte(ev.text, 1)
            if b and b >= 32 and b ~= 127 then
                STATE.find.query = STATE.find.query .. ev.text
                refresh_find_matches()
                return
            end
        end
    end

    -- Popup: Completion
    if STATE.completion and ev.type == "key_down" then
        if ev.key_code == 53 then STATE.completion = nil return
        elseif ev.key_code == 125 then STATE.completion.selected = math.min(#STATE.completion.items, STATE.completion.selected + 1) return
        elseif ev.key_code == 126 then STATE.completion.selected = math.max(1, STATE.completion.selected - 1) return
        elseif ev.key_code == 36 or ev.key_code == 48 then accept_completion() return
        else STATE.completion = nil end
    end

    if ev.type == "scroll" then
        STATE.hover = nil
        if ev.x < SIDEBAR_W + PAD then
            STATE.tree_scroll = math.max(0, STATE.tree_scroll - ev.dy)
        elseif not (STATE.term.open and ev.y >= term_top_y()) then
            STATE.editor_scroll = math.max(0, STATE.editor_scroll - ev.dy)
        end
    elseif ev.type == "mouse_down" then
        STATE.quick_open = nil
        STATE.completion = nil
        STATE.hover = nil
        if STATE.term.open and ev.y >= term_top_y() then
            STATE.focus = "terminal"
            return
        end
        -- Tab bar click
        if ev.x > PAD + SIDEBAR_W + PAD and ev.y >= PAD and ev.y <= PAD + TAB_BAR_H then
            for _, r in ipairs(STATE.tab_rects or {}) do
                if ev.x >= r.x and ev.x <= r.x + r.w then
                    save_current_tab_snapshot()
                    load_tab(r.idx)
                    return
                end
            end
            return
        end
        if ev.x >= PAD and ev.x <= PAD + SIDEBAR_W and ev.y >= PAD and ev.y < PAD + 34 then
            if ev.x > PAD + 115 then
                toggle_git_sidebar()
            else
                STATE.sidebar_mode = "files"
            end
            return
        end
        if ev.x >= PAD and ev.x <= PAD + SIDEBAR_W and ev.y >= PAD + 34 then
            STATE.focus = "editor"
            local rel_y = ev.y - (PAD + 34) + STATE.tree_scroll
            local idx = math.floor(rel_y / ROW_H) + 1
            if STATE.sidebar_mode == "git" then
                local item = (STATE.git_changes or {})[idx]
                if item and item.path then
                    STATE.selected_index = idx
                    open_file(item.path)
                end
            else
                local entry = STATE.entries[idx]
                if entry then
                    STATE.selected_index = idx
                    local full = STATE.cwd .. "/" .. entry.name
                    if entry.is_dir then
                        STATE.cwd = full
                        STATE.entries = list_directory(STATE.cwd)
                        STATE.selected_index = 1
                        STATE.tree_scroll = 0
                    else
                        open_file(full)
                    end
                end
            end
        elseif ev.x > PAD + SIDEBAR_W + PAD and ev.y >= PAD + TAB_BAR_H then
            STATE.focus = "editor"
            local ln, col = screen_to_editor_pos(ev.x, ev.y)
            if ev.shift then
                if not STATE.sel_anchor then
                    STATE.sel_anchor = { line = STATE.cursor_line, col = STATE.cursor_col }
                end
            else
                STATE.sel_anchor = { line = ln, col = col }
            end
            STATE.cursor_line = ln
            STATE.cursor_col = col
            if ev.cmd then
                STATE.sel_anchor = nil
                goto_definition()
            end
        end
    elseif ev.type == "mouse_drag" then
        if STATE.focus == "editor" and ev.x > PAD + SIDEBAR_W + PAD then
            local ln, col = screen_to_editor_pos(ev.x, ev.y)
            if not STATE.sel_anchor then
                STATE.sel_anchor = { line = STATE.cursor_line, col = STATE.cursor_col }
            end
            STATE.cursor_line = ln
            STATE.cursor_col = col
        end
    elseif ev.type == "key_down" then
        STATE.status_msg = nil
        if ev.key_code == 53 then
            STATE.hover = nil
            STATE.find = nil
            return
        end
        if ev.cmd then
            local k = ev.key:lower()
            if k == "j" or k == "`" then toggle_terminal()
            elseif k == "s" then save_active_file()
            elseif k == "w" then close_active_tab()
            elseif k == "t" then STATE.theme = (STATE.theme == "light") and "dark" or "light"
            elseif k == "g" then toggle_git_sidebar()
            elseif k == "k" then trigger_hover()
            elseif k == "f" and ev.shift then
                STATE.grep = { query = get_selected_text() or "", last_query = nil, channel_id = nil, results = {}, selected = 1, done = true }
                if #STATE.grep.query > 0 then
                    STATE.grep.last_query = STATE.grep.query
                    start_workspace_grep()
                end
            elseif k == "f" then
                STATE.find = { query = get_selected_text() or "", matches = {}, current = 1 }
                refresh_find_matches()
            elseif k == "p" then
                STATE.quick_open = { query = "", items = {}, selected = 1 }
                refresh_quick_open()
            elseif k == "a" and STATE.focus == "editor" then
                STATE.sel_anchor = { line = 1, col = 0 }
                STATE.cursor_line = #STATE.lines
                STATE.cursor_col = #(STATE.lines[#STATE.lines] or "")
            elseif k == "c" and STATE.focus == "editor" then
                local sel = get_selected_text()
                if sel then ide.clipboard_set(sel) STATE.status_msg = "Copied" end
            elseif k == "x" and STATE.focus == "editor" then
                local sel = get_selected_text()
                if sel then ide.clipboard_set(sel) delete_selection() STATE.status_msg = "Cut" end
            elseif k == "v" then
                local clip = ide.clipboard_get()
                if clip and #clip > 0 then
                    if STATE.focus == "terminal" and STATE.term.id then
                        ide.invoke("term_write", { id = STATE.term.id, data = clip })
                    elseif STATE.focus == "editor" then
                        insert_text(clip)
                    end
                end
            end
            return
        end

        if STATE.focus == "terminal" and STATE.term.open then
            if STATE.term.id then
                local payload = nil
                if ev.ctrl and ev.key:lower() == "c" then payload = "\3"
                elseif ev.ctrl and ev.key:lower() == "d" then payload = "\4"
                elseif ev.key_code == 36 then payload = "\r"
                elseif ev.key_code == 51 then payload = "\127"
                elseif ev.key_code == 48 then payload = "\t"
                elseif ev.text and #ev.text > 0 then payload = ev.text end
                if payload then ide.invoke("term_write", { id = STATE.term.id, data = payload }) end
            end
            return
        end

        STATE.hover = nil
        if ev.ctrl and ev.key_code == 49 then trigger_completion() return end

        if ev.key_code == 111 then goto_definition()
        elseif ev.key_code == 125 then STATE.sel_anchor = nil STATE.cursor_line = STATE.cursor_line + 1 clamp_cursor()
        elseif ev.key_code == 126 then STATE.sel_anchor = nil STATE.cursor_line = STATE.cursor_line - 1 clamp_cursor()
        elseif ev.key_code == 123 then
            STATE.sel_anchor = nil
            if STATE.cursor_col > 0 then STATE.cursor_col = STATE.cursor_col - 1
            elseif STATE.cursor_line > 1 then STATE.cursor_line = STATE.cursor_line - 1 STATE.cursor_col = #(STATE.lines[STATE.cursor_line] or "") end
        elseif ev.key_code == 124 then
            STATE.sel_anchor = nil
            local line = STATE.lines[STATE.cursor_line] or ""
            if STATE.cursor_col < #line then STATE.cursor_col = STATE.cursor_col + 1
            elseif STATE.cursor_line < #STATE.lines then STATE.cursor_line = STATE.cursor_line + 1 STATE.cursor_col = 0 end
        elseif ev.key_code == 36 then insert_text("\n")
        elseif ev.key_code == 48 then insert_text("    ")
        elseif ev.key_code == 51 then backspace()
        elseif ev.text and #ev.text > 0 and not ev.ctrl then
            local b = string.byte(ev.text, 1)
            if b and b >= 32 and b ~= 127 then insert_text(ev.text) end
        end
    end
end

function render(ctx)
    init_state()
    drain_server_events()

    local t = theme()
    local w, h = ctx.width, ctx.height
    STATE.win_h = h
    ide.clear(draw_color(t.frame_bg))

    local bottom_reserve = STATUS_H + PAD + (STATE.term.open and (TERM_H + PAD) or 0)
    local body_h = math.max(100, h - PAD * 2 - bottom_reserve + PAD)

    -- Left Island: Project Tree / Git Status (`Cmd+G`)
    local tree_x, tree_y, tree_w = PAD, PAD, SIDEBAR_W
    draw_island(tree_x, tree_y, tree_w, body_h, 10)
    local is_git = STATE.sidebar_mode == "git"
    ide.text(tree_x + 12, tree_y + 10, STATE.project_name or "Files", 12.5, draw_color(is_git and t.text_muted or t.text_primary))
    local git_label = string.format("Git (%d)", #(STATE.git_changes or {}))
    ide.text(tree_x + 125, tree_y + 10, git_label, 12.5, draw_color(is_git and t.accent or t.text_muted))
    ide.rect(tree_x + 10, tree_y + 30, tree_w - 20, 1, draw_color(t.island_border))

    local list_top = tree_y + 34
    ide.push_clip(tree_x + 4, list_top, tree_w - 8, body_h - 40)
    local max_rows = math.floor((body_h - 40) / ROW_H) + 2
    local start_idx = math.floor(STATE.tree_scroll / ROW_H) + 1
    local row_offset_y = -(STATE.tree_scroll % ROW_H)
    if is_git then
        local changes = STATE.git_changes or {}
        if #changes == 0 then
            ide.text(tree_x + 12, list_top + 6, "Working tree clean", 12, draw_color(t.text_muted))
        else
            for row = 0, max_rows - 1 do
                local idx = start_idx + row
                local item = changes[idx]
                if not item then break end
                local ry = list_top + row * ROW_H + row_offset_y
                if idx == STATE.selected_index then
                    ide.rect(tree_x + 6, ry, tree_w - 12, ROW_H - 2, t.row_selected[1], t.row_selected[2], t.row_selected[3], t.row_selected[4], 6)
                end
                local kind = item.unstaged or item.staged or "modified"
                local badge = kind == "untracked" and "?" or (kind == "added" and "A" or (kind == "deleted" and "D" or "M"))
                local bcol = badge == "D" and t.error_bg or (badge == "A" and t.syn_string or t.dirty_dot)
                ide.text(tree_x + 10, ry + 4, badge, 12, draw_color(bcol))
                ide.text(tree_x + 26, ry + 4, item.relPath or basename(item.path or ""), 12, draw_color(t.text_primary))
            end
        end
    else
        for row = 0, max_rows - 1 do
            local idx = start_idx + row
            local entry = STATE.entries[idx]
            if not entry then break end
            local ry = list_top + row * ROW_H + row_offset_y
            if idx == STATE.selected_index then
                ide.rect(tree_x + 6, ry, tree_w - 12, ROW_H - 2, t.row_selected[1], t.row_selected[2], t.row_selected[3], t.row_selected[4], 6)
            end
            local prefix = entry.is_dir and "▸ " or "  "
            local color = entry.is_dir and t.accent or t.text_primary
            ide.text(tree_x + 12, ry + 4, prefix .. entry.name, 12.5, draw_color(color))
        end
    end
    ide.pop_clip()

    -- Right Island: Multi-Tab Bar + Code Editor
    local ed_x = tree_x + tree_w + PAD
    local ed_y = PAD
    local ed_w = math.max(200, w - ed_x - PAD)
    draw_island(ed_x, ed_y, ed_w, body_h, 10)

    -- Tab Strip
    STATE.tab_rects = {}
    ide.push_clip(ed_x + 6, ed_y + 2, ed_w - 12, TAB_BAR_H - 2)
    local tab_x = ed_x + 8
    local tab_cw = ide.char_width(12)
    for idx, tab in ipairs(STATE.tabs or {}) do
        local is_active = idx == STATE.active_tab
        local is_dirty = is_active and STATE.dirty or tab.dirty
        local label = tab.name
        local tw = math.max(72, #label * tab_cw + (is_dirty and 30 or 20))
        if is_active then
            ide.rect(tab_x, ed_y + 5, tw, TAB_BAR_H - 9, t.tab_active[1], t.tab_active[2], t.tab_active[3], t.tab_active[4], 6)
            ide.rect(tab_x + 8, ed_y + TAB_BAR_H - 4, tw - 16, 2, t.accent[1], t.accent[2], t.accent[3], t.accent[4], 1)
        end
        if is_dirty then
            ide.rect(tab_x + 8, ed_y + 14, 6, 6, t.dirty_dot[1], t.dirty_dot[2], t.dirty_dot[3], t.dirty_dot[4], 3)
            ide.text(tab_x + 19, ed_y + 10, label, 12, draw_color(is_active and t.text_primary or t.text_muted))
        else
            ide.text(tab_x + 10, ed_y + 10, label, 12, draw_color(is_active and t.text_primary or t.text_muted))
        end
        table.insert(STATE.tab_rects, { idx = idx, x = tab_x, w = tw })
        tab_x = tab_x + tw + 4
    end
    ide.pop_clip()
    ide.rect(ed_x + 10, ed_y + TAB_BAR_H, ed_w - 20, 1, draw_color(t.island_border))

    local code_top = ed_y + TAB_BAR_H + 8
    local code_h = math.max(40, body_h - TAB_BAR_H - 14)
    local cw = ide.char_width(CODE_FONT_SIZE)
    local caret_screen_x, caret_screen_y = ed_x + GUTTER_W, code_top
    local sel_s, sel_e = normalized_selection()

    ide.push_clip(ed_x + 4, code_top - 2, ed_w - 8, code_h)
    local visible_lines = math.floor(code_h / LINE_H) + 2
    local first_line = math.floor(STATE.editor_scroll / LINE_H) + 1
    local line_offset_y = -(STATE.editor_scroll % LINE_H)
    local file_diags = STATE.active_file and STATE.diagnostics[STATE.active_file] or nil

    for i = 0, visible_lines - 1 do
        local ln = first_line + i
        local text = STATE.lines[ln]
        if not text then break end
        local ly = code_top + i * LINE_H + line_offset_y

        if ln == STATE.cursor_line and not sel_s then
            ide.rect(ed_x + 6, ly - 1, ed_w - 12, LINE_H, t.active_line[1], t.active_line[2], t.active_line[3], t.active_line[4], 4)
        end

        -- Find match highlights
        if STATE.find and #STATE.find.matches > 0 then
            for midx, m in ipairs(STATE.find.matches) do
                if m.line == ln then
                    local mc = (midx == STATE.find.current) and t.find_current or t.find_match
                    ide.rect(ed_x + GUTTER_W + m.col * cw, ly - 1, m.len * cw, LINE_H, mc[1], mc[2], mc[3], mc[4], 3)
                end
            end
        end

        -- Selection highlight
        if sel_s and ln >= sel_s.line and ln <= sel_e.line then
            local c0 = (ln == sel_s.line) and sel_s.col or 0
            local c1 = (ln == sel_e.line) and sel_e.col or (#text + 1)
            if c1 > c0 then
                ide.rect(ed_x + GUTTER_W + c0 * cw, ly - 1, (c1 - c0) * cw, LINE_H, t.selection_bg[1], t.selection_bg[2], t.selection_bg[3], t.selection_bg[4], 3)
            end
        end

        ide.text(ed_x + 10, ly, string.format("%4d", ln), 12, draw_color(t.text_muted))
        draw_highlighted_line(ed_x + GUTTER_W, ly, text, cw, t)

        if file_diags then
            for _, d in ipairs(file_diags) do
                if d.range and d.range.start and (d.range.start.line + 1) == ln then
                    local sx = ed_x + GUTTER_W + (d.range.start.col or d.range.start.character or 0) * cw
                    local end_c = d.range["end"] and (d.range["end"].col or d.range["end"].character) or 2
                    local sw = math.max(cw * 2, (end_c - (d.range.start.col or 0)) * cw)
                    ide.rect(sx, ly + LINE_H - 3, sw, 2, draw_color(t.error_bg))
                end
            end
        end

        if ln == STATE.cursor_line and STATE.focus == "editor" then
            local cx = ed_x + GUTTER_W + STATE.cursor_col * cw
            caret_screen_x, caret_screen_y = cx, ly
            ide.rect(cx, ly, 2, LINE_H - 2, t.accent[1], t.accent[2], t.accent[3], t.accent[4], 1)
        end
    end
    ide.pop_clip()

    -- Floating Inline Find Bar (`Cmd+F`)
    if STATE.find then
        local fw, fh = 320, 34
        local fx, fy = ed_x + ed_w - fw - 14, code_top + 4
        ide.rect(fx + 2, fy + 3, fw, fh, t.popup_shadow[1], t.popup_shadow[2], t.popup_shadow[3], t.popup_shadow[4], 8)
        ide.rect(fx - 1, fy - 1, fw + 2, fh + 2, t.accent[1], t.accent[2], t.accent[3], 0.6, 8)
        ide.rect(fx, fy, fw, fh, t.popup_bg[1], t.popup_bg[2], t.popup_bg[3], t.popup_bg[4], 7)
        local qtext = #STATE.find.query > 0 and STATE.find.query or "Find…"
        ide.text(fx + 10, fy + 9, qtext, 12.5, draw_color(#STATE.find.query > 0 and t.text_primary or t.text_muted))
        local count_str = #STATE.find.matches > 0 and string.format("%d/%d", STATE.find.current, #STATE.find.matches) or "0/0"
        ide.text(fx + fw - 52, fy + 10, count_str, 11.5, draw_color(t.text_muted))
    end

    -- Bottom Terminal Drawer (`Cmd+J`)
    if STATE.term.open then
        local ty = h - STATUS_H - PAD - TERM_H
        local tw = w - PAD * 2
        draw_island(PAD, ty, tw, TERM_H, 10, t.term_bg)
        local t_title = STATE.focus == "terminal" and "Terminal (focused — Cmd+J to hide)" or "Terminal (click to focus)"
        ide.text(PAD + 12, ty + 8, t_title, 12, draw_color(STATE.focus == "terminal" and t.accent or t.text_muted))
        ide.rect(PAD + 10, ty + 28, tw - 20, 1, draw_color(t.island_border))
        ide.push_clip(PAD + 8, ty + 32, tw - 16, TERM_H - 38)
        local max_tlines = math.floor((TERM_H - 40) / TERM_LINE_H)
        local total = #STATE.term.lines
        local start_t = math.max(1, total - max_tlines + 1)
        for i = start_t, total do
            ide.text(PAD + 12, ty + 34 + (i - start_t) * TERM_LINE_H, STATE.term.lines[i] or "", 12, draw_color(t.text_primary))
        end
        ide.pop_clip()
    end

    -- LSP Hover Docs Card (`Cmd+K`)
    if STATE.hover and #STATE.hover.lines > 0 then
        local hw = 520
        local hh = #STATE.hover.lines * 18 + 16
        local hx = math.min(caret_screen_x, w - hw - PAD)
        local hy = math.min(caret_screen_y + LINE_H + 6, h - STATUS_H - hh - PAD)
        ide.rect(hx + 2, hy + 4, hw, hh, t.popup_shadow[1], t.popup_shadow[2], t.popup_shadow[3], t.popup_shadow[4], 9)
        ide.rect(hx - 1, hy - 1, hw + 2, hh + 2, t.island_border[1], t.island_border[2], t.island_border[3], t.island_border[4], 9)
        ide.rect(hx, hy, hw, hh, t.popup_bg[1], t.popup_bg[2], t.popup_bg[3], t.popup_bg[4], 8)
        ide.push_clip(hx + 8, hy + 6, hw - 16, hh - 12)
        for i, hl in ipairs(STATE.hover.lines) do
            ide.text(hx + 12, hy + 8 + (i - 1) * 18, hl, 12, draw_color(t.text_primary))
        end
        ide.pop_clip()
    end

    -- LSP Completion Popup
    if STATE.completion and #STATE.completion.items > 0 then
        local pw = 320
        local ph = #STATE.completion.items * ROW_H + 12
        local px = math.min(caret_screen_x, w - pw - PAD)
        local py = math.min(caret_screen_y + LINE_H + 4, h - STATUS_H - ph - PAD)
        ide.rect(px + 2, py + 4, pw, ph, t.popup_shadow[1], t.popup_shadow[2], t.popup_shadow[3], t.popup_shadow[4], 9)
        ide.rect(px - 1, py - 1, pw + 2, ph + 2, t.island_border[1], t.island_border[2], t.island_border[3], t.island_border[4], 9)
        ide.rect(px, py, pw, ph, t.popup_bg[1], t.popup_bg[2], t.popup_bg[3], t.popup_bg[4], 8)
        ide.push_clip(px + 4, py + 4, pw - 8, ph - 8)
        for idx, item in ipairs(STATE.completion.items) do
            local iy = py + 6 + (idx - 1) * ROW_H
            if idx == STATE.completion.selected then
                ide.rect(px + 6, iy, pw - 12, ROW_H - 2, t.row_selected[1], t.row_selected[2], t.row_selected[3], t.row_selected[4], 5)
            end
            ide.text(px + 12, iy + 4, item.label or "", 12.5, draw_color(t.text_primary))
        end
        ide.pop_clip()
    end

    -- Workspace Grep Modal (`Cmd+Shift+F`)
    if STATE.grep then
        local mw = math.min(680, w - 60)
        local mh = math.min(460, 62 + math.max(1, math.min(14, #STATE.grep.results)) * ROW_H + 12)
        local mx = (w - mw) * 0.5
        local my = 64
        ide.rect(mx + 3, my + 6, mw, mh, t.popup_shadow[1], t.popup_shadow[2], t.popup_shadow[3], t.popup_shadow[4], 12)
        ide.rect(mx - 1, my - 1, mw + 2, mh + 2, t.accent[1], t.accent[2], t.accent[3], 0.6, 11)
        ide.rect(mx, my, mw, mh, t.popup_bg[1], t.popup_bg[2], t.popup_bg[3], t.popup_bg[4], 10)
        local prompt = #STATE.grep.query > 0 and STATE.grep.query or "Find in Files (press Enter to search)…"
        ide.text(mx + 16, my + 14, prompt, 14, draw_color(#STATE.grep.query > 0 and t.text_primary or t.text_muted))
        local tag = STATE.grep.done and string.format("%d hits", #STATE.grep.results) or "searching…"
        ide.text(mx + mw - 92, my + 16, tag, 11.5, draw_color(t.text_muted))
        ide.rect(mx + 12, my + 42, mw - 24, 1, draw_color(t.island_border))
        ide.push_clip(mx + 6, my + 48, mw - 12, mh - 54)
        for idx = 1, math.min(14, #STATE.grep.results) do
            local hit = STATE.grep.results[idx]
            local iy = my + 50 + (idx - 1) * ROW_H
            if idx == STATE.grep.selected then
                ide.rect(mx + 8, iy, mw - 16, ROW_H - 2, t.row_selected[1], t.row_selected[2], t.row_selected[3], t.row_selected[4], 6)
            end
            local loc = string.format("%s:%d  ", hit.rel, hit.line)
            ide.text(mx + 14, iy + 4, loc, 12, draw_color(t.accent))
            ide.text(mx + 14 + #loc * ide.char_width(12), iy + 4, hit.text, 12, draw_color(t.text_primary))
        end
        ide.pop_clip()
    end

    -- Quick Open Modal (`Cmd+P`)
    if STATE.quick_open then
        local mw = math.min(580, w - 80)
        local mh = math.min(420, 56 + math.max(1, #STATE.quick_open.items) * ROW_H + 12)
        local mx = (w - mw) * 0.5
        local my = 72
        ide.rect(mx + 3, my + 6, mw, mh, t.popup_shadow[1], t.popup_shadow[2], t.popup_shadow[3], t.popup_shadow[4], 12)
        ide.rect(mx - 1, my - 1, mw + 2, mh + 2, t.accent[1], t.accent[2], t.accent[3], 0.55, 11)
        ide.rect(mx, my, mw, mh, t.popup_bg[1], t.popup_bg[2], t.popup_bg[3], t.popup_bg[4], 10)
        local prompt = #STATE.quick_open.query > 0 and STATE.quick_open.query or "Search files…"
        ide.text(mx + 16, my + 14, prompt, 14, draw_color(#STATE.quick_open.query > 0 and t.text_primary or t.text_muted))
        ide.rect(mx + 12, my + 42, mw - 24, 1, draw_color(t.island_border))
        ide.push_clip(mx + 6, my + 48, mw - 12, mh - 54)
        for idx, item in ipairs(STATE.quick_open.items) do
            local iy = my + 50 + (idx - 1) * ROW_H
            if idx == STATE.quick_open.selected then
                ide.rect(mx + 8, iy, mw - 16, ROW_H - 2, t.row_selected[1], t.row_selected[2], t.row_selected[3], t.row_selected[4], 6)
            end
            local label = item.path:gsub("^" .. STATE.root:gsub("([%-%.%+%[%]%(%)%$%^%%%?%*])", "%%%1") .. "/", "")
            ide.text(mx + 14, iy + 4, label, 12.5, draw_color(t.text_primary))
        end
        ide.pop_clip()
    end

    -- Bottom Status Bar Island
    local st_y = h - STATUS_H - PAD + 4
    ide.rect(PAD, st_y, w - PAD * 2, STATUS_H - 4, t.status_bg[1], t.status_bg[2], t.status_bg[3], t.status_bg[4], 7)
    local info = ide.server_info()
    local srv_label = info and string.format("openidea-server v%s (%s)", info.version, info.os) or "Standalone"
    local diag_count = file_diags and #file_diags or 0
    local extra = STATE.status_msg and ("   |   " .. STATE.status_msg) or ""
    local status = string.format(
        "%s   |   Ln %d, Col %d   |   %s   |   Diags: %d   |   Reloads: %d%s",
        srv_label, STATE.cursor_line, STATE.cursor_col + 1, STATE.language or "plain", diag_count, ctx.reload_count, extra
    )
    ide.text(PAD + 12, st_y + 5, status, 11.5, draw_color(t.text_muted))
end
