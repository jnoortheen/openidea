-- Feature: Services (Active Runs) & Build Tools (backed by `run_list`, `build_model`, `build_run`)
local UI = require("ui")

local M = {}

function M.refresh(state)
    state.loaded = true
    local runs, rerr = ide.invoke("run_list", {})
    local items = {}
    if not rerr and type(runs) == "table" then
        for _, r in ipairs(runs) do
            table.insert(items, {
                id = tostring(r.id or ""),
                label = tostring(r.name or r.id or "Process"),
                secondary = tostring(r.command or r.cwd or ""),
                badge = r.running and "RUN" or "DONE",
            })
        end
    end
    local model, merr = ide.invoke("build_model", {})
    if not merr and type(model) == "table" and type(model.modules) == "table" then
        for _, mod in ipairs(model.modules) do
            table.insert(items, {
                id = "mod:" .. tostring(mod.name or ""),
                label = tostring(mod.name or "module"),
                secondary = tostring(mod.root or mod.kind or "Build module"),
                badge = "MOD",
            })
        end
    end
    state.services = items
end

function M.trigger_build(state)
    local chan = ide.next_channel_id()
    state.build_channel = chan
    state.build_lines = { "\27[32m> Building project...\27[0m" }
    local _, err = ide.invoke("build_run", {
        kind = "build",
        file = nil,
        cmake = nil,
        request = ide.next_request_id(),
        clear = {},
        onEvent = chan,
    })
    if err then
        table.insert(state.build_lines, "\27[31mBuild failed: " .. tostring(err) .. "\27[0m")
    end
end

function M.render(rect, state, mouse)
    state.tab = state.tab or "services"
    state.list = state.list or { scroll_y = 0, selected_index = 1 }
    state.services = state.services or {}
    state.build_lines = state.build_lines or { "Click Build Project to run the workspace build." }
    state.console = state.console or { scroll_y = 0 }

    local clicked, body = UI.toolbar(rect, {
        { id = "services", label = "Services", variant = state.tab == "services" and "primary" or "ghost" },
        { id = "build", label = "Build", variant = state.tab == "build" and "primary" or "ghost" },
        { id = "run_build", label = "Build Project", variant = "secondary" },
        { id = "refresh", label = "Refresh", variant = "ghost", right = true },
    }, mouse)

    if clicked == "services" then
        state.tab = "services"
        if not state.loaded then
            M.refresh(state)
        end
    elseif clicked == "build" then
        state.tab = "build"
    elseif clicked == "run_build" then
        state.tab = "build"
        M.trigger_build(state)
    elseif clicked == "refresh" then
        M.refresh(state)
    end

    if state.tab == "services" then
        if #state.services == 0 then
            UI.empty_state(body.x, body.y, body.w, body.h, "No active services or build modules", "Click Refresh when connected to openidea-server")
        else
            UI.virtual_list(body.x, body.y, body.w, body.h, state.services, state.list, { row_h = 26 }, mouse)
        end
    else
        UI.output_console(body.x, body.y, body.w, body.h, state.build_lines, state.console, {})
    end
end

return M
