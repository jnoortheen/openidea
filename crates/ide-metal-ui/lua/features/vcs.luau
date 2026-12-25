-- Feature: VCS / Commit Tool Window
local UI = require("ui")

local M = {}

function M.refresh(state)
    state.list = state.list or { scroll_y = 0, selected_index = 1 }
    state.commit_msg = state.commit_msg or { value = "", focused = false }
    local br_res, br_err = ide.invoke("vcs_branch_info", { repo = nil })
    if not br_err and type(br_res) == "table" and br_res.head then
        state.branch = br_res.head
    else
        state.branch = state.branch or "main"
    end

    local res, err = ide.invoke("vcs_status", {})
    if err or type(res) ~= "table" then
        state.changes = state.changes or {}
        return
    end
    local items = {}
    for _, f in ipairs(res) do
        if type(f) == "table" then
            local path = f.relPath or f.path or tostring(f)
            local kind = f.unstaged or f.staged or "modified"
            local badge = type(kind) == "string" and kind:sub(1, 1):upper() or "M"
            table.insert(items, {
                id = path,
                label = path:match("([^/]+)$") or path,
                secondary = path,
                badge = badge,
                path = f.path or path,
            })
        end
    end
    state.changes = items
    ide.wb_set_badge("vcs", #items > 0 and tostring(#items) or nil)
end

function M.render(rect, state, on_open_file, mouse)
    state.list = state.list or { scroll_y = 0, selected_index = 1 }
    state.commit_msg = state.commit_msg or { value = "", focused = false }
    state.changes = state.changes or {}

    local p = UI.palette()
    local top_h = 34
    UI.draw_text(rect.x + 10, rect.y + 9, "Changes (" .. tostring(#state.changes) .. ")", 12.5, p.fg_muted, { font = "ui" })
    if UI.button(rect.x + rect.w - 72, rect.y + 4, 64, 24, { label = "Refresh", variant = "ghost" }, mouse) then
        M.refresh(state)
    end

    local footer_h = 74
    local list_h = math.max(40, rect.h - top_h - footer_h)
    if #state.changes == 0 then
        UI.empty_state(rect.x, rect.y + top_h, rect.w, list_h, ide.t("No uncommitted changes"), nil)
    else
        local res = UI.virtual_list(rect.x, rect.y + top_h, rect.w, list_h, state.changes, state.list, { row_h = 25 }, mouse)
        if res.clicked_index then
            local ch = state.changes[res.clicked_index]
            if ch and on_open_file then
                on_open_file(ch.path)
            end
        end
    end

    local fy = rect.y + rect.h - footer_h
    ide.line(rect.x, fy, rect.x + rect.w, fy, 1, p.border.r, p.border.g, p.border.b, p.border.a)
    UI.input(rect.x + 8, fy + 8, rect.w - 16, 26, state.commit_msg, { placeholder = "Commit message..." }, mouse)
    if UI.button(rect.x + 8, fy + 40, rect.w - 16, 26, { label = "Commit", variant = "primary" }, mouse) then
        if #(state.commit_msg.value or "") > 0 then
            local _, err = ide.invoke("vcs_commit", {
                repo = nil,
                message = state.commit_msg.value,
                options = {
                    amend = false,
                    signOff = false,
                    author = nil,
                    runHooks = true,
                },
                request = ide.next_request_id(),
            })
            if not err then
                state.commit_msg.value = ""
                ide.wb_notify("info", "Committed", "Changes committed successfully")
                M.refresh(state)
            else
                ide.wb_notify("error", "Commit failed", tostring(err))
            end
        end
    end
end

return M
