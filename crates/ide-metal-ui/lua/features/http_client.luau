-- Feature: HTTP Client Runner (backed by `http_*` RPC)
local UI = require("ui")

local M = {}

function M.send(state)
    local url = (state.url and state.url.value) or ""
    if #url == 0 then
        return
    end
    local req_text = (state.method or "GET") .. " " .. url .. "\n"
    local res, err = ide.invoke("http_execute", {
        request = ide.next_request_id(),
        path = nil,
        text = req_text,
        index = 0,
        env = nil,
        envPath = nil,
        overrides = {},
        envDir = nil,
    })
    if err or type(res) ~= "table" then
        state.status = "ERR"
        state.response_lines = { "\27[31m" .. tostring(err or "Request failed") .. "\27[0m" }
        return
    end
    local resp = res.response
    if type(resp) ~= "table" then
        state.status = "ERR"
        state.response_lines = { "\27[31mNo HTTP response received\27[0m" }
        return
    end
    state.status = tostring(resp.status or 200)
    local lines = {
        "\27[32m" .. tostring(resp.version or "HTTP/1.1") .. " " .. state.status .. " " .. tostring(resp.statusText or "") .. "\27[0m",
    }
    local body = tostring(resp.body or "")
    for line in (body .. "\n"):gmatch("(.-)\n") do
        table.insert(lines, line)
    end
    state.response_lines = lines
end

function M.render(rect, state, mouse)
    state.method = state.method or "GET"
    state.url = state.url or { value = "https://httpbin.org/get", focused = false }
    state.response_lines = state.response_lines or { "HTTP Client ready. Click Send to execute request." }
    state.console = state.console or { scroll_y = 0 }

    local bar_h = 38
    if UI.button(rect.x + 8, rect.y + 5, 58, 28, { label = state.method, variant = "secondary" }, mouse) then
        state.method = state.method == "GET" and "POST" or (state.method == "POST" and "PUT" or "GET")
    end
    UI.input(rect.x + 72, rect.y + 5, rect.w - 156, 28, state.url, { placeholder = "https://..." }, mouse)
    if UI.button(rect.x + rect.w - 78, rect.y + 5, 70, 28, { label = "Send", variant = "primary" }, mouse) then
        M.send(state)
    end
    UI.output_console(rect.x, rect.y + bar_h, rect.w, math.max(0, rect.h - bar_h), state.response_lines, state.console, {})
end

return M
