-- OpenIDEA Metal Design System Primitives (Phase 2)
local Tokens = require("ui/tokens")
local Layout = require("ui/layout")
local List = require("ui/list")
local Controls = require("ui/controls")
local Overlays = require("ui/overlays")
local Console = require("ui/console")

return {
    -- Tokens & helpers
    color = Tokens.color,
    metric = Tokens.metric,
    palette = Tokens.palette,
    hit = Tokens.hit,
    fill_rect = Tokens.fill_rect,
    stroke_rect = Tokens.stroke_rect,
    draw_text = Tokens.draw_text,
    draw_icon = Tokens.draw_icon,
    truncate_text = Tokens.truncate_text,

    -- Layout & navigation
    split_pane = Layout.split_pane,
    tabs = Layout.tabs,
    scrollbar_v = Layout.scrollbar_v,
    breadcrumbs = Layout.breadcrumbs,
    inset = Layout.inset,
    vstack = Layout.vstack,
    hstack = Layout.hstack,
    card = Layout.card,
    toolbar = Layout.toolbar,

    -- Virtualized list & tree
    virtual_list = List.virtual_list,
    flatten_tree = List.flatten_tree,
    virtual_tree = List.virtual_tree,

    -- Interactive controls
    button = Controls.button,
    input = Controls.input,
    input_handle_key = Controls.input_handle_key,
    checkbox = Controls.checkbox,
    select = Controls.select,
    slider = Controls.slider,
    chip = Controls.chip,
    kbd = Controls.kbd,
    empty_state = Controls.empty_state,

    -- Overlays & popups
    popup = Overlays.popup,
    menu = Overlays.menu,
    dialog = Overlays.dialog,
    picker_popup = Overlays.picker_popup,
    tooltip = Overlays.tooltip,

    -- Rich output & console
    parse_ansi_segments = Console.parse_ansi_segments,
    output_console = Console.output_console,
    markdown_view = Console.markdown_view,
}
