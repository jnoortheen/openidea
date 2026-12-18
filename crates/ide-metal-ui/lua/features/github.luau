-- Feature: GitHub Tool Window (Pull Requests & Issues via `github_*` RPC)
local UI = require("ui")

local M = {}

function M.refresh(state)
    state.tab = state.tab or "prs"
    state.list = state.list or { scroll_y = 0, selected_index = 1 }
    local cmd = state.tab == "issues" and "github_list_issues" or "github_list_prs"
    local res, err = ide.invoke(cmd, {})
    if err or type(res) ~= "table" then
        state.items = state.items or {}
        return
    end
    local items = {}
    for _, it in ipairs(res) do
        table.insert(items, {
            id = tostring(it.number or it.id),
            label = "#" .. tostring(it.number or "") .. " " .. tostring(it.title or ""),
            secondary = tostring(it.author or ""),
            badge = tostring(it.state or "OPEN"),
            body = tostring(it.body or ""),
        })
    end
    state.items = items
end

function M.render(rect, state, mouse)
    state.tab = state.tab or "prs"
    state.list = state.list or { scroll_y = 0, selected_index = 1 }
    state.items = state.items or {}

    local bar_h = 30
    if UI.button(rect.x + 8, rect.y + 3, 96, 24, { label = "Pull Requests", variant = state.tab == "prs" and "primary" or "ghost" }, mouse) then
        state.tab = "prs"
        M.refresh(state)
    end
    if UI.button(rect.x + 108, rect.y + 3, 66, 24, { label = "Issues", variant = state.tab == "issues" and "primary" or "ghost" }, mouse) then
        state.tab = "issues"
        M.refresh(state)
    end
    if UI.button(rect.x + rect.w - 72, rect.y + 3, 64, 24, { label = "Refresh", variant = "ghost" }, mouse) then
        M.refresh(state)
    end

    local body_y = rect.y + bar_h
    local body_h = math.max(0, rect.h - bar_h)
    if #state.items == 0 then
        UI.empty_state(rect.x, body_y, rect.w, body_h, "No GitHub items loaded", "Click Refresh when connected to openidea-server")
        return
    end
    UI.virtual_list(rect.x, body_y, rect.w, body_h, state.items, state.list, { row_h = 28 }, mouse)
end

return M
