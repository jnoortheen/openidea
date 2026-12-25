-- Feature: Welcome Screen (Recent Projects, Open, Clone, New Project, Remote Dev, Settings)
local UI = require("ui")

local M = {}

function M.render(rect, state, on_action, mouse)
    state.recent_list = state.recent_list or { scroll_y = 0, selected_index = 1 }
    local p = UI.palette()

    local card_w = math.min(680, rect.w - 48)
    local card_h = math.min(440, rect.h - 48)
    local cx = math.floor(rect.x + (rect.w - card_w) * 0.5)
    local cy = math.floor(rect.y + (rect.h - card_h) * 0.5)

    UI.fill_rect(cx, cy, card_w, card_h, p.bg_elev, 12)
    UI.stroke_rect(cx, cy, card_w, card_h, 1, p.border, 12)

    UI.draw_text(cx + 24, cy + 22, "OpenIDEA Metal", 20, p.fg, { font = "ui", bold = true })
    UI.draw_text(cx + 24, cy + 50, ide.t("Recent Projects"), 12.5, p.fg_muted, { font = "ui" })

    -- Top quick actions
    local bx = cx + card_w - 24
    local actions = {
        { id = "settings.open", label = "Settings", w = 78 },
        { id = "remote.connect", label = "Remote", w = 74 },
        { id = "vcs.clone", label = "Clone", w = 66 },
        { id = "file.openDialog", label = "Open...", w = 76, primary = true },
    }
    for _, a in ipairs(actions) do
        bx -= a.w
        if UI.button(bx, cy + 20, a.w, 28, { label = a.label, variant = a.primary and "primary" or "secondary" }, mouse) then
            if on_action then
                on_action(a.id)
            end
        end
        bx -= 8
    end

    local recent = ide.recent_projects() or {}
    local items = {}
    for _, path in ipairs(recent) do
        table.insert(items, {
            id = path,
            label = path:match("([^/]+)$") or path,
            secondary = path,
            icon = "nodes/folder",
            path = path,
        })
    end

    local list_y = cy + 74
    local list_h = card_h - 90
    if #items == 0 then
        UI.empty_state(cx + 16, list_y, card_w - 32, list_h, "No recent projects", "Open a file or folder to get started")
    else
        local res = UI.virtual_list(cx + 12, list_y, card_w - 24, list_h, items, state.recent_list, { row_h = 30 }, mouse)
        if res.clicked_index and on_action then
            local chosen = items[res.clicked_index]
            if chosen and chosen.path then
                on_action("welcome.openProject", chosen.path)
            else
                on_action("welcome.close")
            end
        end
    end
end

return M
