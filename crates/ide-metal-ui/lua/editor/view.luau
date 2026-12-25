-- Core Code Editor GUI View (backed by Rust `ide-text` rope engine via `ide.ed_*`)
local UI = require("ui")

local M = {}

local SYN_LIGHT = {
    keyword = { r = 0.000, g = 0.200, b = 0.702, a = 1 },
    string = { r = 0.024, g = 0.490, b = 0.090, a = 1 },
    comment = { r = 0.549, g = 0.549, b = 0.549, a = 1 },
    number = { r = 0.090, g = 0.314, b = 0.922, a = 1 },
    type = { r = 0.000, g = 0.384, b = 0.478, a = 1 },
    attr = { r = 0.620, g = 0.533, b = 0.050, a = 1 },
}

local SYN_DARK = {
    keyword = { r = 0.812, g = 0.557, b = 0.427, a = 1 },
    string = { r = 0.416, g = 0.671, b = 0.451, a = 1 },
    comment = { r = 0.478, g = 0.494, b = 0.522, a = 1 },
    number = { r = 0.173, g = 0.722, b = 0.722, a = 1 },
    type = { r = 0.341, g = 0.667, b = 0.761, a = 1 },
    attr = { r = 0.702, g = 0.682, b = 0.384, a = 1 },
}

local function token_color(kind, p)
    local pal = p.dark and SYN_DARK or SYN_LIGHT
    return pal[kind] or p.fg
end

--- Render a code editor buffer in `rect = { x, y, w, h }`.
--- view_state = {
---   scroll_y = 0, scroll_x = 0, font_size = 13, line_h = 20,
---   find_open = false, find_input = { value = "", focused = false },
---   hover = { x, y, markdown }?,
---   completions = { items = {...}, state = { scroll_y = 0, selected_index = 1 } }?,
---   signature_help = string?,
---   code_actions = { { id, label } }?,
---   rename = { value = "", focused = true }?,
--- }
function M.render(rect, buf_id, view_state, mouse)
    local info = ide.ed_info(buf_id)
    if not info then
        UI.empty_state(rect.x, rect.y, rect.w, rect.h, "Buffer not loaded", buf_id)
        return
    end

    local p = UI.palette()
    local font_size = view_state.font_size or 13
    local line_h = view_state.line_h or 20
    local char_w = ide.char_width(font_size)
    local gutter_w = 64
    local code_x = rect.x + gutter_w + 8
    local code_w = math.max(0, rect.w - gutter_w - 16)
    local mono_font = { font = "mono" }

    local content_h = math.max(1, info.line_count) * line_h
    local max_scroll = math.max(0, content_h - rect.h + line_h * 3)
    view_state.scroll_y = math.max(0, math.min(max_scroll, view_state.scroll_y or 0))
    view_state.scroll_x = math.max(0, view_state.scroll_x or 0)

    local first_line = math.floor(view_state.scroll_y / line_h)
    local visible_count = math.ceil(rect.h / line_h) + 2
    local last_line = math.min(info.line_count, first_line + visible_count)

    local lines = ide.ed_visible_lines(buf_id, first_line, last_line)
    local diags = ide.ed_get_diagnostics(buf_id) or {}
    local primary = info.cursors[1]
    local active_line = primary and primary.head.line or 0

    -- Auto-scroll vertically when cursor line changes outside visible viewport
    if view_state._last_cursor_line ~= active_line then
        view_state._last_cursor_line = active_line
        local target_y = active_line * line_h
        if target_y < view_state.scroll_y then
            view_state.scroll_y = math.max(0, target_y - line_h)
        elseif target_y + line_h > view_state.scroll_y + rect.h then
            view_state.scroll_y = math.min(max_scroll, target_y - rect.h + line_h * 3)
        end
    end

    -- Find matches (if inline find bar is open)
    local find_matches = {}
    if view_state.find_open and view_state.find_input and #(view_state.find_input.value or "") > 0 then
        find_matches = ide.ed_find(buf_id, view_state.find_input.value, false) or {}
    end

    ide.push_clip(rect.x, rect.y, rect.w, rect.h)

    -- Cursor hover I-beam over code area
    if mouse and UI.hit(mouse.x, mouse.y, code_x, rect.y, code_w, rect.h) then
        ide.set_cursor("ibeam")
    end

    -- Gutter background & divider
    ide.line(rect.x + gutter_w, rect.y, rect.x + gutter_w, rect.y + rect.h, 1, p.border.r, p.border.g, p.border.b, p.border.a)

    local line_to_row = {}
    for _, vl in ipairs(lines) do
        local row = vl.visual_row or vl.line
        line_to_row[vl.line] = row
        local ly = rect.y + row * line_h - view_state.scroll_y

        -- Active line highlight
        if vl.line == active_line then
            UI.fill_rect(rect.x + gutter_w + 1, ly, rect.w - gutter_w - 1, line_h, p.bg_hover, 0)
        end

        -- Selection highlight rectangles for all cursors covering this line
        for _, c in ipairs(info.cursors) do
            local s, e = c.anchor, c.head
            if s.line > e.line or (s.line == e.line and s.col > e.col) then
                s, e = e, s
            end
            if (s.line ~= e.line or s.col ~= e.col) and vl.line >= s.line and vl.line <= e.line then
                local c0 = vl.line == s.line and s.col or 0
                local c1 = vl.line == e.line and e.col or (#vl.text + 1)
                if c1 > c0 then
                    local sx = code_x + c0 * char_w - view_state.scroll_x
                    local sw = (c1 - c0) * char_w
                    UI.fill_rect(sx, ly, sw, line_h, { r = p.bg_selected.r, g = p.bg_selected.g, b = p.bg_selected.b, a = 0.72 }, 2)
                end
            end
        end

        -- Breakpoint indicator (clickable in left 18px of gutter)
        if vl.has_breakpoint then
            UI.fill_rect(rect.x + 6, ly + (line_h - 10) * 0.5, 10, 10, p.danger, 5)
        end
        if mouse and mouse.clicked and UI.hit(mouse.x, mouse.y, rect.x, ly, 20, line_h) then
            ide.ed_toggle_breakpoint(buf_id, vl.line)
        end

        -- Line number
        local num_str = tostring(vl.line + 1)
        local nw = ide.measure_text(num_str, 11.5, mono_font)
        UI.draw_text(
            rect.x + gutter_w - 18 - nw,
            ly + 3,
            num_str,
            11.5,
            vl.line == active_line and p.fg or p.fg_subtle,
            mono_font
        )

        -- Fold chevron
        if vl.fold_state then
            local chev = vl.fold_state == "closed" and ">" or "v"
            UI.draw_text(rect.x + gutter_w - 13, ly + 3, chev, 10, p.fg_subtle, { font = "ui" })
            if mouse and mouse.clicked and UI.hit(mouse.x, mouse.y, rect.x + gutter_w - 16, ly, 16, line_h) then
                ide.ed_toggle_fold(buf_id, vl.line)
            end
        end

        -- Git gutter mark
        if vl.git_mark then
            local gc = vl.git_mark == "added" and p.success or (vl.git_mark == "deleted" and p.danger or p.accent)
            UI.fill_rect(rect.x + gutter_w - 2, ly + 1, 2.5, line_h - 2, gc, 1)
        end

        -- Find match highlights on this line
        for _, m in ipairs(find_matches) do
            if m.line == vl.line then
                local mx = code_x + m.start_col * char_w - view_state.scroll_x
                local mw = math.max(char_w, (m.end_col - m.start_col) * char_w)
                UI.fill_rect(mx, ly + 1, mw, line_h - 2, { r = p.warning.r, g = p.warning.g, b = p.warning.b, a = 0.35 }, 2)
            end
        end

        -- Matched bracket highlight
        if info.matched_bracket and info.matched_bracket.line == vl.line then
            local bx = code_x + info.matched_bracket.col * char_w - view_state.scroll_x
            UI.stroke_rect(bx, ly + 1, char_w, line_h - 2, 1, p.accent, 2)
        end

        -- Syntax-highlighted tokens (UTF-8 byte-safe slicing + UTF-16 column positioning)
        for _, tok in ipairs(vl.tokens) do
            local sb = (tok.start_byte or tok.start_col) + 1
            local eb = tok.end_byte or tok.end_col
            local seg = vl.text:sub(sb, eb)
            if #seg > 0 then
                local tx = code_x + tok.start_col * char_w - view_state.scroll_x
                local tc = token_color(tok.kind, p)
                local opts = tok.kind == "comment" and { font = "mono", italic = true } or mono_font
                UI.draw_text(tx, ly + 2, seg, font_size, tc, opts)
            end
        end

        -- Diagnostic squiggles
        for _, d in ipairs(diags) do
            if d.line == vl.line then
                local dx = code_x + d.start_col * char_w - view_state.scroll_x
                local dw = math.max(char_w, (d.end_col - d.start_col) * char_w)
                local dc = d.severity == "error" and p.danger or (d.severity == "warning" and p.warning or p.accent)
                ide.squiggle(dx, ly + line_h - 3, dw, dc.r, dc.g, dc.b, dc.a or 1)
            end
        end

        -- Click or drag in code area sets/extends cursor (Alt+Click adds multi-cursor; 2x word, 3x line)
        if mouse and UI.hit(mouse.x, mouse.y, code_x, ly, code_w, line_h) then
            if mouse.clicked then
                local col = math.max(0, math.floor((mouse.x - code_x + view_state.scroll_x + char_w * 0.5) / char_w))
                local cc = mouse.click_count or 1
                if mouse.alt then
                    ide.ed_add_cursor(buf_id, vl.line, col)
                elseif cc >= 3 then
                    ide.ed_set_cursor(buf_id, vl.line, 0, false)
                    ide.ed_set_cursor(buf_id, vl.line, ide.utf16_len(vl.text), true)
                elseif cc == 2 then
                    local len = #vl.text
                    local s_idx = math.min(len, col + 1)
                    local e_idx = s_idx
                    while s_idx > 1 and vl.text:sub(s_idx - 1, s_idx - 1):match("[%w_]") do
                        s_idx -= 1
                    end
                    while e_idx <= len and vl.text:sub(e_idx, e_idx):match("[%w_]") do
                        e_idx += 1
                    end
                    ide.ed_set_cursor(buf_id, vl.line, s_idx - 1, false)
                    ide.ed_set_cursor(buf_id, vl.line, e_idx - 1, true)
                else
                    ide.ed_set_cursor(buf_id, vl.line, col, mouse.shift == true)
                    view_state._dragging_sel = true
                end
            elseif mouse.down and view_state._dragging_sel then
                local col = math.max(0, math.floor((mouse.x - code_x + view_state.scroll_x + char_w * 0.5) / char_w))
                ide.ed_set_cursor(buf_id, vl.line, col, true)
            end
        end
    end
    if mouse and not mouse.down then
        view_state._dragging_sel = false
    end

    -- Multi-cursor carets & selections
    for _, c in ipairs(info.cursors) do
        local row = line_to_row[c.head.line]
        if row ~= nil then
            local cx = code_x + c.head.col * char_w - view_state.scroll_x
            local cy = rect.y + row * line_h - view_state.scroll_y
            if cy >= rect.y - line_h and cy <= rect.y + rect.h then
                UI.fill_rect(cx, cy + 2, 1.8, line_h - 4, p.accent, 0)
            end
        end
    end

    -- Scrollbar
    UI.scrollbar_v(rect.x + rect.w - 8, rect.y + 4, 6, rect.h - 8, view_state.scroll_y, content_h, rect.h)

    -- Inline Find bar overlay
    if view_state.find_open and view_state.find_input then
        local fw = math.min(390, rect.w - 24)
        local fx, fy = UI.popup(rect.x + rect.w - fw - 14, rect.y + 8, fw, 38, rect.x + rect.w, rect.y + rect.h)
        UI.input(fx + 6, fy + 5, fw - 144, 28, view_state.find_input, { placeholder = "Find in file...", icon = "general/search" }, mouse)
        local total_hits = #find_matches
        view_state.find_idx = math.max(1, math.min(math.max(1, total_hits), view_state.find_idx or 1))
        local hit_str = total_hits > 0 and (tostring(view_state.find_idx) .. "/" .. tostring(total_hits)) or "0 hits"
        UI.draw_text(fx + fw - 132, fy + 11, hit_str, 11, p.fg_muted, { font = "ui" })
        if UI.button(fx + fw - 78, fy + 7, 22, 24, { label = "<", variant = "ghost" }, mouse) and total_hits > 0 then
            view_state.find_idx = ((view_state.find_idx - 2) % total_hits) + 1
            local m = find_matches[view_state.find_idx]
            ide.ed_set_cursor(buf_id, m.line, m.start_col, false)
            ide.ed_set_cursor(buf_id, m.line, m.end_col, true)
            view_state.scroll_y = math.max(0, m.line * line_h - rect.h * 0.35)
        end
        if UI.button(fx + fw - 54, fy + 7, 22, 24, { label = ">", variant = "ghost" }, mouse) and total_hits > 0 then
            view_state.find_idx = (view_state.find_idx % total_hits) + 1
            local m = find_matches[view_state.find_idx]
            ide.ed_set_cursor(buf_id, m.line, m.start_col, false)
            ide.ed_set_cursor(buf_id, m.line, m.end_col, true)
            view_state.scroll_y = math.max(0, m.line * line_h - rect.h * 0.35)
        end
        if UI.button(fx + fw - 28, fy + 7, 22, 24, { label = "x", variant = "ghost" }, mouse) then
            view_state.find_open = false
            view_state.find_input.focused = false
        end
    end

    -- Signature help banner
    if view_state.signature_help and #view_state.signature_help > 0 and primary then
        local prow = line_to_row[primary.head.line] or primary.head.line
        local sx = code_x + primary.head.col * char_w - view_state.scroll_x
        local sy = rect.y + prow * line_h - view_state.scroll_y - 30
        local sw = math.min(440, ide.measure_text(view_state.signature_help, 12, mono_font) + 20)
        local px, py = UI.popup(sx, sy, sw, 26, rect.x + rect.w, rect.y + rect.h)
        UI.draw_text(px + 10, py + 5, view_state.signature_help, 12, p.fg, mono_font)
    end

    -- LSP Hover popover
    if view_state.hover and view_state.hover.markdown then
        local hw, hh = 360, 140
        local px, py = UI.popup(view_state.hover.x, view_state.hover.y, hw, hh, rect.x + rect.w, rect.y + rect.h)
        UI.markdown_view(px + 4, py + 4, hw - 8, hh - 8, view_state.hover.markdown, 0)
        if mouse and mouse.clicked and not UI.hit(mouse.x, mouse.y, px, py, hw, hh) then
            view_state.hover = nil
        end
    end

    -- Completion popup
    if view_state.completions and #view_state.completions.items > 0 and primary then
        local prow = line_to_row[primary.head.line] or primary.head.line
        local cx = code_x + primary.head.col * char_w - view_state.scroll_x
        local cy = rect.y + (prow + 1) * line_h - view_state.scroll_y
        local cw, ch = 280, math.min(200, #view_state.completions.items * 26 + 8)
        local px, py = UI.popup(cx, cy, cw, ch, rect.x + rect.w, rect.y + rect.h)
        local cres = UI.virtual_list(px + 2, py + 4, cw - 4, ch - 8, view_state.completions.items, view_state.completions.state, { row_h = 26 }, mouse)
        if cres.clicked_index then
            local chosen = view_state.completions.items[cres.clicked_index]
            if chosen then
                local ins = chosen.insert_text or chosen.label
                if ins and #ins > 0 then
                    ide.ed_insert(buf_id, ins)
                end
            end
            view_state.completions = nil
        end
    end

    ide.pop_clip()
end

return M
