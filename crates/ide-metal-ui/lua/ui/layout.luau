-- Layout & Navigation primitives: SplitPane, Tabs, Scrollbar, Toolbar, Breadcrumbs
local T = require("ui/tokens")

local M = {}

--- Compute horizontal or vertical split rects and render divider handle.
--- state = { ratio = 0.25, dragging = false }
function M.split_pane(x, y, w, h, opts, state, mouse)
    local vertical = opts.direction == "vertical"
    local min_a = opts.min_a or 120
    local min_b = opts.min_b or 120
    local gap = opts.gap or 8
    local total = vertical and h or w
    local ratio = state.ratio or opts.default_ratio or 0.25
    local size_a = math.floor(math.max(min_a, math.min(total - min_b - gap, total * ratio)))
    local size_b = math.max(0, total - size_a - gap)

    local rect_a, rect_b, handle
    if vertical then
        rect_a = { x = x, y = y, w = w, h = size_a }
        handle = { x = x, y = y + size_a, w = w, h = gap }
        rect_b = { x = x, y = y + size_a + gap, w = w, h = size_b }
    else
        rect_a = { x = x, y = y, w = size_a, h = h }
        handle = { x = x + size_a, y = y, w = gap, h = h }
        rect_b = { x = x + size_a + gap, y = y, w = size_b, h = h }
    end

    if mouse then
        local over = T.hit(mouse.x, mouse.y, handle.x, handle.y, handle.w, handle.h)
        if over or state.dragging then
            ide.set_cursor(vertical and "resize_ns" or "resize_ew")
        end
        if mouse.down and over then
            state.dragging = true
        elseif mouse.up then
            state.dragging = false
        end
        if state.dragging and total > 0 then
            local pos = vertical and (mouse.y - y) or (mouse.x - x)
            state.ratio = math.max(min_a / total, math.min((total - min_b - gap) / total, pos / total))
        end
    end

    if state.dragging then
        local p = T.palette()
        if vertical then
            T.fill_rect(handle.x, handle.y + gap * 0.5 - 1, handle.w, 2, p.accent, 1)
        else
            T.fill_rect(handle.x + gap * 0.5 - 1, handle.y, 2, handle.h, p.accent, 1)
        end
    end

    return rect_a, rect_b, handle
end

--- Render a horizontal tab strip. Returns { clicked_id, closed_id }.
function M.tabs(x, y, w, h, items, active_id, mouse)
    local p = T.palette()
    local ui_font = { font = "ui" }
    local result = { clicked_id = nil, closed_id = nil }

    ide.push_clip(x, y, w, h)
    T.fill_rect(x, y, w, h, p.bg_app, 0)
    ide.line(x, y + h - 0.5, x + w, y + h - 0.5, 1, p.border.r, p.border.g, p.border.b, p.border.a)

    local cx = x + 6
    for _, tab in ipairs(items) do
        local label = tab.title or tab.id
        local text_w = ide.measure_text(label, 12.5, ui_font)
        local icon_w = tab.icon and 18 or 0
        local close_w = tab.closable ~= false and 18 or 0
        local tw = math.min(220, math.max(72, 16 + icon_w + text_w + close_w))
        if cx + tw > x + w then
            break
        end

        local is_active = tab.id == active_id
        local hovered = mouse and T.hit(mouse.x, mouse.y, cx, y + 3, tw, h - 6) or false

        if is_active then
            T.fill_rect(cx, y + 4, tw, h - 8, p.bg_tab_active, 6)
            T.fill_rect(cx + 8, y + h - 2.5, tw - 16, 2, p.accent, 1)
        elseif hovered then
            T.fill_rect(cx, y + 4, tw, h - 8, p.bg_hover, 6)
        end

        local tx = cx + 8
        if tab.icon then
            T.draw_icon(tab.icon, tx, y + (h - 14) * 0.5, 14, p.fg_muted, p.dark)
            tx += 18
        end

        local avail = tw - (tx - cx) - close_w - 6
        local shown = T.truncate_text(label, avail, 12.5, ui_font)
        T.draw_text(tx, y + (h - 15) * 0.5, shown, 12.5, is_active and p.fg or p.fg_muted, ui_font)

        if tab.dirty then
            T.fill_rect(cx + tw - close_w - 2, y + h * 0.5 - 3, 6, 6, p.accent, 3)
        end

        local close_hit = false
        if tab.closable ~= false and (hovered or is_active) then
            local bx = cx + tw - 18
            local by = y + (h - 14) * 0.5
            close_hit = mouse and T.hit(mouse.x, mouse.y, bx - 2, by - 2, 16, 16) or false
            T.draw_text(bx + 2, by - 1, "x", 11, close_hit and p.fg or p.fg_muted, ui_font)
        end

        if mouse and mouse.clicked and hovered then
            if close_hit then
                result.closed_id = tab.id
            else
                result.clicked_id = tab.id
            end
        end

        cx += tw + 2
    end

    ide.pop_clip()
    return result
end

--- Render a vertical overlay scrollbar.
function M.scrollbar_v(x, y, w, h, scroll_y, content_h, viewport_h)
    if content_h <= viewport_h or viewport_h <= 0 then
        return
    end
    local p = T.palette()
    local ratio = math.min(1.0, viewport_h / content_h)
    local thumb_h = math.max(24, h * ratio)
    local max_scroll = math.max(1, content_h - viewport_h)
    local frac = math.max(0, math.min(1, scroll_y / max_scroll))
    local thumb_y = y + (h - thumb_h) * frac
    local c = { r = p.fg_subtle.r, g = p.fg_subtle.g, b = p.fg_subtle.b, a = 0.45 }
    T.fill_rect(x + 1, thumb_y, math.max(4, w - 2), thumb_h, c, 3)
end

--- Render a horizontal breadcrumb path bar. Returns clicked segment index or nil.
function M.breadcrumbs(x, y, w, h, segments, mouse)
    local p = T.palette()
    local ui_font = { font = "ui" }
    local clicked = nil
    ide.push_clip(x, y, w, h)
    local cx = x + 8
    for i, seg in ipairs(segments) do
        local label = type(seg) == "table" and seg.label or tostring(seg)
        local tw = ide.measure_text(label, 12, ui_font)
        local hovered = mouse and T.hit(mouse.x, mouse.y, cx - 3, y + 2, tw + 6, h - 4) or false
        if hovered then
            T.fill_rect(cx - 3, y + 2, tw + 6, h - 4, p.bg_hover, 4)
            ide.set_cursor("pointer")
        end
        T.draw_text(cx, y + (h - 14) * 0.5, label, 12, (i == #segments or hovered) and p.fg or p.fg_muted, ui_font)
        if mouse and mouse.clicked and hovered then
            clicked = i
        end
        cx += tw + 6
        if i < #segments then
            T.draw_text(cx, y + (h - 14) * 0.5, ">", 11, p.fg_subtle, ui_font)
            cx += 12
        end
    end
    ide.pop_clip()
    return clicked
end

--- Return a rect inset by `px` horizontally and `py` (defaults to `px`) vertically.
function M.inset(rect, px, py)
    local ix = px or 0
    local iy = py or ix
    return {
        x = rect.x + ix,
        y = rect.y + iy,
        w = math.max(0, rect.w - ix * 2),
        h = math.max(0, rect.h - iy * 2),
    }
end

--- Vertical stack layout cursor over `rect` with `gap` spacing.
--- Methods: `next(h)` returns `{ x, y, w, h }`; `rest()` returns remaining rect;
--- `bottom(h)` carves from the bottom edge.
function M.vstack(rect, gap)
    local g = gap or 6
    local top = rect.y
    local bot = rect.y + rect.h
    return {
        next = function(h)
            local r = { x = rect.x, y = top, w = rect.w, h = math.min(h, math.max(0, bot - top)) }
            top += h + g
            return r
        end,
        bottom = function(h)
            local ch = math.min(h, math.max(0, bot - top))
            bot -= ch
            local r = { x = rect.x, y = bot, w = rect.w, h = ch }
            bot -= g
            return r
        end,
        rest = function()
            return { x = rect.x, y = top, w = rect.w, h = math.max(0, bot - top) }
        end,
    }
end

--- Horizontal stack layout cursor over `rect` with `gap` spacing.
--- Methods: `next(w)` carves from left; `right(w)` carves from right; `rest()` returns remaining rect.
function M.hstack(rect, gap)
    local g = gap or 6
    local left = rect.x
    local right = rect.x + rect.w
    return {
        next = function(w)
            local cw = math.min(w, math.max(0, right - left))
            local r = { x = left, y = rect.y, w = cw, h = rect.h }
            left += cw + g
            return r
        end,
        right = function(w)
            local cw = math.min(w, math.max(0, right - left))
            right -= cw
            local r = { x = right, y = rect.y, w = cw, h = rect.h }
            right -= g
            return r
        end,
        rest = function()
            return { x = left, y = rect.y, w = math.max(0, right - left), h = rect.h }
        end,
    }
end

--- Draw an Islands elevated card and return its inset content rect.
function M.card(rect, pad, radius)
    local p = T.palette()
    local rad = radius or 10
    T.fill_rect(rect.x, rect.y, rect.w, rect.h, p.bg_elev, rad)
    T.stroke_rect(rect.x, rect.y, rect.w, rect.h, 1, p.border, rad)
    return M.inset(rect, pad or 12)
end

--- Render a compact top toolbar inside `rect` with a bottom divider.
--- `items` = { { id, label, variant?, right?, w? }, ... }
--- Returns `clicked_id, body_rect`.
function M.toolbar(rect, items, mouse, opts)
    local Controls = require("ui/controls")
    local p = T.palette()
    local bar_h = (opts and opts.height) or 32
    local bar = { x = rect.x + 8, y = rect.y + 4, w = math.max(0, rect.w - 16), h = bar_h - 8 }
    local hs = M.hstack(bar, 6)
    local clicked = nil
    for _, it in ipairs(items or {}) do
        local bw = it.w or math.max(54, ide.measure_text(it.label or "", 12, { font = "ui" }) + 18)
        local r = it.right and hs.right(bw) or hs.next(bw)
        if Controls.button(r.x, r.y, r.w, r.h, { label = it.label, variant = it.variant or "ghost" }, mouse) then
            clicked = it.id
        end
    end
    ide.line(rect.x, rect.y + bar_h, rect.x + rect.w, rect.y + bar_h, 1, p.border.r, p.border.g, p.border.b, p.border.a)
    local body = { x = rect.x, y = rect.y + bar_h + 1, w = rect.w, h = math.max(0, rect.h - bar_h - 1) }
    return clicked, body
end

return M
