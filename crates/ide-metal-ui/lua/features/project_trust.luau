-- Feature: Project Trust Prompt & Safe Mode Guard
local UI = require("ui")

local M = {}

local function trust_key()
    return "trusted:" .. (ide.project_root() or "")
end

function M.is_trusted()
    return ide.client_get(trust_key()) == true
end

function M.sync_context(state)
    local trusted = M.is_trusted()
    state.safe_mode = not trusted
    ide.ctx_set("projectTrusted", trusted)
    return trusted
end

function M.render_prompt(vw, vh, state, mouse)
    if not state.show_prompt then
        return
    end
    local dlg = UI.dialog(vw, vh, {
        title = "Trust and Open Project?",
        w = 480,
        h = 210,
        actions = {
            { id = "safe", label = "Preview in Safe Mode" },
            { id = "trust", label = "Trust Project", primary = true },
        },
    }, mouse)

    local p = UI.palette()
    UI.draw_text(dlg.body.x, dlg.body.y + 4, ide.project_root(), 12.5, p.fg, { font = "mono" })
    UI.draw_text(
        dlg.body.x,
        dlg.body.y + 30,
        "Trusted projects can run build tools, language servers, and terminal tasks.",
        12.5,
        p.fg_muted,
        { font = "ui" }
    )

    if dlg.closed or dlg.action_id == "safe" then
        state.show_prompt = false
        state.safe_mode = true
        ide.ctx_set("projectTrusted", false)
    elseif dlg.action_id == "trust" then
        ide.client_set(trust_key(), true)
        state.show_prompt = false
        state.safe_mode = false
        ide.ctx_set("projectTrusted", true)
        ide.wb_notify("info", "Project Trusted", "Full language intelligence enabled")
    end
end

return M
