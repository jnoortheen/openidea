-- Editor Area Island (`bg_app`, 10px corners, quiet tabs, IDEA-style empty state)
local UI = require("ui")

local M = {}
local md_cache = {}

local function render_empty_editor(x, y, w, h)
    local p = UI.palette()
    local ui_font = { font = "ui" }
    local shortcuts = {
        { "Search Everywhere", "Shift+Shift" },
        { "Go to File", "Cmd+P" },
        { "Recent Files", "Cmd+E" },
        { "Find in Files", "Cmd+Shift+F" },
    }
    local row_h = 28
    local total_h = (#shortcuts + 1) * row_h
    local start_y = math.floor(y + (h - total_h) * 0.5)
    local block_x = math.floor(x + w * 0.5 - 92)

    for i, item in ipairs(shortcuts) do
        local ry = start_y + (i - 1) * row_h
        local lw = ide.measure_text(item[1], 13, ui_font)
        UI.draw_text(block_x, ry + 5, item[1], 13, p.fg_muted, ui_font)
        UI.draw_text(block_x + lw + 10, ry + 5, item[2], 12.5, p.fg, ui_font)
    end
    UI.draw_text(block_x, start_y + #shortcuts * row_h + 5, "Drop files here to open them", 13, p.fg_subtle, ui_font)
end

local function render_group(x, y, w, h, group, is_active_group, render_editor_fn, mouse)
    local p = UI.palette()
    local island_border = p.dark and { r = 0.20, g = 0.21, b = 0.23, a = 1 } or { r = 0.86, g = 0.87, b = 0.89, a = 1 }
    UI.fill_rect(x, y, w, h, p.bg_app, p.radius_island)
    UI.stroke_rect(x, y, w, h, 1, island_border, p.radius_island)

    local tab_h = 34
    if #group.tabs == 0 then
        render_empty_editor(x, y, w, h)
        return
    end

    local tab_items = {}
    for _, t in ipairs(group.tabs) do
        table.insert(tab_items, {
            id = t.id,
            title = (t.pinned and "[P] " or "") .. t.title,
            dirty = t.dirty,
            closable = not t.pinned,
        })
    end

    local tab_res = UI.tabs(x + 2, y + 2, math.max(0, w - 4), tab_h, tab_items, group.active_tab_id, mouse)
    if tab_res.closed_id then
        ide.wb_close_tab(tab_res.closed_id, group.id)
    elseif tab_res.clicked_id then
        for _, t in ipairs(group.tabs) do
            if t.id == tab_res.clicked_id then
                ide.wb_open_tab(t, group.id)
                break
            end
        end
    end

    local active_tab = nil
    for _, t in ipairs(group.tabs) do
        if t.id == group.active_tab_id then
            active_tab = t
            break
        end
    end

    local body_y = y + tab_h + 2
    local body_h = math.max(0, h - tab_h - 4)

    if not active_tab then
        render_empty_editor(x, body_y, w, body_h)
        return
    end

    local content_rect = { x = x + 1, y = body_y, w = math.max(0, w - 2), h = math.max(0, body_h) }

    if active_tab.kind == "image" then
        local dims = ide.image_size(active_tab.path)
        local iw = dims and math.min(content_rect.w - 32, dims.width) or 240
        local ih = dims and math.min(content_rect.h - 32, dims.height) or 180
        ide.image(
            active_tab.path,
            content_rect.x + (content_rect.w - iw) * 0.5,
            content_rect.y + (content_rect.h - ih) * 0.5,
            iw,
            ih,
            { radius = 6 }
        )
    elseif active_tab.kind == "markdown" then
        local content = md_cache[active_tab.path]
        if content == nil then
            content = ide.read_file(active_tab.path) or ""
            md_cache[active_tab.path] = content
        end
        UI.markdown_view(content_rect.x, content_rect.y, content_rect.w, content_rect.h, content, 0)
    elseif render_editor_fn then
        render_editor_fn(content_rect, active_tab, group)
    else
        UI.empty_state(content_rect.x, content_rect.y, content_rect.w, content_rect.h, active_tab.title, active_tab.path)
    end
    local _ = is_active_group
end

function M.render(x, y, w, h, snap, split_state, render_editor_fn, mouse)
    local p = UI.palette()
    if snap.split_layout == "single" or #snap.groups < 2 then
        local g = snap.groups[1]
        if g then
            render_group(x, y, w, h, g, true, render_editor_fn, mouse)
        end
        return
    end

    local dir = snap.split_layout == "vertical" and "vertical" or "horizontal"
    local rect_a, rect_b = UI.split_pane(
        x,
        y,
        w,
        h,
        { direction = dir, default_ratio = 0.5, min_a = 180, min_b = 180, gap = p.island_gap },
        split_state,
        mouse
    )
    render_group(rect_a.x, rect_a.y, rect_a.w, rect_a.h, snap.groups[1], snap.active_group_id == snap.groups[1].id, render_editor_fn, mouse)
    render_group(rect_b.x, rect_b.y, rect_b.w, rect_b.h, snap.groups[2], snap.active_group_id == snap.groups[2].id, render_editor_fn, mouse)
end

return M
