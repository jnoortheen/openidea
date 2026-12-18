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

function M.render(rect, state, on_open_file, mouse)
    M.ensure_loaded(state)
    state.last_rect = rect
    local res = UI.virtual_tree(rect.x, rect.y + 2, rect.w, math.max(0, rect.h - 4), state.roots, state.tree, { row_h = 24 }, mouse)

    if res.clicked_index and res.items then
        local item = res.items[res.clicked_index]
        if item and item.node then
            if item.node.is_dir then
                if item.node.expanded and not item.node.children and item.node.path then
                    item.node.children = load_children(item.node.path)
                end
            elseif on_open_file and item.node.path then
                on_open_file(item.node.path)
            end
        end
    end
end

return M
