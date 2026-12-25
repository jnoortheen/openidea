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
        let mut theme = ThemeStore::new();
        if let Some(saved_theme) = client.theme() {
            theme.set_theme(saved_theme);
        }
        if let Some(saved_zoom) = client.zoom() {
            theme.set_zoom(saved_zoom);
        }
        let mut i18n = I18nCatalog::new();
        if let Some(saved_locale) = client.locale() {
            i18n.set_locale(saved_locale);
        }
        Self {
            theme,
            i18n,
            context: ContextStore::default(),
            keymap: KeymapRegistry::new(),
            actions: ActionRegistry::default(),
            client,
        }
    }
}
