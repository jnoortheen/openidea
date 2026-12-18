-- Floating Notification Toasts & Connection Banner
local UI = require("ui")

local M = {}

function M.render_toasts(vw, vh, snap, mouse)
    local p = UI.palette()
    local w = 320
    local toast_h = 64
    local y = vh - 36
    local shown = 0

    for _, n in ipairs(snap.notifications) do
        if not n.dismissed then
            y -= toast_h + 8
            local x = vw - w - 16
            local px, py = UI.popup(x, y, w, toast_h, vw, vh)

            local stripe_c = p.accent
            if n.level == "error" then
                stripe_c = p.danger
            elseif n.level == "warning" then
                stripe_c = p.warning
            end
            UI.fill_rect(px, py + 8, 3, toast_h - 16, stripe_c, 1.5)
            UI.draw_text(px + 14, py + 10, n.title, 13, p.fg, { font = "ui", bold = true })
            local msg = UI.truncate_text(n.message, w - 44, 12, { font = "ui" })
            UI.draw_text(px + 14, py + 32, msg, 12, p.fg_muted, { font = "ui" })

            if UI.button(px + w - 28, py + 8, 20, 20, { label = "x", variant = "ghost" }, mouse) then
                ide.wb_dismiss_notification(n.id)
            end

            shown += 1
            if shown >= 4 then
                break
            end
        end
    end
end

return M
