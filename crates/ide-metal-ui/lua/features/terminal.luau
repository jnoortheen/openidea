-- Feature: Integrated Terminal Tool Window (backed by openidea-server `term_*` RPC)
local UI = require("ui")

local M = {}

function M.ensure_started(state)
    state.lines = state.lines or { "OpenIDEA Metal Terminal — type to send input" }
    state.console = state.console or { scroll_y = 0 }
    if state.term_id then
        return
    end
    local chan = ide.next_channel_id()
    local res, err = ide.invoke("term_spawn", {
        options = {
            cwd = ide.project_root(),
            shell = nil,
            args = {},
            env = {},
            cols = 120,
            rows = 24,
        },
        onOutput = chan,
    })
    if not err and type(res) == "table" and res.id then
        state.term_id = res.id
        state.channel_id = chan
        state.lines = { "" }
    elseif err then
        table.insert(state.lines, "Terminal error: " .. tostring(err))
    end
end

function M.append_output(state, chunk)
    state.lines = state.lines or { "" }
    if #state.lines == 0 then
        state.lines[1] = ""
    end
    for part in (chunk .. "\n"):gmatch("(.-)\n") do
        state.lines[#state.lines] = state.lines[#state.lines] .. part
        table.insert(state.lines, "")
    end
    if #state.lines > 1 and state.lines[#state.lines] == "" then
        table.remove(state.lines)
    end
    while #state.lines > 1000 do
        table.remove(state.lines, 1)
    end
    state.console = state.console or { scroll_y = 0 }
    state.console.scroll_y = math.max(0, #state.lines * 18)
end

function M.send_input(state, data)
    if state.term_id and data and #data > 0 then
        ide.invoke("term_write", { id = state.term_id, data = data })
    end
end

function M.render(rect, state, mouse)
    state.last_rect = rect
    state.lines = state.lines or { "Terminal idle (click Start or connect openidea-server)" }
    state.console = state.console or { scroll_y = 0 }

    local bar_h = 28
    if UI.button(rect.x + 8, rect.y + 3, 64, 22, { label = state.term_id and "Restart" or "Start", variant = "ghost" }, mouse) then
        state.term_id = nil
        M.ensure_started(state)
    end
    if UI.button(rect.x + 76, rect.y + 3, 52, 22, { label = "Clear", variant = "ghost" }, mouse) then
        state.lines = { "" }
    end

    UI.output_console(rect.x, rect.y + bar_h, rect.w, math.max(0, rect.h - bar_h), state.lines, state.console, {})
end

return M
