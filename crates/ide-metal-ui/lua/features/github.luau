-- Feature: GitHub Tool Window (Pull Requests & Issues via `github_*` RPC)
local UI = require("ui")

local M = {}

function M.refresh(state)
    state.tab = state.tab or "prs"
    state.list = state.list or { scroll_y = 0, selected_index = 1 }
    if state.tab == "issues" then
        local res, err = ide.invoke("gh_api", {
            repo = nil,
            request = {
                method = "GET",
                path = "issues?state=open&per_page=50",
                body = nil,
            },
        })
        if err then
            state.items = {}
            state.error = tostring(err)
            return
        end
        state.error = nil
        state.items = type(res) == "table" and res or {}
        return
    end

    local res, err = ide.invoke("gh_pr_list", {
        repo = nil,
        query = {
            state = "open",
            authorMe = false,
            reviewRequested = false,
            assigneeMe = false,
            search = "",
            limit = 50,
        },
    })
    if err or type(res) ~= "table" then
        state.items = state.items or {}
        state.error = err and tostring(err) or nil
        return
    end
    state.error = nil
    local items = {}
    for _, it in ipairs(res) do
        local author = type(it.author) == "table" and (it.author.login or "") or tostring(it.author or "")
        table.insert(items, {
            id = tostring(it.number or it.id),
            label = "#" .. tostring(it.number or "") .. " " .. tostring(it.title or ""),
            secondary = author,
            badge = tostring(it.state or "open"):upper(),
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
