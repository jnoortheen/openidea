-- OpenIDEA Metal UI — Token & Interaction helpers (backed by Rust Phase 1 ThemeStore)
local M = {}

local FALLBACK_LIGHT = {
    bg_frame = { r = 0.914, g = 0.918, b = 0.933, a = 1.0 }, -- #e9eaee
    bg_app = { r = 1.000, g = 1.000, b = 1.000, a = 1.0 },   -- #ffffff (island)
    bg_elev = { r = 0.969, g = 0.973, b = 0.976, a = 1.0 },  -- #f7f8f9
    bg_popup = { r = 1.000, g = 1.000, b = 1.000, a = 1.0 },
    bg_hover = { r = 0.922, g = 0.929, b = 0.945, a = 1.0 },
    bg_toolbar_hover = { r = 0.000, g = 0.000, b = 0.000, a = 0.07 },
    bg_selected = { r = 0.816, g = 0.875, b = 0.996, a = 1.0 }, -- #d0dffe
    bg_tab_active = { r = 0.890, g = 0.922, b = 0.996, a = 1.0 }, -- #e3ebfe
    bg_input = { r = 1.000, g = 1.000, b = 1.000, a = 1.0 },
    border = { r = 0.914, g = 0.918, b = 0.933, a = 1.0 },   -- #e9eaee
    border_strong = { r = 0.820, g = 0.827, b = 0.851, a = 1.0 }, -- #d1d3d9
    fg = { r = 0.000, g = 0.000, b = 0.000, a = 1.0 },       -- #000000
    fg_muted = { r = 0.424, g = 0.439, b = 0.494, a = 1.0 }, -- #6c707e
    fg_subtle = { r = 0.624, g = 0.635, b = 0.659, a = 1.0 }, -- #9fa2a8
    accent = { r = 0.220, g = 0.443, b = 0.882, a = 1.0 },   -- #3871e1
    danger = { r = 0.773, g = 0.306, b = 0.345, a = 1.0 },   -- #c54e58
    warning = { r = 0.647, g = 0.412, b = 0.024, a = 1.0 },  -- #a56906
    success = { r = 0.200, g = 0.522, b = 0.333, a = 1.0 },  -- #338555
}

local FALLBACK_DARK = {
    bg_frame = { r = 0.149, g = 0.157, b = 0.173, a = 1.0 }, -- #26282c
    bg_app = { r = 0.098, g = 0.102, b = 0.110, a = 1.0 },   -- #191a1c (island)
    bg_elev = { r = 0.129, g = 0.137, b = 0.149, a = 1.0 },  -- #212326
    bg_popup = { r = 0.149, g = 0.157, b = 0.173, a = 1.0 },
    bg_hover = { r = 0.180, g = 0.184, b = 0.188, a = 1.0 },
    bg_toolbar_hover = { r = 1.000, g = 1.000, b = 1.000, a = 0.09 },
    bg_selected = { r = 0.165, g = 0.263, b = 0.443, a = 1.0 }, -- #2a4371
    bg_tab_active = { r = 0.180, g = 0.302, b = 0.537, a = 1.0 }, -- #2e4d89
    bg_input = { r = 0.098, g = 0.102, b = 0.110, a = 1.0 },
    border = { r = 0.149, g = 0.157, b = 0.173, a = 1.0 },   -- #26282c
    border_strong = { r = 0.251, g = 0.263, b = 0.290, a = 1.0 }, -- #40434a
    fg = { r = 0.820, g = 0.827, b = 0.851, a = 1.0 },       -- #d1d3d9
    fg_muted = { r = 0.549, g = 0.561, b = 0.584, a = 1.0 }, -- #8c8f95
    fg_subtle = { r = 0.451, g = 0.463, b = 0.486, a = 1.0 }, -- #73767c
    accent = { r = 0.220, g = 0.443, b = 0.882, a = 1.0 },   -- #3871e1
    danger = { r = 0.961, g = 0.494, b = 0.518, a = 1.0 },
    warning = { r = 0.835, g = 0.588, b = 0.216, a = 1.0 },
    success = { r = 0.427, g = 0.690, b = 0.514, a = 1.0 },
}

function M.color(css_token, fallback_key)
    local c = ide.theme_color(css_token)
    if c ~= nil then
        return c
    end
    local fb = ide.theme_is_dark() and FALLBACK_DARK or FALLBACK_LIGHT
    return fb[fallback_key or "fg"] or fb.fg
end

function M.metric(css_token, fallback)
    local v = ide.theme_metric(css_token)
    if v ~= nil then
        return v
    end
    return fallback
end

function M.palette()
    return {
        dark = ide.theme_is_dark(),
        bg_frame = M.color("--bg-frame", "bg_frame"),
        bg_app = M.color("--bg-app", "bg_app"),
        bg_elev = M.color("--bg-elev", "bg_elev"),
        bg_popup = M.color("--bg-popup", "bg_popup"),
        bg_hover = M.color("--bg-hover", "bg_hover"),
        bg_toolbar_hover = M.color("--bg-toolbar-hover", "bg_toolbar_hover"),
        bg_selected = M.color("--bg-selected", "bg_selected"),
        bg_tab_active = M.color("--bg-tab-selected", "bg_tab_active"),
        bg_input = M.color("--bg-input", "bg_input"),
        border = M.color("--border", "border"),
        border_strong = M.color("--border-strong", "border_strong"),
        fg = M.color("--fg", "fg"),
        fg_muted = M.color("--fg-muted", "fg_muted"),
        fg_subtle = M.color("--fg-subtle", "fg_subtle"),
        accent = M.color("--accent", "accent"),
        danger = M.color("--danger", "danger"),
        warning = M.color("--warning", "warning"),
        success = M.color("--success", "success"),
        space1 = M.metric("--space-1", 4),
        space2 = M.metric("--space-2", 8),
        space3 = M.metric("--space-3", 12),
        space4 = M.metric("--space-4", 16),
        island_gap = M.metric("--island-gap", 6),
        radius_island = 10,
        h_titlebar = M.metric("--h-titlebar", 40),
        h_statusbar = M.metric("--h-statusbar", 32),
    }
end

function M.hit(x, y, rx, ry, rw, rh)
    return x >= rx and x <= rx + rw and y >= ry and y <= ry + rh
end

function M.fill_rect(x, y, w, h, c, radius)
    ide.rect(x, y, w, h, c.r, c.g, c.b, c.a or 1.0, radius or 0)
end

function M.stroke_rect(x, y, w, h, thickness, c, radius)
    ide.rect_stroke(x, y, w, h, thickness, c.r, c.g, c.b, c.a or 1.0, radius or 0)
end

function M.draw_text(x, y, text, size, c, opts)
    ide.text(x, y, text, size, c.r, c.g, c.b, c.a or 1.0, opts)
end

function M.draw_icon(name, x, y, size, c, dark)
    ide.icon(name, x, y, size, {
        r = c and c.r or nil,
        g = c and c.g or nil,
        b = c and c.b or nil,
        a = c and (c.a or 1.0) or 1.0,
        dark = dark,
    })
end

function M.truncate_text(text, max_w, size, opts)
    if max_w <= 0 then
        return ""
    end
    if ide.measure_text(text, size, opts) <= max_w then
        return text
    end
    local ellipsis = "..."
    local ell_w = ide.measure_text(ellipsis, size, opts)
    if ell_w >= max_w then
        return ""
    end
    local lo, hi = 0, #text
    while lo < hi do
        local mid = math.floor((lo + hi + 1) / 2)
        if ide.measure_text(text:sub(1, mid), size, opts) + ell_w <= max_w then
            lo = mid
        else
            hi = mid - 1
        end
    end
    return text:sub(1, lo) .. ellipsis
end

return M
