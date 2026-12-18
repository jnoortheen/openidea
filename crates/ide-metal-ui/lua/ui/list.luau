-- Virtualized List and Tree primitives
local T = require("ui/tokens")
local Layout = require("ui/layout")

local M = {}

--- Render a virtualized list of items: { id, label, secondary?, icon?, badge? }
--- state = { scroll_y = 0, selected_index = 1 }
--- Returns { clicked_index, double_clicked_index, hovered_index }
function M.virtual_list(x, y, w, h, items, state, opts, mouse)
    local p = T.palette()
    local row_h = (opts and opts.row_h) or 26
    local ui_font = { font = "ui" }
    local content_h = #items * row_h
    local max_scroll = math.max(0, content_h - h)
    state.scroll_y = math.max(0, math.min(max_scroll, state.scroll_y or 0))

    local first = math.max(1, math.floor(state.scroll_y / row_h) + 1)
    local last = math.min(#items, math.ceil((state.scroll_y + h) / row_h) + 1)

    local result = { clicked_index = nil, double_clicked_index = nil, hovered_index = nil }

    ide.push_clip(x, y, w, h)
    for i = first, last do
        local item = items[i]
        local ry = y + (i - 1) * row_h - state.scroll_y
        local selected = state.selected_index == i
        local hovered = mouse and T.hit(mouse.x, mouse.y, x, ry, w, row_h) or false

        if selected then
            T.fill_rect(x + 4, ry + 1, w - 8, row_h - 2, p.bg_selected, 5)
        elseif hovered then
            T.fill_rect(x + 4, ry + 1, w - 8, row_h - 2, p.bg_hover, 5)
        end

        local tx = x + 10 + ((item.depth or 0) * 16)
        if item.is_dir then
            local chev_icon = item.expanded and "general/chevronDown" or "general/chevronRight"
            T.draw_icon(chev_icon, tx - 2, ry + (row_h - 14) * 0.5, 14, p.fg_subtle, p.dark)
            tx += 16
        elseif item.depth ~= nil then
            tx += 16
        end

        if item.icon then
            T.draw_icon(item.icon, tx, ry + (row_h - 15) * 0.5, 15, p.fg_muted, p.dark)
            tx += 20
        end

        local badge_w = 0
        if item.badge then
            badge_w = ide.measure_text(item.badge, 11, ui_font) + 14
            T.draw_text(x + w - badge_w + 2, ry + (row_h - 13) * 0.5, item.badge, 11, p.fg_muted, ui_font)
        end

        local label = item.label or ""
        local avail = math.max(20, (x + w - badge_w - 10) - tx)
        local shown = T.truncate_text(label, avail, 13, ui_font)
        local text_color = item.color or (selected and p.fg or p.fg)
        T.draw_text(tx, ry + (row_h - 16) * 0.5, shown, 13, text_color, ui_font)

        if item.secondary then
            local lw = ide.measure_text(shown, 13, ui_font)
            local sec_x = tx + lw + 8
            local sec_avail = (x + w - badge_w - 10) - sec_x
            if sec_avail > 24 then
                local sec = T.truncate_text(item.secondary, sec_avail, 12, ui_font)
                T.draw_text(sec_x, ry + (row_h - 15) * 0.5, sec, 12, p.fg_muted, ui_font)
            end
        end

        if hovered then
            result.hovered_index = i
            if mouse and mouse.clicked then
                state.selected_index = i
                result.clicked_index = i
                if (mouse.click_count or 1) >= 2 then
                    result.double_clicked_index = i
                end
            end
        end
    end

    Layout.scrollbar_v(x + w - 8, y + 2, 6, h - 4, state.scroll_y, content_h, h)
    ide.pop_clip()

    return result
end

--- Flatten a hierarchical tree of nodes `{ id, label, icon?, is_dir?, expanded?, children? }`
--- into a flat list suitable for `virtual_list`.
function M.flatten_tree(nodes, depth, out)
    out = out or {}
    depth = depth or 0
    for _, node in ipairs(nodes) do
        table.insert(out, {
            id = node.id,
            label = node.label,
            secondary = node.secondary,
            icon = node.icon,
            badge = node.badge,
            color = node.color,
            is_dir = node.is_dir,
            expanded = node.expanded,
            depth = depth,
            node = node,
        })
        if node.is_dir and node.expanded and node.children then
            M.flatten_tree(node.children, depth + 1, out)
        end
    end
    return out
end

function M.virtual_tree(x, y, w, h, roots, state, opts, mouse)
    local flat = M.flatten_tree(roots, 0, {})
    local res = M.virtual_list(x, y, w, h, flat, state, opts, mouse)
    res.items = flat
    if res.clicked_index then
        local item = flat[res.clicked_index]
        if item and item.is_dir then
            item.node.expanded = not item.node.expanded
        end
    end
    return res
end

return M
