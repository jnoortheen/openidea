-- Feature: IdeaVim Modal Editing (Normal / Insert / Visual modes)
local M = {}

function M.toggle(state)
    state.enabled = not state.enabled
    state.mode = "normal" -- "normal" | "insert" | "visual"
    state.pending = nil
    ide.ctx_set("vimMode", state.enabled and state.mode or "off")
    ide.wb_notify("info", "IdeaVim", state.enabled and "Vim mode enabled (NORMAL)" or "Vim mode disabled")
end

--- Handle a key_down event for `buf_id` when Vim mode is enabled.
--- Returns `true` if the event was consumed by Vim.
function M.handle_key(state, buf_id, ev)
    if not state.enabled or not buf_id then
        return false
    end
    state.mode = state.mode or "normal"

    -- Escape always returns to Normal mode
    if ev.key_code == 53 then
        if state.mode ~= "normal" then
            state.mode = "normal"
            state.pending = nil
            ide.ctx_set("vimMode", "normal")
            return true
        end
        return false
    end

    if state.mode == "insert" then
        return false -- pass through to standard editor typing
    end

    if ev.cmd or ev.ctrl or ev.alt then
        return false
    end

    local ch = ev.text
    if not ch or #ch == 0 then
        return false
    end

    local visual = state.mode == "visual"

    -- Two-key sequences (`dd`, `gg`, `yy`)
    if state.pending == "d" and ch == "d" then
        state.pending = nil
        ide.ed_move_cursor(buf_id, "home", false)
        ide.ed_move_cursor(buf_id, "end", true)
        local line = ide.ed_selected_text(buf_id)
        if line then
            ide.clipboard_set(line .. "\n")
        end
        ide.ed_backspace(buf_id)
        ide.ed_delete_forward(buf_id)
        return true
    elseif state.pending == "g" and ch == "g" then
        state.pending = nil
        ide.ed_move_cursor(buf_id, "doc_start", visual)
        return true
    elseif state.pending == "y" and ch == "y" then
        state.pending = nil
        ide.ed_move_cursor(buf_id, "home", false)
        ide.ed_move_cursor(buf_id, "end", true)
        local line = ide.ed_selected_text(buf_id)
        if line then
            ide.clipboard_set(line .. "\n")
        end
        ide.ed_move_cursor(buf_id, "home", false)
        return true
    end
    state.pending = nil

    if ch == "h" then
        ide.ed_move_cursor(buf_id, "left", visual)
    elseif ch == "j" then
        ide.ed_move_cursor(buf_id, "down", visual)
    elseif ch == "k" then
        ide.ed_move_cursor(buf_id, "up", visual)
    elseif ch == "l" then
        ide.ed_move_cursor(buf_id, "right", visual)
    elseif ch == "0" then
        ide.ed_move_cursor(buf_id, "home", visual)
    elseif ch == "$" then
        ide.ed_move_cursor(buf_id, "end", visual)
    elseif ch == "G" then
        ide.ed_move_cursor(buf_id, "doc_end", visual)
    elseif ch == "g" or ch == "d" or ch == "y" then
        state.pending = ch
    elseif ch == "i" then
        state.mode = "insert"
        ide.ctx_set("vimMode", "insert")
    elseif ch == "a" then
        ide.ed_move_cursor(buf_id, "right", false)
        state.mode = "insert"
        ide.ctx_set("vimMode", "insert")
    elseif ch == "o" then
        ide.ed_move_cursor(buf_id, "end", false)
        ide.ed_newline(buf_id)
        state.mode = "insert"
        ide.ctx_set("vimMode", "insert")
    elseif ch == "v" then
        state.mode = visual and "normal" or "visual"
        ide.ctx_set("vimMode", state.mode)
    elseif ch == "x" then
        ide.ed_delete_forward(buf_id)
    elseif ch == "u" then
        ide.ed_undo(buf_id)
    elseif ch == "p" then
        local clip = ide.clipboard_get()
        if clip and #clip > 0 then
            ide.ed_insert(buf_id, clip)
        end
    else
        return true -- swallow unbound normal-mode keys
    end
    return true
end

return M
