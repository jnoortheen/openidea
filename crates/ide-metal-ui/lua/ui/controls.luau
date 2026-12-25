-- Interactive Controls: Button, IconButton, Input, Checkbox, Select, Slider, Chip, Kbd, EmptyState
local T = require("ui/tokens")

local M = {}

--- Button: opts = { label?, icon?, variant = "primary" | "secondary" | "ghost", disabled? }
function M.button(x, y, w, h, opts, mouse)
    local p = T.palette()
    local ui_font = { font = "ui", bold = opts.variant == "primary" }
    local disabled = opts.disabled == true
    local hovered = (not disabled) and mouse and T.hit(mouse.x, mouse.y, x, y, w, h) or false

    if hovered then
        ide.set_cursor("pointer")
    end

    local bg = nil
    local border = nil
    local fg = p.fg
    if opts.variant == "primary" then
        bg = p.accent
        fg = { r = 1, g = 1, b = 1, a = disabled and 0.55 or 1.0 }
    elseif opts.variant == "ghost" then
        if hovered then
            bg = p.bg_hover
        end
    else
        bg = hovered and p.bg_hover or p.bg_elev
        border = p.border_strong
    end

    if bg then
        T.fill_rect(x, y, w, h, { r = bg.r, g = bg.g, b = bg.b, a = disabled and 0.45 or (bg.a or 1.0) }, 6)
    end
    if border then
        T.stroke_rect(x, y, w, h, 1, border, 6)
    end

    local label = opts.label or ""
    local icon_sz = opts.icon_size or 15
    local text_w = #label > 0 and ide.measure_text(label, 13, ui_font) or 0
    local total_w = (opts.icon and icon_sz or 0) + (opts.icon and #label > 0 and 6 or 0) + text_w
    local cx = x + (w - total_w) * 0.5

    if opts.icon then
        T.draw_icon(opts.icon, cx, y + (h - icon_sz) * 0.5, icon_sz, fg, p.dark)
        cx += icon_sz + 6
    end
    if #label > 0 then
        T.draw_text(cx, y + (h - 15) * 0.5, label, 13, fg, ui_font)
    end

    return (not disabled) and hovered and mouse ~= nil and mouse.clicked == true
end

--- Single-line Text Input. state = { value = "", focused = false }
function M.input(x, y, w, h, state, opts, mouse)
    local p = T.palette()
    local ui_font = { font = "ui" }
    local hovered = mouse and T.hit(mouse.x, mouse.y, x, y, w, h) or false
    if hovered then
        ide.set_cursor("ibeam")
    end
    if mouse and mouse.clicked then
        state.focused = hovered
    end

    T.fill_rect(x, y, w, h, p.bg_input, 6)
    T.stroke_rect(x, y, w, h, state.focused and 1.5 or 1, state.focused and p.accent or p.border_strong, 6)

    ide.push_clip(x + 6, y, w - 12, h)
    local tx = x + 8
    if opts and opts.icon then
        T.draw_icon(opts.icon, tx, y + (h - 14) * 0.5, 14, p.fg_muted, p.dark)
        tx += 20
    end

    local val = state.value or ""
    if #val == 0 and opts and opts.placeholder then
        T.draw_text(tx, y + (h - 15) * 0.5, opts.placeholder, 13, p.fg_subtle, ui_font)
    else
        T.draw_text(tx, y + (h - 15) * 0.5, val, 13, p.fg, ui_font)
    end

    if state.focused then
        local cw = ide.measure_text(val, 13, ui_font)
        T.fill_rect(tx + cw + 1, y + 5, 1.5, h - 10, p.accent, 0)
    end
    ide.pop_clip()

    return state.focused
end

local function pop_utf8_char(s)
    local i = #s
    while i > 1 do
        local b = string.byte(s, i)
        if b < 0x80 or b >= 0xC0 then
            break
        end
        i -= 1
    end
    return s:sub(1, i - 1)
end

--- Handle keyboard events for a focused input state. Returns true if changed.
function M.input_handle_key(state, ev)
    if not state.focused then
        return false
    end
    local val = state.value or ""
    if ev.type == "key_down" then
        if ev.key_code == 51 then -- Backspace
            if #val > 0 then
                state.value = ev.cmd and "" or pop_utf8_char(val)
                return true
            end
        elseif ev.cmd and ev.text and ev.text:lower() == "v" then
            local clip = ide.clipboard_get()
            if clip and #clip > 0 then
                state.value = val .. clip:gsub("[\r\n]+", " ")
                return true
            end
        elseif ev.text and #ev.text > 0 and not ev.cmd and not ev.ctrl and ev.key_code ~= 36 and ev.key_code ~= 53 then
            state.value = val .. ev.text
            return true
        end
    end
    return false
end

--- Checkbox with label. Returns toggled boolean.
function M.checkbox(x, y, label, checked, mouse)
    local p = T.palette()
    local ui_font = { font = "ui" }
    local box = 16
    local tw = ide.measure_text(label, 13, ui_font)
    local hovered = mouse and T.hit(mouse.x, mouse.y, x, y, box + 8 + tw, 22) or false
    if hovered then
        ide.set_cursor("pointer")
    end

    local by = y + 3
    if checked then
        T.fill_rect(x, by, box, box, p.accent, 4)
        ide.line(x + 3.5, by + 8.5, x + 6.5, by + 11.5, 1.8, 1, 1, 1, 1)
        ide.line(x + 6.5, by + 11.5, x + 12.5, by + 4.5, 1.8, 1, 1, 1, 1)
    else
        T.fill_rect(x, by, box, box, p.bg_input, 4)
        T.stroke_rect(x, by, box, box, 1, hovered and p.accent or p.border_strong, 4)
    end
    T.draw_text(x + box + 8, y + 3, label, 13, p.fg, ui_font)

    return hovered and mouse ~= nil and mouse.clicked == true
end

--- Select dropdown trigger button. Returns true if clicked.
function M.select(x, y, w, h, selected_label, mouse)
    local p = T.palette()
    local ui_font = { font = "ui" }
    local hovered = mouse and T.hit(mouse.x, mouse.y, x, y, w, h) or false
    if hovered then
        ide.set_cursor("pointer")
    end

    T.fill_rect(x, y, w, h, hovered and p.bg_hover or p.bg_input, 6)
    T.stroke_rect(x, y, w, h, 1, hovered and p.accent or p.border_strong, 6)

    local shown = T.truncate_text(selected_label or "", w - 28, 13, ui_font)
    T.draw_text(x + 8, y + (h - 15) * 0.5, shown, 13, p.fg, ui_font)
    T.draw_text(x + w - 16, y + (h - 13) * 0.5, "v", 11, p.fg_muted, ui_font)

    return hovered and mouse ~= nil and mouse.clicked == true
end

--- Horizontal Slider (0..1). Returns updated value.
function M.slider(x, y, w, h, value, state, mouse)
    local p = T.palette()
    local v = math.max(0, math.min(1, value or 0))
    local hovered = mouse and T.hit(mouse.x, mouse.y, x, y, w, h) or false
    if hovered or state.dragging then
        ide.set_cursor("pointer")
    end
    if mouse then
        if mouse.down and hovered then
            state.dragging = true
        elseif mouse.up then
            state.dragging = false
        end
        if state.dragging and w > 0 then
            v = math.max(0, math.min(1, (mouse.x - x) / w))
        end
    end

    local cy = y + h * 0.5
    T.fill_rect(x, cy - 2, w, 4, p.border_strong, 2)
    T.fill_rect(x, cy - 2, w * v, 4, p.accent, 2)
    local kx = x + w * v
    T.fill_rect(kx - 7, cy - 7, 14, 14, p.bg_elev, 7)
    T.stroke_rect(kx - 7, cy - 7, 14, 14, 1.5, p.accent, 7)
    return v
end

--- Compact pill Chip / Badge.
function M.chip(x, y, label, opts)
    local p = T.palette()
    local ui_font = { font = "ui" }
    local tw = ide.measure_text(label, 11.5, ui_font)
    local w = tw + 14
    local h = 20
    local bg = (opts and opts.bg) or p.bg_hover
    local fg = (opts and opts.fg) or p.fg_muted
    T.fill_rect(x, y, w, h, bg, 10)
    T.draw_text(x + 7, y + 3, label, 11.5, fg, ui_font)
    return w
end

--- Keyboard shortcut badge (Kbd).
function M.kbd(x, y, shortcut)
    local p = T.palette()
    local font = { font = "mono" }
    local tw = ide.measure_text(shortcut, 11, font)
    local w = tw + 10
    local h = 19
    T.fill_rect(x, y, w, h, p.bg_hover, 4)
    T.stroke_rect(x, y, w, h, 1, p.border_strong, 4)
    T.draw_text(x + 5, y + 3, shortcut, 11, p.fg_muted, font)
    return w
end

--- Centered empty state message.
function M.empty_state(x, y, w, h, title, subtitle)
    local p = T.palette()
    local title_font = { font = "ui", bold = true }
    local sub_font = { font = "ui" }
    local tw = ide.measure_text(title, 14, title_font)
    local cy = y + h * 0.5 - (subtitle and 18 or 8)
    T.draw_text(x + (w - tw) * 0.5, cy, title, 14, p.fg_muted, title_font)
    if subtitle then
        local sw = ide.measure_text(subtitle, 12.5, sub_font)
        T.draw_text(x + (w - sw) * 0.5, cy + 22, subtitle, 12.5, p.fg_subtle, sub_font)
    end
end

return M
