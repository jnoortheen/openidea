-- Islands Workbench Shell Compositor (TitleBar, ToolWindow Rails/Docks, Split EditorArea, StatusBar, Toasts)
local UI = require("ui")
local TitleBar = require("workbench/titlebar")
local ToolWindows = require("workbench/toolwindows")
local EditorArea = require("workbench/editor_area")
local StatusBar = require("workbench/statusbar")
local Notifications = require("workbench/notifications")

local M = {}

local AUX_DEFAULTS = {
    settings = { title = "Settings", width = 900, height = 640 },
    diff = { title = "Diff Viewer", width = 1040, height = 700 },
    clone = { title = "Clone Repository", width = 620, height = 420 },
    ["new-project"] = { title = "New Project", width = 760, height = 560 },
    connect = { title = "Remote Development", width = 720, height = 500 },
    deployment = { title = "Deployment", width = 780, height = 540 },
    editor = { title = "Detached Editor", width = 960, height = 680 },
}

function M.open_aux_window(kind, title_override)
    local cfg = AUX_DEFAULTS[kind] or { title = kind, width = 800, height = 560 }
    return ide.open_window({
        id = kind,
        title = title_override or cfg.title,
        width = cfg.width,
        height = cfg.height,
        entry = "workbench/aux_window.luau",
    })
end

local function find_tw(snap, id)
    if not id then
        return nil
    end
    for _, tw in ipairs(snap.tool_windows) do
        if tw.id == id then
            return tw
        end
    end
    return nil
end

--- Render the full Islands Workbench frame.
--- callbacks = {
---   render_tool_window = function(id, rect, mouse),
---   render_editor = function(rect, tab, group),
---   on_action = function(action_id),
--- }
function M.render(ctx, state, opts, callbacks, mouse)
    local p = UI.palette()
    local snap = ide.wb_snapshot()
    local vw, vh = ctx.width, ctx.height

    ide.clear(p.bg_frame.r, p.bg_frame.g, p.bg_frame.b, p.bg_frame.a or 1.0)

    -- Optional window background image
    local bg_img, bg_op = ide.theme_bg_image_get()
    if bg_img then
        ide.image(bg_img, 0, 0, vw, vh, { opacity = bg_op })
    end

    local is_zen = snap.view_mode == "zen"
    local is_df = snap.view_mode == "distraction_free"
    local title_h = is_zen and 0 or p.h_titlebar
    local status_h = (is_zen or is_df) and 0 or p.h_statusbar
    local rail_w = (is_zen or is_df) and 0 or 40
    local pad = p.island_gap

    -- 1. TitleBar
    if title_h > 0 then
        local action = TitleBar.render(0, 0, vw, title_h, snap, opts, mouse)
        if action then
            if action == "theme.toggle" then
                ide.theme_set(p.dark and "light" or "dark")
            elseif action == "view.zen" then
                ide.wb_set_view_mode(snap.view_mode == "zen" and "normal" or "zen")
            elseif action == "editor.split" then
                ide.wb_split_editor(snap.split_layout == "single" and "horizontal" or "single")
            elseif action == "nav.back" then
                ide.wb_go_back()
            elseif action == "nav.forward" then
                ide.wb_go_forward()
            elseif action == "settings.open" then
                M.open_aux_window("settings")
            elseif callbacks and callbacks.on_action then
                callbacks.on_action(action)
            end
        end
    end

    local body_y = title_h
    local body_h = math.max(0, vh - title_h - status_h)

    -- 2. Left & Right Tool Window Stripe Rails
    if rail_w > 0 then
        local left_toggle = ToolWindows.stripe_rail(0, body_y, rail_w, body_h, "left", snap, mouse)
        if left_toggle then
            ide.wb_toggle_tool_window(left_toggle)
        end
        local right_toggle = ToolWindows.stripe_rail(vw - rail_w, body_y, rail_w, body_h, "right", snap, mouse)
        if right_toggle then
            ide.wb_toggle_tool_window(right_toggle)
        end
    end

    local center_x = rail_w
    local center_w = math.max(0, vw - rail_w * 2)
    local left_tw = (not is_zen and not is_df) and find_tw(snap, snap.active_left) or nil
    local right_tw = (not is_zen and not is_df) and find_tw(snap, snap.active_right) or nil
    local bottom_tw = (not is_zen and not is_df) and find_tw(snap, snap.active_bottom) or nil

    state.left_split = state.left_split or { ratio = 0.22 }
    state.right_split = state.right_split or { ratio = 0.76 }
    state.bottom_split = state.bottom_split or { ratio = 0.72 }
    state.editor_split = state.editor_split or { ratio = 0.50 }

    -- 3. Main Content Area (Left Dock | Center [Editor / Bottom Dock] | Right Dock)
    local mid_rect = { x = center_x, y = body_y, w = center_w, h = body_h }

    if left_tw then
        local left_r, rest_r = UI.split_pane(
            mid_rect.x,
            mid_rect.y,
            mid_rect.w,
            mid_rect.h,
            { direction = "horizontal", default_ratio = 0.22, min_a = 180, min_b = 300, gap = pad },
            state.left_split,
            mouse
        )
        local dock = ToolWindows.dock_frame(left_r.x, left_r.y, left_r.w, left_r.h, left_tw, snap.maximized_tool_window == left_tw.id, mouse)
        if dock.close_clicked then
            ide.wb_toggle_tool_window(left_tw.id)
        elseif dock.max_clicked then
            ide.wb_toggle_maximize(left_tw.id)
        end
        if callbacks and callbacks.render_tool_window then
            callbacks.render_tool_window(left_tw.id, dock.content, mouse)
        end
        mid_rect = rest_r
    end

    if right_tw then
        local rest_r, right_r = UI.split_pane(
            mid_rect.x,
            mid_rect.y,
            mid_rect.w,
            mid_rect.h,
            { direction = "horizontal", default_ratio = 0.76, min_a = 300, min_b = 200, gap = pad },
            state.right_split,
            mouse
        )
        local dock = ToolWindows.dock_frame(right_r.x, right_r.y, right_r.w, right_r.h, right_tw, snap.maximized_tool_window == right_tw.id, mouse)
        if dock.close_clicked then
            ide.wb_toggle_tool_window(right_tw.id)
        elseif dock.max_clicked then
            ide.wb_toggle_maximize(right_tw.id)
        end
        if callbacks and callbacks.render_tool_window then
            callbacks.render_tool_window(right_tw.id, dock.content, mouse)
        end
        mid_rect = rest_r
    end

    if bottom_tw then
        local top_r, bot_r = UI.split_pane(
            mid_rect.x,
            mid_rect.y,
            mid_rect.w,
            mid_rect.h,
            { direction = "vertical", default_ratio = 0.72, min_a = 160, min_b = 140, gap = pad },
            state.bottom_split,
            mouse
        )
        EditorArea.render(top_r.x, top_r.y, top_r.w, top_r.h, snap, state.editor_split, callbacks and callbacks.render_editor, mouse)
        local dock = ToolWindows.dock_frame(bot_r.x, bot_r.y, bot_r.w, bot_r.h, bottom_tw, snap.maximized_tool_window == bottom_tw.id, mouse)
        if dock.close_clicked then
            ide.wb_toggle_tool_window(bottom_tw.id)
        elseif dock.max_clicked then
            ide.wb_toggle_maximize(bottom_tw.id)
        end
        if callbacks and callbacks.render_tool_window then
            callbacks.render_tool_window(bottom_tw.id, dock.content, mouse)
        end
    else
        EditorArea.render(mid_rect.x, mid_rect.y, mid_rect.w, mid_rect.h, snap, state.editor_split, callbacks and callbacks.render_editor, mouse)
    end

    -- 4. StatusBar
    if status_h > 0 then
        StatusBar.render(0, vh - status_h, vw, status_h, snap, opts, mouse)
    end

    -- 5. Floating Notification Toasts
    Notifications.render_toasts(vw, vh, snap, mouse)
end

return M
