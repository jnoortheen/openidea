-- Feature: AI Agents Chat & Session Tool Window (backed by openidea-server `agent_*` RPC)
local UI = require("ui")

local M = {}

function M.send_prompt(state)
    local text = (state.prompt and state.prompt.value) or ""
    if #text == 0 then
        return
    end
    state.messages = state.messages or {}
    table.insert(state.messages, { role = "user", text = text })
    state.prompt.value = ""

    local prompt_obj = { text = text, files = {}, images = {} }
    if not state.task_id then
        local provider = state.provider
        if not provider then
            local providers, perr = ide.invoke("agent_providers", {})
            if not perr and type(providers) == "table" and providers[1] and providers[1].id then
                provider = providers[1].id
                state.provider = provider
            else
                provider = "claude"
            end
        end
        local res, err = ide.invoke("agent_create", {
            request = {
                projectRoot = ide.project_root(),
                prompt = prompt_obj,
                provider = provider,
                config = {},
                isolation = "local",
                base = nil,
            },
        })
        if err then
            table.insert(state.messages, { role = "assistant", text = "Agent error: " .. tostring(err) })
        elseif type(res) == "table" and res.id then
            state.task_id = res.id
            table.insert(state.messages, { role = "assistant", text = "Started agent session `" .. tostring(res.id) .. "`." })
        else
            table.insert(state.messages, { role = "assistant", text = "Agent task created." })
        end
    else
        local _, err = ide.invoke("agent_prompt", {
            task = state.task_id,
            prompt = prompt_obj,
            now = true,
        })
        if err then
            table.insert(state.messages, { role = "assistant", text = "Agent error: " .. tostring(err) })
        else
            table.insert(state.messages, { role = "assistant", text = "Prompt sent to session `" .. tostring(state.task_id) .. "`." })
        end
    end
end

function M.render(rect, state, mouse)
    state.messages = state.messages or {
        { role = "assistant", text = "# OpenIDEA Agent\nAsk about this codebase, request edits, or run tools." },
    }
    state.prompt = state.prompt or { value = "", focused = false }
    state.scroll_y = state.scroll_y or 0

    local p = UI.palette()
    local footer_h = 46
    local body_h = math.max(40, rect.h - footer_h)

    -- Render conversation messages as markdown stream
    local md_parts = {}
    for _, msg in ipairs(state.messages) do
        local prefix = msg.role == "user" and "## You\n" or "## Agent\n"
        table.insert(md_parts, prefix .. (msg.text or ""))
    end
    UI.markdown_view(rect.x + 6, rect.y + 4, rect.w - 12, body_h - 8, table.concat(md_parts, "\n\n"), state.scroll_y)

    local fy = rect.y + rect.h - footer_h
    ide.line(rect.x, fy, rect.x + rect.w, fy, 1, p.border.r, p.border.g, p.border.b, p.border.a)
    UI.input(rect.x + 8, fy + 8, rect.w - 82, 30, state.prompt, { placeholder = "Ask agent..." }, mouse)
    if UI.button(rect.x + rect.w - 68, fy + 8, 60, 30, { label = "Send", variant = "primary" }, mouse) then
        M.send_prompt(state)
    end
end

return M
