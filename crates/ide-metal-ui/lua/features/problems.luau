-- Feature: Code Insight / Problems Tool Window
local UI = require("ui")

local M = {}

function M.render(rect, state, buf_ids, on_jump, mouse)
    state.list = state.list or { scroll_y = 0, selected_index = 1 }
    state.filter = state.filter or "all" -- "all" | "error" | "warning"

    local p = UI.palette()
    local items = {}
    for _, buf_id in ipairs(buf_ids or {}) do
        local diags = ide.ed_get_diagnostics(buf_id) or {}
        for idx, d in ipairs(diags) do
            if state.filter == "all" or d.severity == state.filter then
                local col = d.severity == "error" and p.danger or (d.severity == "warning" and p.warning or p.accent)
                table.insert(items, {
                    id = buf_id .. ":" .. tostring(idx),
                    label = d.message,
                    secondary = buf_id .. ":" .. tostring(d.line + 1),
                    badge = d.severity:upper():sub(1, 4),
                    color = col,
                    buf_id = buf_id,
                    line = d.line,
                    col = d.start_col,
                })
            end
        end
    end
    ide.wb_set_badge("problems", #items > 0 and tostring(#items) or nil)

    local bar_h = 28
    local bx = rect.x + 8
    for _, f in ipairs({ { id = "all", label = "All" }, { id = "error", label = "Errors" }, { id = "warning", label = "Warnings" } }) do
        if UI.button(bx, rect.y + 3, 66, 22, { label = f.label, variant = state.filter == f.id and "primary" or "ghost" }, mouse) then
            state.filter = f.id
        end
        bx += 70
    end

    local body_y = rect.y + bar_h
    local body_h = math.max(0, rect.h - bar_h)
    if #items == 0 then
        UI.empty_state(rect.x, body_y, rect.w, body_h, ide.t("No problems found"), nil)
        return
    end
    local res = UI.virtual_list(rect.x, body_y, rect.w, body_h, items, state.list, { row_h = 25 }, mouse)
    if res.clicked_index then
        local it = items[res.clicked_index]
        if it and on_jump then
            on_jump(it.buf_id, it.line, it.col)
        end
    end
end

return M
