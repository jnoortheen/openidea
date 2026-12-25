-- Islands TitleBar (pixel-matched to OpenIDEA TitleBar.module.css)
local UI = require("ui")

local M = {}

local function project_name()
    local root = ide.project_root() or "OpenIDEA"
    return root:match("([^/]+)$") or root
end

local function toolbar_icon_btn(x, y, size, icon, active, mouse, p)
    local hovered = mouse and UI.hit(mouse.x, mouse.y, x, y, size, size) or false
    if hovered then
        ide.set_cursor("pointer")
    end
    if active then
        UI.fill_rect(x, y, size, size, p.bg_selected, 6)
    elseif hovered then
        UI.fill_rect(x, y, size, size, p.bg_toolbar_hover, 6)
    end
    local icon_sz = 16
    UI.draw_icon(icon, x + (size - icon_sz) * 0.5, y + (size - icon_sz) * 0.5, icon_sz, active and p.accent or p.fg_muted, p.dark)
    return hovered and mouse ~= nil and mouse.clicked == true
end

function M.render(x, y, w, h, snap, opts, mouse)
    local p = UI.palette()
    local ui_font = { font = "ui" }
    local mono_font = { font = "mono" }
    local action = nil

    UI.fill_rect(x, y, w, h, p.bg_frame, 0)

    -- Left widgets start at x = 83px (clearing native macOS traffic lights).
    local cx = x + 83
    local cy = y + math.floor((h - 28) * 0.5)

    -- 1. Project widget: [20x20 avatar] project-name [v]
    local name = project_name()
    local name_w = ide.measure_text(name, 13, ui_font)
    local proj_w = 6 + 20 + 7 + name_w + 18
    local proj_hover = mouse and UI.hit(mouse.x, mouse.y, cx, cy, proj_w, 28) or false
    if proj_hover then
        UI.fill_rect(cx, cy, proj_w, 28, p.bg_toolbar_hover, 6)
        ide.set_cursor("pointer")
        if mouse.clicked then
            action = "welcome.toggle"
        end
    end
    local ax = cx + 6
    local ay = cy + 4
    UI.fill_rect(ax, ay, 20, 20, p.accent, 4)
    local initials = name:sub(1, 2):upper()
    local iw = ide.measure_text(initials, 10.5, mono_font)
    UI.draw_text(ax + (20 - iw) * 0.5, ay + 4, initials, 10.5, { r = 1, g = 1, b = 1, a = 1 }, mono_font)
    UI.draw_text(ax + 27, cy + 7, name, 13, p.fg, ui_font)
    UI.draw_icon("general/chevronDown", ax + 27 + name_w + 3, cy + 8, 12, p.fg_muted, p.dark)
    cx += proj_w + 8

    -- 2. VCS Branch widget: [branch] main [v]
    local branch = (opts and opts.branch) or "main"
    local br_text_w = ide.measure_text(branch, 13, ui_font)
    local br_w = 6 + 16 + 6 + br_text_w + 18
    local br_hover = mouse and UI.hit(mouse.x, mouse.y, cx, cy, br_w, 28) or false
    if br_hover then
        UI.fill_rect(cx, cy, br_w, 28, p.bg_toolbar_hover, 6)
        ide.set_cursor("pointer")
        if mouse.clicked then
            action = "toolwindow.vcs.toggle"
        end
    end
    UI.draw_icon("vcs/branchLabel", cx + 6, cy + 6, 16, p.fg_muted, p.dark)
    UI.draw_text(cx + 26, cy + 7, branch, 13, p.fg, ui_font)
    UI.draw_icon("general/chevronDown", cx + 26 + br_text_w + 3, cy + 8, 12, p.fg_muted, p.dark)
    cx += br_w + 8

    -- 3. Back / Forward navigation buttons
    local nav_sz = 24
    local ny = y + math.floor((h - nav_sz) * 0.5)
    if snap and snap.can_go_back then
        if toolbar_icon_btn(cx, ny, nav_sz, "general/chevronLeft", false, mouse, p) then
            action = "nav.back"
        end
        cx += nav_sz + 2
    end
    if snap and snap.can_go_forward then
        if toolbar_icon_btn(cx, ny, nav_sz, "general/chevronRight", false, mouse, p) then
            action = "nav.forward"
        end
    end

    -- Right toolbar cluster (right-to-left: Settings, Search, New Task, More, Debug, Run, Build)
    local btn_sz = 26
    local by = y + math.floor((h - btn_sz) * 0.5)
    local rx = x + w - 7 - btn_sz

    if toolbar_icon_btn(rx, by, btn_sz, "general/settings", false, mouse, p) then
        action = "settings.open"
    end
    rx -= btn_sz + 4

    if toolbar_icon_btn(rx, by, btn_sz, "general/search", false, mouse, p) then
        action = "search.quickOpen"
    end
    rx -= 12

    -- "New Task" Agent pill (quiet at rest)
    local task_label = "New Task"
    local task_tw = ide.measure_text(task_label, 12.5, ui_font)
    local task_w = 8 + 16 + 6 + task_tw + 18
    rx -= task_w
    local task_hover = mouse and UI.hit(mouse.x, mouse.y, rx, by, task_w, btn_sz) or false
    if task_hover then
        UI.fill_rect(rx, by, task_w, btn_sz, p.bg_toolbar_hover, 6)
        ide.set_cursor("pointer")
        if mouse.clicked then
            action = "toolwindow.agents.toggle"
        end
    end
    UI.draw_icon("openidea/toolwindows/agents", rx + 6, by + 5, 16, p.fg_muted, p.dark)
    UI.draw_text(rx + 26, by + 6, task_label, 12.5, p.fg, ui_font)
    UI.draw_icon("general/chevronDown", rx + 26 + task_tw + 3, by + 7, 12, p.fg_muted, p.dark)
    rx -= 12

    -- Subtle vertical divider
    ide.line(rx + 4, by + 5, rx + 4, by + btn_sz - 5, 1, p.border_strong.r, p.border_strong.g, p.border_strong.b, 0.45)

    rx -= btn_sz + 4
    if toolbar_icon_btn(rx, by, btn_sz, "general/moreVertical", false, mouse, p) then
        action = "search.actions"
    end
    rx -= btn_sz + 2

    if toolbar_icon_btn(rx, by, btn_sz, "run/debug", false, mouse, p) then
        action = "toolwindow.debug.toggle"
    end
    rx -= btn_sz + 2

    if toolbar_icon_btn(rx, by, btn_sz, "run/run", false, mouse, p) then
        action = "toolwindow.run.start"
    end
    rx -= btn_sz + 2

    if toolbar_icon_btn(rx, by, btn_sz, "general/splitVertically", snap and snap.split_layout ~= "single", mouse, p) then
        action = "editor.split"
    end
    rx -= btn_sz + 10

    if toolbar_icon_btn(rx, by, btn_sz, "toolwindows/build", false, mouse, p) then
        action = "toolwindow.services.toggle"
    end

    local _ = snap
    return action
end

return M
