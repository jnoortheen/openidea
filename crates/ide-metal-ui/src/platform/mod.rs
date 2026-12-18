pub mod actions;
pub mod context;
pub mod i18n;
pub mod keymap;
pub mod state;
pub mod theme;

use self::actions::ActionRegistry;
use self::context::ContextStore;
use self::i18n::I18nCatalog;
use self::keymap::KeymapRegistry;
use self::state::ClientStateStore;
use self::theme::ThemeStore;

pub struct PlatformState {
    pub theme: ThemeStore,
    pub i18n: I18nCatalog,
    pub context: ContextStore,
    pub keymap: KeymapRegistry,
    pub actions: ActionRegistry,
    pub client: ClientStateStore,
}

impl PlatformState {
    pub fn new(project_root: &str) -> Self {
        let mut client = ClientStateStore::new();
        if !project_root.is_empty() {
            client.record_recent_project(project_root);
        }
        Self {
            theme: ThemeStore::new(),
            i18n: I18nCatalog::new(),
            context: ContextStore::default(),
            keymap: KeymapRegistry::new(),
            actions: ActionRegistry::default(),
            client,
        }
    }
}
