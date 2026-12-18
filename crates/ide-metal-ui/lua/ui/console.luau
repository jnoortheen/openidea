-- Rich Output Views: OutputConsole (ANSI-colored log pane) & MarkdownView
local T = require("ui/tokens")
local Layout = require("ui/layout")

local M = {}

local ANSI_COLORS = {
    [30] = { r = 0.25, g = 0.27, b = 0.30, a = 1 },
    [31] = { r = 0.88, g = 0.30, b = 0.32, a = 1 },
    [32] = { r = 0.24, g = 0.65, b = 0.38, a = 1 },
    [33] = { r = 0.84, g = 0.60, b = 0.20, a = 1 },
    [34] = { r = 0.28, g = 0.52, b = 0.92, a = 1 },
    [35] = { r = 0.72, g = 0.36, b = 0.84, a = 1 },
    [36] = { r = 0.16, g = 0.66, b = 0.72, a = 1 },
    [37] = { r = 0.82, g = 0.84, b = 0.87, a = 1 },
}

--- Strip SGR ANSI codes into colored segments `{ { text, color? } }`.
function M.parse_ansi_segments(line)
    local out = {}
    local cur_color = nil
    local i = 1
    while i <= #line do
        local esc = line:find("\27%[", i)
        if not esc then
            local tail = line:sub(i)
            if #tail > 0 then
                table.insert(out, { text = tail, color = cur_color })
            end
            break
        end
        if esc > i then
            table.insert(out, { text = line:sub(i, esc - 1), color = cur_color })
        end
        local m_pos = line:find("m", esc + 2)
        if not m_pos then
            break
        end
        local code_str = line:sub(esc + 2, m_pos - 1)
        local code = tonumber(code_str:match("(%d+)$"))
        if code == 0 then
            cur_color = nil
        elseif code and ANSI_COLORS[code] then
            cur_color = ANSI_COLORS[code]
        end
        i = m_pos + 1
    end
    return out
end

--- Virtualized OutputConsole / LogPane with ANSI colors & find highlight.
function M.output_console(x, y, w, h, lines, state, opts)
    local p = T.palette()
    local font = { font = "mono" }
    local font_size = (opts and opts.font_size) or 12
    local line_h = (opts and opts.line_h) or 18
    local content_h = #lines * line_h
    local max_scroll = math.max(0, content_h - h)
    state.scroll_y = math.max(0, math.min(max_scroll, state.scroll_y or 0))

    local first = math.max(1, math.floor(state.scroll_y / line_h) + 1)
    local last = math.min(#lines, math.ceil((state.scroll_y + h) / line_h) + 1)
    local query = opts and opts.find_query and #opts.find_query > 0 and opts.find_query:lower() or nil

    ide.push_clip(x, y, w, h)
    T.fill_rect(x, y, w, h, p.bg_elev, 0)
    for i = first, last do
        local ry = y + (i - 1) * line_h - state.scroll_y
        local raw = lines[i] or ""
        local segs = M.parse_ansi_segments(raw)
        local cx = x + 8
        for _, seg in ipairs(segs) do
            if query and seg.text:lower():find(query, 1, true) then
                local sw = ide.measure_text(seg.text, font_size, font)
                T.fill_rect(cx, ry + 1, sw, line_h - 2, { r = p.warning.r, g = p.warning.g, b = p.warning.b, a = 0.28 }, 2)
            end
            T.draw_text(cx, ry + 2, seg.text, font_size, seg.color or p.fg, font)
            cx += ide.measure_text(seg.text, font_size, font)
        end
    end
    Layout.scrollbar_v(x + w - 8, y + 2, 6, h - 4, state.scroll_y, content_h, h)
    ide.pop_clip()
end

--- Lightweight Markdown renderer (headings, bullets, fenced code blocks, paragraphs).
function M.markdown_view(x, y, w, h, markdown, scroll_y)
    local p = T.palette()
    local ui_font = { font = "ui" }
    local heading_font = { font = "ui", bold = true }
    local mono_font = { font = "mono" }

    ide.push_clip(x, y, w, h)
    local cy = y + 8 - (scroll_y or 0)
    local in_code = false

    for raw in (markdown .. "\n"):gmatch("(.-)\n") do
        if raw:sub(1, 3) == "```" then
            in_code = not in_code
            cy += 6
        elseif in_code then
            T.fill_rect(x + 8, cy - 2, w - 16, 19, p.bg_hover, 3)
            T.draw_text(x + 14, cy, raw, 12, p.fg, mono_font)
            cy += 19
        elseif raw:sub(1, 2) == "# " then
            T.draw_text(x + 8, cy, raw:sub(3), 17, p.fg, heading_font)
            cy += 26
        elseif raw:sub(1, 3) == "## " then
            T.draw_text(x + 8, cy, raw:sub(4), 15, p.fg, heading_font)
            cy += 23
        elseif raw:sub(1, 2) == "- " or raw:sub(1, 2) == "* " then
            T.draw_text(x + 12, cy, "• " .. raw:sub(3), 13, p.fg, ui_font)
            cy += 20
        elseif #raw == 0 then
            cy += 10
        else
            T.draw_text(x + 8, cy, raw, 13, p.fg, ui_font)
            cy += 20
        end
        if cy > y + h + 40 then
            break
        end
    end
    ide.pop_clip()
end

return M
