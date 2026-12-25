use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DockSide {
    Left,
    Right,
    Bottom,
}

impl DockSide {
    pub fn from_str_name(s: &str) -> Self {
        match s {
            "right" => Self::Right,
            "bottom" => Self::Bottom,
            _ => Self::Left,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolWindowSpec {
    pub id: String,
    pub title: String,
    pub icon: String,
    pub side: DockSide,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub badge: Option<String>,
    pub order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatusWidgetSpec {
    pub id: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub align_right: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    pub priority: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NotificationItem {
    pub id: u64,
    pub level: String,
    pub title: String,
    pub message: String,
    pub created_ms: f64,
    pub dismissed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackgroundTask {
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<f32>,
    pub cancellable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorTab {
    pub id: String,
    pub path: String,
    pub title: String,
    pub kind: String,
    pub dirty: bool,
    pub pinned: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EditorGroup {
    pub id: String,
    pub tabs: Vec<EditorTab>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_tab_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SplitLayout {
    Single,
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewMode {
    Normal,
    Zen,
    DistractionFree,
}

#[derive(Debug, Clone, Serialize)]
pub struct WorkbenchSnapshot {
    pub view_mode: ViewMode,
    pub split_layout: SplitLayout,
    pub active_group_id: String,
    pub groups: Vec<EditorGroup>,
    pub tool_windows: Vec<ToolWindowSpec>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_left: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_right: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_bottom: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub maximized_tool_window: Option<String>,
    pub status_widgets: Vec<StatusWidgetSpec>,
    pub tasks: Vec<BackgroundTask>,
    pub notifications: Vec<NotificationItem>,
    pub can_go_back: bool,
    pub can_go_forward: bool,
}

pub struct WorkbenchState {
    pub view_mode: ViewMode,
    pub split_layout: SplitLayout,
    pub groups: Vec<EditorGroup>,
    pub active_group_id: String,
    pub tool_windows: Vec<ToolWindowSpec>,
    pub active_left: Option<String>,
    pub active_right: Option<String>,
    pub active_bottom: Option<String>,
    pub maximized_tool_window: Option<String>,
    pub status_widgets: Vec<StatusWidgetSpec>,
    pub tasks: Vec<BackgroundTask>,
    pub notifications: VecDeque<NotificationItem>,
    next_notif_id: u64,
    history_back: Vec<String>,
    history_forward: Vec<String>,
}

impl WorkbenchState {
    pub fn new() -> Self {
        let mut wb = Self {
            view_mode: ViewMode::Normal,
            split_layout: SplitLayout::Single,
            groups: vec![EditorGroup { id: "primary".to_owned(), tabs: Vec::new(), active_tab_id: None }],
            active_group_id: "primary".to_owned(),
            tool_windows: Vec::new(),
            active_left: Some("project".to_owned()),
            active_right: None,
            active_bottom: None,
            maximized_tool_window: None,
            status_widgets: Vec::new(),
            tasks: Vec::new(),
            notifications: VecDeque::new(),
            next_notif_id: 1,
            history_back: Vec::new(),
            history_forward: Vec::new(),
        };
        wb.register_default_tool_windows();
        wb
    }

    fn register_default_tool_windows(&mut self) {
        let defaults = [
            ("project", "Project", "toolwindows/project", DockSide::Left, 10),
            ("vcs", "Commit", "toolwindows/commit", DockSide::Left, 20),
            ("structure", "Structure", "toolwindows/structure", DockSide::Left, 30),
            ("terminal", "Terminal", "toolwindows/terminal", DockSide::Bottom, 10),
            ("problems", "Problems", "toolwindows/problems", DockSide::Bottom, 20),
            ("todo", "TODO", "toolwindows/find", DockSide::Bottom, 22),
            ("run", "Run", "toolwindows/run", DockSide::Bottom, 25),
            ("git", "Git", "toolwindows/vcs", DockSide::Bottom, 30),
            ("services", "Services", "toolwindows/services", DockSide::Bottom, 40),
            ("lsp", "LSP & Perf", "toolwindows/profiler", DockSide::Bottom, 50),
            ("notifications", "Notifications", "toolwindows/notifications", DockSide::Right, 10),
            ("agents", "Agents", "openidea/toolwindows/agents", DockSide::Right, 20),
            ("database", "Database", "openidea/toolwindows/database", DockSide::Right, 30),
            ("github", "GitHub", "toolwindows/pullRequests", DockSide::Right, 40),
            ("http", "HTTP Client", "fileTypes/http", DockSide::Right, 50),
            ("languages", "Languages", "toolwindows/hierarchy", DockSide::Right, 60),
        ];
        for (id, title, icon, side, order) in defaults {
            self.register_tool_window(ToolWindowSpec {
                id: id.to_owned(),
                title: title.to_owned(),
                icon: icon.to_owned(),
                side,
                badge: None,
                order,
            });
        }
    }

    pub fn register_tool_window(&mut self, spec: ToolWindowSpec) {
        if let Some(existing) = self.tool_windows.iter_mut().find(|w| w.id == spec.id) {
            *existing = spec;
        } else {
            self.tool_windows.push(spec);
        }
        self.tool_windows.sort_by_key(|w| w.order);
    }

    pub fn toggle_tool_window(&mut self, id: &str) {
        let Some(side) = self.tool_windows.iter().find(|w| w.id == id).map(|w| w.side) else {
            return;
        };
        let slot = match side {
            DockSide::Left => &mut self.active_left,
            DockSide::Right => &mut self.active_right,
            DockSide::Bottom => &mut self.active_bottom,
        };
        if slot.as_deref() == Some(id) {
            *slot = None;
            if self.maximized_tool_window.as_deref() == Some(id) {
                self.maximized_tool_window = None;
            }
        } else {
            *slot = Some(id.to_owned());
        }
    }

    pub fn set_tool_window_badge(&mut self, id: &str, badge: Option<String>) {
        if let Some(tw) = self.tool_windows.iter_mut().find(|w| w.id == id) {
            tw.badge = badge;
        }
    }

    pub fn toggle_maximize_tool_window(&mut self, id: &str) {
        if self.maximized_tool_window.as_deref() == Some(id) {
            self.maximized_tool_window = None;
        } else {
            self.maximized_tool_window = Some(id.to_owned());
        }
    }

    pub fn upsert_status_widget(&mut self, widget: StatusWidgetSpec) {
        if let Some(existing) = self.status_widgets.iter_mut().find(|w| w.id == widget.id) {
            *existing = widget;
        } else {
            self.status_widgets.push(widget);
        }
        self.status_widgets.sort_by_key(|w| w.priority);
    }

    pub fn upsert_task(&mut self, task: BackgroundTask) {
        if let Some(existing) = self.tasks.iter_mut().find(|t| t.id == task.id) {
            *existing = task;
        } else {
            self.tasks.push(task);
        }
    }

    pub fn finish_task(&mut self, id: &str) {
        self.tasks.retain(|t| t.id != id);
    }

    pub fn notify(&mut self, level: &str, title: &str, message: &str, now_ms: f64) -> u64 {
        let id = self.next_notif_id;
        self.next_notif_id += 1;
        self.notifications.push_front(NotificationItem {
            id,
            level: level.to_owned(),
            title: title.to_owned(),
            message: message.to_owned(),
            created_ms: now_ms,
            dismissed: false,
        });
        while self.notifications.len() > 50 {
            self.notifications.pop_back();
        }
        id
    }

    pub fn dismiss_notification(&mut self, id: u64) {
        if let Some(n) = self.notifications.iter_mut().find(|n| n.id == id) {
            n.dismissed = true;
        }
    }

    pub fn set_view_mode(&mut self, mode: &str) {
        self.view_mode = match mode {
            "zen" => ViewMode::Zen,
            "distraction_free" => ViewMode::DistractionFree,
            _ => ViewMode::Normal,
        };
    }

    pub fn open_tab(&mut self, tab: EditorTab, group_id: Option<&str>) {
        let target_id = group_id.unwrap_or(&self.active_group_id).to_owned();
        if let Some(group) = self.groups.iter_mut().find(|g| g.id == target_id) {
            if let Some(prev) = &group.active_tab_id
                && prev != &tab.id
            {
                self.history_back.push(prev.clone());
                self.history_forward.clear();
            }
            if let Some(existing) = group.tabs.iter_mut().find(|t| t.id == tab.id) {
                existing.title = tab.title;
                existing.kind = tab.kind;
            } else {
                group.tabs.push(tab.clone());
            }
            group.active_tab_id = Some(tab.id);
            self.active_group_id = target_id;
        }
    }

    pub fn close_tab(&mut self, tab_id: &str, group_id: Option<&str>) {
        let target_id = group_id.unwrap_or(&self.active_group_id).to_owned();
        if let Some(group) = self.groups.iter_mut().find(|g| g.id == target_id)
            && let Some(idx) = group.tabs.iter().position(|t| t.id == tab_id)
        {
            group.tabs.remove(idx);
            if group.active_tab_id.as_deref() == Some(tab_id) {
                group.active_tab_id = group.tabs.get(idx.min(group.tabs.len().saturating_sub(1))).map(|t| t.id.clone());
            }
        }
    }

    pub fn toggle_pin_tab(&mut self, tab_id: &str) {
        for group in &mut self.groups {
            if let Some(tab) = group.tabs.iter_mut().find(|t| t.id == tab_id) {
                tab.pinned = !tab.pinned;
                // Keep pinned tabs sorted to the left.
                group.tabs.sort_by_key(|t| !t.pinned);
                break;
            }
        }
    }

    pub fn set_tab_color(&mut self, tab_id: &str, color: Option<String>) {
        for group in &mut self.groups {
            if let Some(tab) = group.tabs.iter_mut().find(|t| t.id == tab_id) {
                tab.color = color;
                break;
            }
        }
    }

    pub fn set_tab_dirty(&mut self, tab_id: &str, dirty: bool) {
        for group in &mut self.groups {
            if let Some(tab) = group.tabs.iter_mut().find(|t| t.id == tab_id) {
                tab.dirty = dirty;
                break;
            }
        }
    }

    pub fn split_editor(&mut self, direction: &str) {
        let layout = match direction {
            "vertical" => SplitLayout::Vertical,
            "single" => SplitLayout::Single,
            _ => SplitLayout::Horizontal,
        };
        self.split_layout = layout;
        if layout == SplitLayout::Single {
            if self.groups.len() > 1 {
                let extra = self.groups.split_off(1);
                for g in extra {
                    for tab in g.tabs {
                        if !self.groups[0].tabs.iter().any(|t| t.id == tab.id) {
                            self.groups[0].tabs.push(tab);
                        }
                    }
                }
            }
            self.active_group_id = "primary".to_owned();
        } else if self.groups.len() < 2 {
            // Clone active tab into the secondary split group if present.
            let active_tab = self
                .groups
                .first()
                .and_then(|g| g.active_tab_id.as_ref().and_then(|id| g.tabs.iter().find(|t| &t.id == id)))
                .cloned();
            let mut secondary = EditorGroup { id: "secondary".to_owned(), tabs: Vec::new(), active_tab_id: None };
            if let Some(t) = active_tab {
                secondary.active_tab_id = Some(t.id.clone());
                secondary.tabs.push(t);
            }
            self.groups.push(secondary);
            self.active_group_id = "secondary".to_owned();
        }
    }

    pub fn go_back(&mut self) -> Option<String> {
        let prev = self.history_back.pop()?;
        if let Some(group) = self.groups.iter_mut().find(|g| g.id == self.active_group_id) {
            if let Some(cur) = &group.active_tab_id {
                self.history_forward.push(cur.clone());
            }
            group.active_tab_id = Some(prev.clone());
        }
        Some(prev)
    }

    pub fn go_forward(&mut self) -> Option<String> {
        let next = self.history_forward.pop()?;
        if let Some(group) = self.groups.iter_mut().find(|g| g.id == self.active_group_id) {
            if let Some(cur) = &group.active_tab_id {
                self.history_back.push(cur.clone());
            }
            group.active_tab_id = Some(next.clone());
        }
        Some(next)
    }

    pub fn snapshot(&self) -> WorkbenchSnapshot {
        WorkbenchSnapshot {
            view_mode: self.view_mode,
            split_layout: self.split_layout,
            active_group_id: self.active_group_id.clone(),
            groups: self.groups.clone(),
            tool_windows: self.tool_windows.clone(),
            active_left: self.active_left.clone(),
            active_right: self.active_right.clone(),
            active_bottom: self.active_bottom.clone(),
            maximized_tool_window: self.maximized_tool_window.clone(),
            status_widgets: self.status_widgets.clone(),
            tasks: self.tasks.clone(),
            notifications: self.notifications.iter().cloned().collect(),
            can_go_back: !self.history_back.is_empty(),
            can_go_forward: !self.history_forward.is_empty(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manages_tabs_splits_history_and_tool_windows() {
        let mut wb = WorkbenchState::new();
        assert_eq!(wb.active_left.as_deref(), Some("project"));
        wb.toggle_tool_window("project");
        assert!(wb.active_left.is_none());
        wb.toggle_tool_window("vcs");
        assert_eq!(wb.active_left.as_deref(), Some("vcs"));

        wb.open_tab(
            EditorTab {
                id: "a.rs".into(),
                path: "/tmp/a.rs".into(),
                title: "a.rs".into(),
                kind: "code".into(),
                dirty: false,
                pinned: false,
                color: None,
            },
            None,
        );
        wb.open_tab(
            EditorTab {
                id: "b.rs".into(),
                path: "/tmp/b.rs".into(),
                title: "b.rs".into(),
                kind: "code".into(),
                dirty: true,
                pinned: false,
                color: None,
            },
            None,
        );
        assert_eq!(wb.go_back().as_deref(), Some("a.rs"));
        assert_eq!(wb.go_forward().as_deref(), Some("b.rs"));

        wb.split_editor("horizontal");
        assert_eq!(wb.groups.len(), 2);
        wb.split_editor("single");
        assert_eq!(wb.groups.len(), 1);
    }
}
