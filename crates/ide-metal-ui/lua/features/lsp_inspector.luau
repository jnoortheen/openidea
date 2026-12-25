-- Feature: LSP Servers Inspector & IDE Performance HUD (`lsp_servers` + runtime stats)
local UI = require("ui")

local M = {}

function M.refresh(state)
    local res, err = ide.invoke("lsp_servers", {})
    local items = {}
    if not err and type(res) == "table" then
        for _, s in ipairs(res) do
            table.insert(items, {
                id = tostring(s.id or s.name or ""),
                label = tostring(s.name or s.language or "LSP"),
                secondary = tostring(s.language or "") .. (s.root and (" · " .. tostring(s.root)) or ""),
                badge = tostring(s.status or "READY"):upper(),
            })
        end
    end
    state.servers = items
    state.error = err and tostring(err) or nil
end

function M.render(rect, state, open_buf_count, mouse)
    state.servers = state.servers or {}
    state.list = state.list or { scroll_y = 0, selected_index = 1 }

    local clicked, body = UI.toolbar(rect, {
        { id = "refresh", label = "Refresh LSPs", variant = "secondary" },
    }, mouse)
    if clicked == "refresh" then
        M.refresh(state)
    end

    local vs = UI.vstack(UI.inset(body, 10, 6), 6)
    local p = UI.palette()
    local srv = ide.server_info()
    local hdr = vs.next(22)
    local status = srv and ("openidea-server v" .. tostring(srv.version or "?") .. " · " .. tostring(open_buf_count or 0) .. " open buffers")
        or ("Standalone mode · " .. tostring(open_buf_count or 0) .. " open buffers")
    UI.draw_text(hdr.x, hdr.y + 3, status, 12.5, p.fg_muted, { font = "ui" })

    local list_r = vs.rest()
    if #state.servers == 0 then
        UI.empty_state(list_r.x, list_r.y, list_r.w, list_r.h, "No active language servers", state.error or "Click Refresh LSPs after opening a source file")
    else
        UI.virtual_list(list_r.x, list_r.y, list_r.w, list_r.h, state.servers, state.list, { row_h = 26 }, mouse)
    end
end

return M
