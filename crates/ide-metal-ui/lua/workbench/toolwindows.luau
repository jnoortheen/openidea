-- Tool Window Stripe Rails (40px on bg_frame) & Rounded Content Islands (bg_app, 10px radius)
local UI = require("ui")

local M = {}

function M.stripe_rail(x, y, w, h, side, snap, mouse)
    local p = UI.palette()
    local toggled = nil
    local active_id = side == "left" and snap.active_left or snap.active_right

    local top_y = y + 2
    local bot_y = y + h - 34
    for _, tw in ipairs(snap.tool_windows) do
        local is_bottom_on_left = (side == "left" and tw.side == "bottom")
        if tw.side == side or is_bottom_on_left then
            local is_active = (tw.side == "bottom" and snap.active_bottom == tw.id) or (tw.id == active_id)
            local bx = x + math.floor((w - 30) * 0.5)
            local by = is_bottom_on_left and bot_y or top_y
            local bw, bh = 30, 30

            local hovered = mouse and UI.hit(mouse.x, mouse.y, bx, by, bw, bh) or false
            if hovered then
                ide.set_cursor("pointer")
            end
            if is_active then
                UI.fill_rect(bx, by, bw, bh, p.bg_hover, 6)
            elseif hovered then
                UI.fill_rect(bx, by, bw, bh, p.bg_toolbar_hover, 6)
            end
            UI.draw_icon(tw.icon, bx + 6, by + 6, 18, is_active and p.fg or p.fg_muted, p.dark)

            if tw.badge and #tw.badge > 0 then
                UI.fill_rect(bx + bw - 12, by + 2, 11, 11, p.accent, 5.5)
                UI.draw_text(bx + bw - 9, by + 1, tw.badge:sub(1, 2), 8.5, { r = 1, g = 1, b = 1, a = 1 }, { font = "ui", bold = true })
            end

            if hovered and mouse and mouse.clicked then
                toggled = tw.id
            end

            if is_bottom_on_left then
                bot_y -= 34
            else
                top_y += 34
            end
        end
    end

    -- Overflow "..." button at end of left top group (matches OpenIDEA left stripe)
    if side == "left" then
        local bx = x + math.floor((w - 30) * 0.5)
        local hovered = mouse and UI.hit(mouse.x, mouse.y, bx, top_y, 30, 30) or false
        if hovered then
            UI.fill_rect(bx, top_y, 30, 30, p.bg_toolbar_hover, 6)
            ide.set_cursor("pointer")
        end
        UI.draw_icon("general/moreHorizontal", bx + 7, top_y + 7, 16, p.fg_muted, p.dark)
    end

    return toggled
end

--- Render a docked Tool Window Island (`bg_app`, 10px corners, subtle 1px border, quiet header).
function M.dock_frame(x, y, w, h, tw, is_maximized, mouse)
    local p = UI.palette()
    local header_h = 30
    local island_border = p.dark and { r = 0.20, g = 0.21, b = 0.23, a = 1 } or { r = 0.86, g = 0.87, b = 0.89, a = 1 }

    UI.fill_rect(x, y, w, h, p.bg_app, p.radius_island)
    UI.stroke_rect(x, y, w, h, 1, island_border, p.radius_island)

    local ui_font = { font = "ui" }
    local title_w = ide.measure_text(tw.title, 12.5, ui_font)
    UI.draw_text(x + 12, y + 8, tw.title, 12.5, p.fg, ui_font)
    UI.draw_icon("general/chevronDown", x + 12 + title_w + 3, y + 9, 11, p.fg_muted, p.dark)

    -- Quiet hover-only hide button
    local header_hover = mouse and UI.hit(mouse.x, mouse.y, x, y, w, header_h) or false
    local close_clicked = false
    if header_hover then
        close_clicked = UI.button(x + w - 28, y + 3, 22, 22, { icon = "general/hide", variant = "ghost" }, mouse)
    end

    local _ = is_maximized
    return {
        content = { x = x + 1, y = y + header_h, w = math.max(0, w - 2), h = math.max(0, h - header_h - 1) },
        close_clicked = close_clicked,
        max_clicked = false,
    }
end

return M
