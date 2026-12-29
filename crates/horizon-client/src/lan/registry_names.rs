//! The network ids a server sends for registry names (`registry_protocol_id` on a server).
use super::hub::Hub;
use horizon_core::identifier::Identifier;
use horizon_protocol::registry::SyncedNames;

impl Hub {
    /// The network id of `name` in a built-in or synchronized registry, custom data component
    /// types included, as connections are sent it.
    pub fn synced_id(&self, registry: &Identifier, name: &Identifier) -> Option<i32> {
        SyncedNames {
            builtin: &self.sync.builtin,
            dynamic: &self.sync.dynamic,
        }
        .id(registry, name)
    }
}
