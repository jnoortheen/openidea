-- Islands StatusBar: sits directly on `bg_frame`, NO top divider (matches OpenIDEA StatusBar)
local UI = require("ui")

local M = {}

function M.render(x, y, w, h, snap, opts, mouse)
    local p = UI.palette()
    local ui_font = { font = "ui" }

    UI.fill_rect(x, y, w, h, p.bg_frame, 0)

    local ty = y + math.floor((h - 14) * 0.5)
    local lx = x + 12

    -- Left breadcrumbs when a file is open (quiet & empty when no file is open)
    local active_path = nil
    for _, g in ipairs(snap.groups or {}) do
        if g.id == snap.active_group_id and g.active_tab_id then
            active_path = g.active_tab_id
            break
        end
    end
    if active_path then
        local root = ide.project_root() or ""
        local rel = active_path
        if #root > 0 and active_path:sub(1, #root + 1) == root .. "/" then
            rel = active_path:sub(#root + 2)
        end
        local crumb = rel:gsub("/", "  >  ")
        UI.draw_text(lx, ty, crumb, 12, p.fg_muted, ui_font)
        lx += ide.measure_text(crumb, 12, ui_font) + 18
    end

    -- Active background task progress bar
    if #snap.tasks > 0 then
        local task = snap.tasks[1]
        UI.draw_text(lx, ty, task.title, 12, p.fg, ui_font)
        lx += ide.measure_text(task.title, 12, ui_font) + 8
        local bar_w = 88
        UI.fill_rect(lx, y + (h - 4) * 0.5, bar_w, 4, p.border_strong, 2)
        local prog = task.progress or 0.4
        UI.fill_rect(lx, y + (h - 4) * 0.5, bar_w * math.max(0, math.min(1, prog)), 4, p.accent, 2)
    end

    -- Right status widgets (OpenIDEA branding + branch + cursor/encoding)
    local rx = x + w - 14
    local app_label = (opts and opts.connected) and "OpenIDEA" or "OpenIDEA (Standalone)"
    local app_w = ide.measure_text(app_label, 12, ui_font)
    rx -= app_w
    UI.draw_text(rx, ty, app_label, 12, p.fg_muted, ui_font)
    rx -= 16

    for i = #snap.status_widgets, 1, -1 do
        local widget = snap.status_widgets[i]
        if widget.align_right then
            local tw = ide.measure_text(widget.text, 12, ui_font)
            rx -= tw
            UI.draw_text(rx, ty, widget.text, 12, p.fg_muted, ui_font)
            rx -= 16
        end
    end

    local branch = (opts and opts.branch) or "main"
    local bw = ide.measure_text(branch, 12, ui_font)
    rx -= bw
    UI.draw_text(rx, ty, branch, 12, p.fg_muted, ui_font)
    rx -= 18
    UI.draw_icon("vcs/branchLabel", rx, y + math.floor((h - 14) * 0.5), 14, p.fg_muted, p.dark)

    local _ = mouse
end

return M
