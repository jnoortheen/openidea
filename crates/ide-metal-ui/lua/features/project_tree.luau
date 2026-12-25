-- Feature: Project Tree Tool Window (clean root-folder hierarchy matching OpenIDEA)
local UI = require("ui")

local M = {}

local function file_icon(name, is_dir)
    if is_dir then
        return "nodes/folder"
    end
    local ext = name:match("%.([^.]+)$")
    if ext == "rs" then
        return "openidea/fileTypes/rust"
    elseif ext == "ts" or ext == "tsx" then
        return "openidea/fileTypes/typescript"
    elseif ext == "py" then
        return "openidea/fileTypes/python"
    elseif ext == "json" then
        return "fileTypes/json"
    elseif ext == "md" or ext == "mdx" then
        return "openidea/fileTypes/markdown"
    elseif ext == "toml" or ext == "yaml" or ext == "yml" then
        return "fileTypes/yaml"
    end
    return "fileTypes/text"
end

local function load_children(dir_path)
    local raw = ide.list_dir(dir_path) or {}
    local out = {}
    for _, item in ipairs(raw) do
        local full = dir_path .. "/" .. item.name
        table.insert(out, {
            id = full,
            label = item.name,
            path = full,
            is_dir = item.is_dir,
            expanded = false,
            children = nil,
            icon = file_icon(item.name, item.is_dir),
        })
    end
    return out
end

function M.ensure_loaded(state)
    if not state.roots then
        local root = ide.project_root()
        local name = root:match("([^/]+)$") or root
        state.roots = {
            {
                id = root,
                label = name,
                path = root,
                is_dir = true,
                expanded = true,
                children = load_children(root),
                icon = "nodes/folder",
            },
            {
                id = "__external_libraries",
                label = "External Libraries",
                is_dir = true,
                expanded = false,
                children = {},
                icon = "nodes/ppLibFolder",
            },
            {
                id = "__scratches",
                label = "Scratches",
                is_dir = true,
                expanded = false,
                children = {},
                icon = "nodes/folder",
            },
            {
                id = "__db_consoles",
                label = "Database Consoles",
                is_dir = true,
                expanded = false,
                children = {},
                icon = "openidea/database/consoles",
            },
        }
    end
    state.tree = state.tree or { scroll_y = 0, selected_index = 1 }
    state.filter = state.filter or { value = "", focused = false }
end

local function filter_nodes(nodes, q_lower)
    local out = {}
    for _, node in ipairs(nodes or {}) do
        local label_match = node.label and node.label:lower():find(q_lower, 1, true) ~= nil
        local filtered_children = node.children and filter_nodes(node.children, q_lower) or nil
        if label_match or (filtered_children and #filtered_children > 0) then
            table.insert(out, {
                id = node.id,
                label = node.label,
                path = node.path,
                is_dir = node.is_dir,
                expanded = true,
                children = filtered_children,
                icon = node.icon,
                _orig = node,
            })
        end
    end
    return out
end

function M.render(rect, state, on_open_file, mouse)
    M.ensure_loaded(state)
    state.last_rect = rect
    local filter_h = 34
    UI.input(rect.x + 6, rect.y + 4, math.max(40, rect.w - 12), 26, state.filter, {
        placeholder = "Filter files...",
        icon = "general/search",
    }, mouse)

    local q = (state.filter and state.filter.value) or ""
    local roots = #q > 0 and filter_nodes(state.roots, q:lower()) or state.roots
    local res = UI.virtual_tree(rect.x, rect.y + filter_h, rect.w, math.max(0, rect.h - filter_h - 2), roots, state.tree, { row_h = 24 }, mouse)

    if res.clicked_index and res.items then
        local item = res.items[res.clicked_index]
        if item and item.node then
            local target = item.node._orig or item.node
            if target.is_dir then
                if item.node.expanded and not target.children and target.path then
                    target.children = load_children(target.path)
                end
            elseif on_open_file and target.path then
                on_open_file(target.path)
            end
        end
    end
end

return M
