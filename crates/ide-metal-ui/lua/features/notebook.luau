-- Feature: Jupyter Notebook (.ipynb) Viewer & Cell Runner (`notebook_open` / `notebook_execute`)
local UI = require("ui")

local M = {}

function M.ensure_open(state, path)
    if state.path == path and state.snapshot then
        return
    end
    state.path = path
    state.scroll_y = 0
    local snap, err = ide.invoke("notebook_open", { path = path })
    if not err and type(snap) == "table" then
        state.snapshot = snap
        state.error = nil
    else
        state.snapshot = nil
        state.error = tostring(err or "Could not open notebook")
    end
end

function M.render(rect, path, state, mouse)
    M.ensure_open(state, path)
    local clicked, body = UI.toolbar(rect, {
        { id = "run_all", label = "Run All", variant = "primary" },
        { id = "interrupt", label = "Interrupt", variant = "secondary" },
        { id = "restart", label = "Restart Kernel", variant = "ghost" },
        { id = "save", label = "Save", variant = "ghost", right = true },
    }, mouse)

    local snap = state.snapshot
    if clicked == "run_all" and snap and snap.id then
        local ids = {}
        for _, c in ipairs(snap.cells or {}) do
            if c.kind == "code" and c.id then
                table.insert(ids, c.id)
            end
        end
        local updated, err = ide.invoke("notebook_execute", {
            id = snap.id,
            cells = ids,
            python = nil,
            request = ide.next_request_id(),
            onOutput = ide.next_channel_id(),
        })
        if not err and type(updated) == "table" then
            state.snapshot = updated
        end
    elseif clicked == "interrupt" and snap and snap.id then
        ide.invoke("notebook_interrupt", { id = snap.id })
    elseif clicked == "restart" and snap and snap.id then
        local updated = ide.invoke("notebook_restart", { id = snap.id })
        if type(updated) == "table" then
            state.snapshot = updated
        end
    elseif clicked == "save" and snap and snap.id then
        ide.invoke("notebook_save", { id = snap.id })
    end

    if not snap then
        UI.empty_state(body.x, body.y, body.w, body.h, "Jupyter Notebook", state.error or "Connect openidea-server to view .ipynb files")
        return
    end

    local p = UI.palette()
    local vs = UI.vstack(UI.inset(body, 12, 8), 10)
    for i, cell in ipairs(snap.cells or {}) do
        local cell_r = vs.next(cell.kind == "markdown" and 72 or 96)
        if cell_r.h < 20 then
            break
        end
        local inner = UI.card(cell_r, 8, 8)
        local cvs = UI.vstack(inner, 4)
        local hdr = cvs.next(18)
        UI.draw_text(hdr.x, hdr.y, "[" .. tostring(i) .. "] " .. tostring(cell.kind or "code"), 11.5, p.fg_muted, { font = "mono" })
        local src = cvs.rest()
        if cell.kind == "markdown" then
            UI.markdown_view(src.x, src.y, src.w, src.h, tostring(cell.source or ""), 0)
        else
            UI.draw_text(src.x, src.y, tostring(cell.source or ""), 12, p.fg, { font = "mono" })
        end
    end
end

return M
