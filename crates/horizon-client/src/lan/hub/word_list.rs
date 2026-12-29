//! The server's word list, shared: what the server's
//! [`ChatGuard`](horizon_server_files::chat_guard::ChatGuard) holds answers `text_allowed`, and nothing else;
//! chat is the chat-guard mod's to filter. A region answers its own players' mods on its own thread, so
//! the server's hub and every region's hub hold this one guard, not copies.
use super::Hub;
use horizon_server_files::chat_guard::ChatGuard;

/// The server's word list, shared by the server's hub and the hubs of its regions.
pub type SharedChatGuard = std::sync::Arc<dyn ChatGuard>;

impl Hub {
    /// `server.toml`'s `[chat_filter]` (dedicated servers); `None` turns it off.
    pub fn set_chat_filter(&mut self, guard: Option<Box<dyn ChatGuard>>) {
        self.chat_filter = guard.map(SharedChatGuard::from);
    }

    /// Whether the filter holds a word of `text`: false without a filter.
    pub fn chat_filter_matches(&self, text: &str) -> bool {
        self.chat_filter.as_ref().is_some_and(|g| g.matches(text))
    }
}
