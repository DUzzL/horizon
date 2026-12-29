//! The hook a dedicated server's word list fills: the hub asks a [`ChatGuard`] when a mod calls `text_allowed`.
//! The engine has no list of its own; the platform's `horizon-chat-filter` ([docs/mutes.md]) installs one
//! ([`install`]) and the dedicated server loads it from `server.toml` ([`load`]). Without one every text is allowed.
use std::path::Path;
use std::sync::OnceLock;

/// A server's word list.
pub trait ChatGuard: Send + Sync {
    /// Whether `text` holds a word of the list.
    fn matches(&self, text: &str) -> bool;
}

/// What [`load`] gives: the list (`None`: off) and the lines to log, as (level, line).
#[derive(Default)]
pub struct Loaded {
    pub guard: Option<Box<dyn ChatGuard>>,
    pub log: Vec<(&'static str, String)>,
}

/// Reads a list's settings from `server.toml`'s text, its files from the server's folder `dir`.
pub type Loader = fn(server_toml: &str, dir: &Path) -> Loaded;

static LOADER: OnceLock<Loader> = OnceLock::new();

/// Gives the dedicated server its word list, once, before it starts; a second call is ignored.
pub fn install(loader: Loader) {
    let _ = LOADER.set(loader);
}

/// The installed list for this `server.toml`; none without one.
pub fn load(server_toml: &str, dir: &Path) -> Loaded {
    LOADER
        .get()
        .map_or_else(Loaded::default, |load| load(server_toml, dir))
}
