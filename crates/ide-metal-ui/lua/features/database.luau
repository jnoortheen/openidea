-- Feature: Database Explorer & Query Console (backed by `db_*` RPC)
local UI = require("ui")

local M = {}

function M.run_query(state)
    local sql = (state.query and state.query.value) or ""
    if #sql == 0 then
        return
    end
    local res, err = ide.invoke("db_query", { sql = sql })
    if err or type(res) ~= "table" then
        state.result_lines = { "\27[31mQuery error: " .. tostring(err or "no connection") .. "\27[0m" }
        return
    end
    local lines = {}
    if type(res.columns) == "table" then
        table.insert(lines, "\27[36m" .. table.concat(res.columns, " | ") .. "\27[0m")
    end
    for _, row in ipairs(res.rows or {}) do
        local cells = {}
        for _, v in ipairs(row) do
            table.insert(cells, tostring(v))
        end
        table.insert(lines, table.concat(cells, " | "))
    end
    state.result_lines = lines
end

function M.render(rect, state, mouse)
    state.query = state.query or { value = "SELECT 1;", focused = false }
    state.result_lines = state.result_lines or { "Enter SQL and click Execute to query configured data sources." }
    state.console = state.console or { scroll_y = 0 }

    local bar_h = 38
    UI.input(rect.x + 8, rect.y + 5, rect.w - 94, 28, state.query, { placeholder = "SELECT * FROM ..." }, mouse)
    if UI.button(rect.x + rect.w - 80, rect.y + 5, 72, 28, { label = "Execute", variant = "primary" }, mouse) then
        M.run_query(state)
    end
    UI.output_console(rect.x, rect.y + bar_h, rect.w, math.max(0, rect.h - bar_h), state.result_lines, state.console, {})
end

return M
