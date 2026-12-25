-- Feature: Search Everywhere (Files, Actions) & Find in Files Overlay
local UI = require("ui")

local M = {}

function M.open(state, mode)
    state.open = true
    state.mode = mode or "files" -- "files" | "actions" | "text"
    state.query = state.query or { value = "", focused = true }
    state.query.focused = true
    state.list = { scroll_y = 0, selected_index = 1 }
    M.refresh(state)
end

function M.close(state)
    state.open = false
    if state.query then
        state.query.focused = false
    end
end

function M.refresh(state)
    local q = (state.query and state.query.value) or ""
    if state.mode == "actions" then
        local acts = ide.action_search(q) or {}
        local items = {}
        for _, a in ipairs(acts) do
            table.insert(items, {
                id = a.id,
                label = a.title,
                secondary = a.category or a.id,
                kind = "action",
            })
        end
        state.items = items
    elseif state.mode == "files" then
        local res, err = ide.invoke("find_files", { query = q, limit = 80 })
        local items = {}
        if not err and type(res) == "table" then
            for _, f in ipairs(res) do
                local path = type(f) == "table" and (f.path or f.rel_path) or tostring(f)
                table.insert(items, {
                    id = path,
                    label = path:match("([^/]+)$") or path,
                    secondary = path,
                    path = path,
                    kind = "file",
                })
            end
        end
        state.items = items
    else
        state.items = state.items or {}
        if #q >= 2 then
            local chan = ide.next_channel_id()
            local req = ide.next_request_id()
            if state.active_req_id then
                ide.cancel_request(state.active_req_id)
            end
            state.active_req_id = req
            state.search_channel = chan
            state.items = {}
            ide.invoke("search_start", {
                request = req,
                query = {
                    pattern = q,
                    isRegex = false,
                    caseSensitive = false,
                    wholeWord = false,
                    include = {},
                    exclude = {},
                    scope = { kind = "project" },
                    maxMatches = 200,
                },
                onEvent = chan,
            })
        end
    end
    state.list = state.list or { scroll_y = 0, selected_index = 1 }
    state.list.selected_index = math.max(1, math.min(#(state.items or {}), state.list.selected_index or 1))
end

function M.handle_key(state, ev, on_select)
    if not state.open then
        return false
    end
    if ev.key_code == 53 then -- Escape
        M.close(state)
        return true
    elseif ev.key_code == 125 then -- Down
        state.list.selected_index = math.min(#(state.items or {}), (state.list.selected_index or 1) + 1)
        return true
    elseif ev.key_code == 126 then -- Up
        state.list.selected_index = math.max(1, (state.list.selected_index or 1) - 1)
        return true
    elseif ev.key_code == 36 then -- Enter
        local item = (state.items or {})[state.list.selected_index or 1]
        M.close(state)
        if item and on_select then
            on_select(item)
        end
        return true
    elseif UI.input_handle_key(state.query, ev) then
        M.refresh(state)
        return true
    end
    return true
end

function M.render(vw, vh, state, on_select, mouse)
    if not state.open then
        return
    end
    local placeholder = state.mode == "actions" and "Search actions..."
        or (state.mode == "text" and "Find in files..." or "Go to file...")
    local res = UI.picker_popup(vw, vh, {
        placeholder = placeholder,
        empty_title = state.mode == "text" and "Type 2+ characters to grep workspace" or "No matches",
    }, state.items or {}, state, mouse)

    if res.clicked_index then
        local item = (state.items or {})[res.clicked_index]
        M.close(state)
        if item and on_select then
            on_select(item)
        end
    end
end

return M
