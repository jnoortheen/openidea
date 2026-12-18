-- Unified Auxiliary Window Entry Point (Settings, Diff, Clone, New Project, Connect, Deployment, Detached Editor)
local UI = require("ui")

STATE.mouse = STATE.mouse or { x = 0, y = 0, down = false, up = false, clicked = false }
STATE.settings_tree = STATE.settings_tree or { scroll_y = 0, selected_index = 1 }
STATE.search_input = STATE.search_input or { value = "", focused = false }
STATE.clone_url = STATE.clone_url or { value = "", focused = true }
STATE.zoom_slider = STATE.zoom_slider or { dragging = false }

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
        UI.checkbox(rx + 20, 98, "Show line numbers & folding gutter", true, mouse)
        UI.checkbox(rx + 20, 128, "Highlight matching brackets", true, mouse)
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
        UI.virtual_list(12, 54, left_w - 4, ctx.height - 70, SETTINGS_CATEGORIES, STATE.settings_tree, { row_h = 28 }, mouse)

        local rx = left_w + 20
        local rw = ctx.width - rx - 10
        UI.fill_rect(rx, 10, rw, ctx.height - 20, p.bg_elev, 10)
        UI.stroke_rect(rx, 10, rw, ctx.height - 20, 1, p.border, 10)
        local active = SETTINGS_CATEGORIES[STATE.settings_tree.selected_index or 1] or SETTINGS_CATEGORIES[1]
        UI.draw_text(rx + 20, 24, active.label, 16, p.fg, { font = "ui", bold = true })
        render_settings_body(rx, rw, active.id, p, mouse)
    elseif kind == "clone" then
        UI.fill_rect(16, 16, ctx.width - 32, ctx.height - 32, p.bg_elev, 10)
        UI.stroke_rect(16, 16, ctx.width - 32, ctx.height - 32, 1, p.border, 10)
        UI.draw_text(32, 32, "Clone Repository", 16, p.fg, { font = "ui", bold = true })
        UI.draw_text(32, 68, "Repository URL", 12.5, p.fg_muted, { font = "ui" })
        UI.input(32, 90, ctx.width - 64, 30, STATE.clone_url, { placeholder = "https://github.com/org/repo.git" }, mouse)
        if UI.button(ctx.width - 124, ctx.height - 64, 92, 30, { label = "Clone", variant = "primary" }, mouse) then
            ide.close_window(kind)
        end
    else
        UI.fill_rect(12, 12, ctx.width - 24, ctx.height - 24, p.bg_elev, 10)
        UI.stroke_rect(12, 12, ctx.width - 24, ctx.height - 24, 1, p.border, 10)
        UI.empty_state(12, 12, ctx.width - 24, ctx.height - 24, "Auxiliary Window: " .. kind, "Press Esc to close")
    end

    STATE.mouse.clicked = false
    STATE.mouse.up = false
end
