-- Feature: Run & Debugger Tool Window (Run configs, ANSI output, DAP stepping/frames/variables)
local UI = require("ui")

local M = {}

function M.render(rect, state, mouse)
    state.mode = state.mode or "run" -- "run" | "debug"
    state.output_lines = state.output_lines or { "Ready. Click Run or Debug to start." }
    state.console = state.console or { scroll_y = 0 }
    state.frames = state.frames or {}
    state.frames_list = state.frames_list or { scroll_y = 0, selected_index = 1 }
    state.vars = state.vars or {}
    state.vars_list = state.vars_list or { scroll_y = 0, selected_index = 1 }
    state.debug_split = state.debug_split or { ratio = 0.45 }

    local p = UI.palette()
    local bar_h = 30
    local bx = rect.x + 8

    if UI.button(bx, rect.y + 3, 56, 24, { label = "Run", variant = state.mode == "run" and "primary" or "ghost" }, mouse) then
        state.mode = "run"
    end
    bx += 60
    if UI.button(bx, rect.y + 3, 64, 24, { label = "Debug", variant = state.mode == "debug" and "primary" or "ghost" }, mouse) then
        state.mode = "debug"
    end
    bx += 74

    if state.mode == "debug" then
        local steps = {
            { id = "continue", label = "Continue", kind = "resume" },
            { id = "over", label = "Step Over", kind = "over" },
            { id = "into", label = "Step Into", kind = "into" },
            { id = "out", label = "Step Out", kind = "out" },
            { id = "stop", label = "Stop", kind = "stop" },
        }
        for _, s in ipairs(steps) do
            local w = math.max(54, ide.measure_text(s.label, 12, { font = "ui" }) + 18)
            if UI.button(bx, rect.y + 3, w, 24, { label = s.label, variant = "secondary" }, mouse) then
                if not state.session_id then
                    ide.wb_notify("info", "Debugger", "No active debug session")
                elseif s.kind == "resume" then
                    ide.invoke("debug_resume", { session = state.session_id, threadId = state.thread_id or 1 })
                elseif s.kind == "stop" then
                    ide.invoke("debug_stop", { session = state.session_id })
                    state.session_id = nil
                else
                    ide.invoke("debug_step", { session = state.session_id, threadId = state.thread_id or 1, kind = s.kind })
                end
            end
            bx += w + 4
        end
    else
        if UI.button(bx, rect.y + 3, 76, 24, { label = "Run Task", variant = "secondary" }, mouse) then
            local configs, cfg_err = ide.invoke("run_configs", {})
            if cfg_err or type(configs) ~= "table" or #configs == 0 then
                table.insert(state.output_lines, "No run configurations found" .. (cfg_err and (": " .. tostring(cfg_err)) or "."))
            else
                local cfg = configs[1]
                local chan = ide.next_channel_id()
                state.channel_id = chan
                table.insert(state.output_lines, "\27[32m> Running " .. tostring(cfg.name or "task") .. "...\27[0m")
                local _, run_err = ide.invoke("run_start", {
                    config = cfg,
                    onOutput = chan,
                    request = ide.next_request_id(),
                })
                if run_err then
                    table.insert(state.output_lines, "\27[31mRun failed: " .. tostring(run_err) .. "\27[0m")
                end
            end
        end
        bx += 82
        if UI.button(bx, rect.y + 3, 56, 24, { label = "Clear", variant = "ghost" }, mouse) then
            state.output_lines = {}
        end
    end

    ide.line(rect.x, rect.y + bar_h, rect.x + rect.w, rect.y + bar_h, 1, p.border.r, p.border.g, p.border.b, p.border.a)

    local body_y = rect.y + bar_h + 1
    local body_h = math.max(0, rect.h - bar_h - 1)

    if state.mode == "debug" then
        local left_r, right_r = UI.split_pane(rect.x, body_y, rect.w, body_h, {
            direction = "horizontal",
            default_ratio = 0.45,
            min_a = 140,
            min_b = 140,
            gap = 6,
        }, state.debug_split, mouse)
        if #state.frames == 0 then
            UI.empty_state(left_r.x, left_r.y, left_r.w, left_r.h, "Call Stack", "Pause at a breakpoint to inspect frames")
        else
            UI.virtual_list(left_r.x, left_r.y, left_r.w, left_r.h, state.frames, state.frames_list, { row_h = 24 }, mouse)
        end
        if #state.vars == 0 then
            UI.empty_state(right_r.x, right_r.y, right_r.w, right_r.h, "Variables", "No active debug frame")
        else
            UI.virtual_list(right_r.x, right_r.y, right_r.w, right_r.h, state.vars, state.vars_list, { row_h = 24 }, mouse)
        end
    else
        UI.output_console(rect.x, body_y, rect.w, body_h, state.output_lines, state.console, {})
    end
end

return M
