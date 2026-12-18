-- Feature: Services (Docker / K8s) & Build Tools Output Tool Window
local UI = require("ui")

local M = {}

function M.render(rect, state, mouse)
    state.tab = state.tab or "services" -- "services" | "build"
    state.services = state.services or {
        { id = "server", label = "openidea-server", secondary = "Local Host", badge = "UP" },
    }
    state.list = state.list or { scroll_y = 0, selected_index = 1 }
    state.build_lines = state.build_lines or { "Build Output ready (Cargo / Gradle / Maven / npm)." }
    state.console = state.console or { scroll_y = 0 }

    local bar_h = 30
    if UI.button(rect.x + 8, rect.y + 3, 72, 24, { label = "Services", variant = state.tab == "services" and "primary" or "ghost" }, mouse) then
        state.tab = "services"
    end
    if UI.button(rect.x + 84, rect.y + 3, 86, 24, { label = "Build Tools", variant = state.tab == "build" and "primary" or "ghost" }, mouse) then
        state.tab = "build"
    end

    local body_y = rect.y + bar_h
    local body_h = math.max(0, rect.h - bar_h)
    if state.tab == "services" then
        UI.virtual_list(rect.x, body_y, rect.w, body_h, state.services, state.list, { row_h = 26 }, mouse)
    else
        UI.output_console(rect.x, body_y, rect.w, body_h, state.build_lines, state.console, {})
    end
end

return M
