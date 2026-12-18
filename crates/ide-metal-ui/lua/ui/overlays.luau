-- Overlays & Popups: Popup, Menu/ContextMenu, Dialog, PickerPopup, Tooltip
local T = require("ui/tokens")
local Controls = require("ui/controls")
local List = require("ui/list")

local M = {}

--- Draw a clamped floating popup surface with drop shadow and border.
function M.popup(x, y, w, h, vw, vh)
    local p = T.palette()
    local px = math.max(8, math.min(vw - w - 8, x))
    local py = math.max(8, math.min(vh - h - 8, y))
    T.fill_rect(px + 2, py + 4, w, h, { r = 0, g = 0, b = 0, a = p.dark and 0.42 or 0.14 }, 10)
    T.fill_rect(px, py, w, h, p.bg_popup, 8)
    T.stroke_rect(px, py, w, h, 1, p.border_strong, 8)
    return px, py
end

--- Context / Dropdown Menu. items = { { id, label, shortcut?, icon?, disabled?, separator? } }
--- Returns clicked item id or nil.
function M.menu(x, y, w, items, vw, vh, mouse)
    local p = T.palette()
    local ui_font = { font = "ui" }
    local row_h = 26
    local sep_h = 9
    local total_h = 8
    for _, it in ipairs(items) do
        total_h += it.separator and sep_h or row_h
    end

    local px, py = M.popup(x, y, w, total_h, vw, vh)
    local cy = py + 4
    local clicked = nil

    for _, it in ipairs(items) do
        if it.separator then
            ide.line(px + 8, cy + 4, px + w - 8, cy + 4, 1, p.border.r, p.border.g, p.border.b, p.border.a)
            cy += sep_h
        else
            local disabled = it.disabled == true
            local hovered = (not disabled) and mouse and T.hit(mouse.x, mouse.y, px + 4, cy, w - 8, row_h) or false
            if hovered then
                T.fill_rect(px + 4, cy, w - 8, row_h, p.bg_selected, 5)
                ide.set_cursor("pointer")
            end
            local tx = px + 12
            if it.icon then
                T.draw_icon(it.icon, tx, cy + 5, 15, disabled and p.fg_subtle or p.fg_muted, p.dark)
                tx += 20
            end
            T.draw_text(tx, cy + 5, it.label or "", 13, disabled and p.fg_subtle or p.fg, ui_font)
            if it.shortcut then
                local sw = ide.measure_text(it.shortcut, 11.5, ui_font)
                T.draw_text(px + w - sw - 12, cy + 6, it.shortcut, 11.5, p.fg_muted, ui_font)
            end
            if hovered and mouse and mouse.clicked then
                clicked = it.id
            end
            cy += row_h
        end
    end

    return clicked, px, py, total_h
end

--- Modal Dialog frame. Returns { body = rect, closed = bool, action_id = string? }
function M.dialog(vw, vh, opts, mouse)
    local p = T.palette()
    local w = math.min(vw - 40, opts.w or 520)
    local h = math.min(vh - 40, opts.h or 360)
    local x = math.floor((vw - w) * 0.5)
    local y = math.floor((vh - h) * 0.5)

    -- Scrim backdrop
    T.fill_rect(0, 0, vw, vh, { r = 0, g = 0, b = 0, a = p.dark and 0.45 or 0.20 }, 0)
    M.popup(x, y, w, h, vw, vh)

    local header_h = 40
    local footer_h = opts.actions and #opts.actions > 0 and 48 or 0
    local title_font = { font = "ui", bold = true }
    T.draw_text(x + 16, y + 12, opts.title or "", 14, p.fg, title_font)
    ide.line(x, y + header_h, x + w, y + header_h, 1, p.border.r, p.border.g, p.border.b, p.border.a)

    local closed = Controls.button(x + w - 34, y + 8, 24, 24, { label = "x", variant = "ghost" }, mouse)

    local action_id = nil
    if footer_h > 0 then
        local fy = y + h - footer_h
        ide.line(x, fy, x + w, fy, 1, p.border.r, p.border.g, p.border.b, p.border.a)
        local bx = x + w - 12
        for i = #opts.actions, 1, -1 do
            local act = opts.actions[i]
            local bw = math.max(76, ide.measure_text(act.label, 13, { font = "ui" }) + 26)
            bx -= bw
            if Controls.button(bx, fy + 10, bw, 28, {
                label = act.label,
                variant = act.primary and "primary" or "secondary",
            }, mouse) then
                action_id = act.id
            end
            bx -= 8
        end
    end

    return {
        body = { x = x + 16, y = y + header_h + 12, w = w - 32, h = h - header_h - footer_h - 24 },
        closed = closed,
        action_id = action_id,
    }
end

--- PickerPopup (Quick Open / Search Everywhere / Command Palette)
--- state = { query = { value = "", focused = true }, list = { scroll_y = 0, selected_index = 1 } }
function M.picker_popup(vw, vh, opts, items, state, mouse)
    local w = math.min(vw - 48, opts.w or 580)
    local h = math.min(vh - 96, opts.h or 400)
    local x = math.floor((vw - w) * 0.5)
    local y = math.max(48, math.floor(vh * 0.14))

    local px, py = M.popup(x, y, w, h, vw, vh)
    Controls.input(px + 10, py + 10, w - 20, 32, state.query, {
        placeholder = opts.placeholder or "Search...",
        icon = opts.icon or "general/search",
    }, mouse)

    local list_y = py + 50
    local list_h = h - 58
    if #items == 0 then
        Controls.empty_state(px, list_y, w, list_h, opts.empty_title or "No matches", nil)
        return { clicked_index = nil }
    end
    return List.virtual_list(px + 2, list_y, w - 4, list_h, items, state.list, { row_h = 28 }, mouse)
end

--- Hover Tooltip
function M.tooltip(x, y, text, vw, vh)
    local p = T.palette()
    local ui_font = { font = "ui" }
    local tw = ide.measure_text(text, 12, ui_font)
    local w = tw + 16
    local h = 24
    local px, py = M.popup(x + 10, y + 18, w, h, vw, vh)
    T.draw_text(px + 8, py + 5, text, 12, p.fg, ui_font)
end

return M
