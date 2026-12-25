-- Feature: Database Explorer & Query Console (backed by `db_*` RPC)
local UI = require("ui")

local M = {}

function M.run_query(state)
    local sql = (state.query and state.query.value) or ""
    if #sql == 0 then
        return
    end
    if not state.source_id then
        local sources, serr = ide.invoke("db_sources", {})
        if serr or type(sources) ~= "table" or not sources[1] or not sources[1].id then
            state.result_lines = { "\27[31mNo configured data sources" .. (serr and (": " .. tostring(serr)) or "") .. "\27[0m" }
            return
        end
        state.source_id = sources[1].id
    end

    local res, err = ide.invoke("db_execute", {
        request = ide.next_request_id(),
        id = state.source_id,
        statements = {
            { from = 0, to = ide.utf16_len(sql), text = sql },
        },
        skip = 0,
        maxRows = 100,
        schema = nil,
        cellLimit = 256,
        console = nil,
        consoleManual = nil,
    })
    if err or type(res) ~= "table" then
        state.result_lines = { "\27[31mQuery error: " .. tostring(err or "no connection") .. "\27[0m" }
        return
    end
    local lines = {}
    for _, outcome in ipairs(res) do
        if outcome.error then
            table.insert(lines, "\27[31m" .. tostring(outcome.error) .. "\27[0m")
        elseif type(outcome.result) == "table" then
            local qres = outcome.result
            if type(qres.columns) == "table" and #qres.columns > 0 then
                local col_names = {}
                for _, c in ipairs(qres.columns) do
                    table.insert(col_names, type(c) == "table" and tostring(c.name or "") or tostring(c))
                end
                table.insert(lines, "\27[36m" .. table.concat(col_names, " | ") .. "\27[0m")
            end
            for _, row in ipairs(qres.rows or {}) do
                local cells = {}
                for _, v in ipairs(row) do
                    table.insert(cells, v == nil and "NULL" or tostring(v))
                end
                table.insert(lines, table.concat(cells, " | "))
            end
        end
    end
    if #lines == 0 then
        table.insert(lines, "Statement executed (0 rows).")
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
