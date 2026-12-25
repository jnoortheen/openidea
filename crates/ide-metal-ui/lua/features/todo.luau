-- Feature: TODO / FIXME Tool Window (backed by `search_start` regex streaming)
local UI = require("ui")

local M = {}

function M.refresh(state)
    local chan = ide.next_channel_id()
    local req = ide.next_request_id()
    if state.active_req_id then
        ide.cancel_request(state.active_req_id)
    end
    state.active_req_id = req
    state.channel_id = chan
    state.items = {}
    state.list = state.list or { scroll_y = 0, selected_index = 1 }
    ide.invoke("search_start", {
        request = req,
        query = {
            pattern = "\\b(TODO|FIXME|HACK|XXX)\\b",
            isRegex = true,
            caseSensitive = true,
            wholeWord = false,
            include = {},
            exclude = {},
            scope = { kind = "project" },
            maxMatches = 300,
        },
        onEvent = chan,
    })
end

function M.render(rect, state, on_jump, mouse)
    state.filter = state.filter or "all" -- "all" | "TODO" | "FIXME"
    state.items = state.items or {}
    state.list = state.list or { scroll_y = 0, selected_index = 1 }

    local clicked, body = UI.toolbar(rect, {
        { id = "all", label = "All (" .. tostring(#state.items) .. ")", variant = state.filter == "all" and "primary" or "ghost" },
        { id = "TODO", label = "TODO", variant = state.filter == "TODO" and "primary" or "ghost" },
        { id = "FIXME", label = "FIXME", variant = state.filter == "FIXME" and "primary" or "ghost" },
        { id = "refresh", label = "Scan", variant = "secondary", right = true },
    }, mouse)

    if clicked == "refresh" then
        M.refresh(state)
    elseif clicked then
        state.filter = clicked
    end

    local shown = state.items
    if state.filter ~= "all" then
        shown = {}
        for _, it in ipairs(state.items) do
            if it.secondary and it.secondary:find(state.filter, 1, true) then
                table.insert(shown, it)
            end
        end
    end

    if #shown == 0 then
        UI.empty_state(body.x, body.y, body.w, body.h, "No TODO comments found", "Click Scan to search the workspace")
        return
    end
    local res = UI.virtual_list(body.x, body.y, body.w, body.h, shown, state.list, { row_h = 26 }, mouse)
    if res.clicked_index and on_jump then
        local it = shown[res.clicked_index]
        if it and it.path then
            on_jump(it.path, it.line or 0)
        end
    end
end

return M
