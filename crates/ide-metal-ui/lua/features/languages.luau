-- Feature: Language & Framework Inspector (Routes, Cucumber Steps, Dependencies)
local UI = require("ui")

local M = {}

function M.refresh(state, active_doc_id)
    state.tab = state.tab or "routes"
    state.list = state.list or { scroll_y = 0, selected_index = 1 }
    local items = {}
    if state.tab == "routes" then
        local res, err = ide.invoke("python_route_sources", {})
        if not err and type(res) == "table" then
            for _, r in ipairs(res) do
                table.insert(items, {
                    id = tostring(r.path or ""),
                    label = tostring(r.framework or "Route") .. " · " .. tostring(r.path or ""),
                    secondary = tostring(r.path or ""),
                    path = r.path,
                })
            end
        end
    elseif state.tab == "cucumber" then
        local res, err = ide.invoke("cucumber_sources", {})
        if not err and type(res) == "table" then
            for _, s in ipairs(res) do
                table.insert(items, {
                    id = tostring(s.path or ""),
                    label = tostring(s.path or ""):match("([^/]+)$") or tostring(s.path or ""),
                    secondary = tostring(s.path or ""),
                    path = s.path,
                })
            end
        end
    elseif state.tab == "deps" and active_doc_id then
        local res, err = ide.invoke("dependency_versions", {
            doc = active_doc_id,
            offset = nil,
            request = ide.next_request_id(),
        })
        if not err and type(res) == "table" then
            for _, d in ipairs(res) do
                table.insert(items, {
                    id = tostring(d.name or ""),
                    label = tostring(d.name or ""),
                    secondary = tostring(d.current or "") .. (d.latest and (" → " .. tostring(d.latest)) or ""),
                    badge = d.latest and "UPD" or nil,
                })
            end
        end
    end
    state.items = items
end

function M.render(rect, state, active_doc_id, on_open_file, mouse)
    state.tab = state.tab or "routes"
    state.items = state.items or {}
    state.list = state.list or { scroll_y = 0, selected_index = 1 }

    local clicked, body = UI.toolbar(rect, {
        { id = "routes", label = "Routes", variant = state.tab == "routes" and "primary" or "ghost" },
        { id = "cucumber", label = "Cucumber", variant = state.tab == "cucumber" and "primary" or "ghost" },
        { id = "deps", label = "Dependencies", variant = state.tab == "deps" and "primary" or "ghost" },
        { id = "refresh", label = "Refresh", variant = "secondary", right = true },
    }, mouse)

    if clicked == "refresh" then
        M.refresh(state, active_doc_id)
    elseif clicked then
        state.tab = clicked
        M.refresh(state, active_doc_id)
    end

    if #state.items == 0 then
        UI.empty_state(body.x, body.y, body.w, body.h, "No items found", "Click Refresh when connected to openidea-server")
        return
    end
    local res = UI.virtual_list(body.x, body.y, body.w, body.h, state.items, state.list, { row_h = 26 }, mouse)
    if res.clicked_index and on_open_file then
        local it = state.items[res.clicked_index]
        if it and it.path then
            on_open_file(it.path)
        end
    end
end

return M
