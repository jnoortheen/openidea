use crate::platform::context::ContextStore;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize)]
pub struct ActionSpec {
    pub id: String,
    pub title: String,
    pub category: Option<String>,
    pub icon: Option<String>,
    pub when: Option<String>,
}

#[derive(Debug, Default)]
pub struct ActionRegistry {
    actions: HashMap<String, ActionSpec>,
    order: Vec<String>,
}

impl ActionRegistry {
    pub fn register(&mut self, spec: ActionSpec) {
        if !self.actions.contains_key(&spec.id) {
            self.order.push(spec.id.clone());
        }
        self.actions.insert(spec.id.clone(), spec);
    }

    pub fn get(&self, id: &str) -> Option<&ActionSpec> {
        self.actions.get(id)
    }

    pub fn is_enabled(&self, id: &str, ctx: &ContextStore) -> bool {
        self.actions.get(id).is_some_and(|a| ctx.eval_when(a.when.as_deref()))
    }

    pub fn search(&self, query: &str, ctx: &ContextStore) -> Vec<ActionSpec> {
        let q = query.trim().to_ascii_lowercase();
        let mut out = Vec::new();
        for id in &self.order {
            let Some(a) = self.actions.get(id) else {
                continue;
            };
            if !ctx.eval_when(a.when.as_deref()) {
                continue;
            }
            if q.is_empty()
                || a.title.to_ascii_lowercase().contains(&q)
                || a.id.to_ascii_lowercase().contains(&q)
                || a.category.as_deref().is_some_and(|c| c.to_ascii_lowercase().contains(&q))
            {
                out.push(a.clone());
            }
        }
        out
    }
}
