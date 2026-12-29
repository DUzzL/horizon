use super::*;
impl<R: RandomSource> Context<'_, '_, R> {
    /// The context a mod's own loot kinds see: drawn lazily, only when
    /// the table has a mod's kind, so the random stays untouched without.
    pub(super) fn native_ctx(&mut self) -> LootContext<'_> {
        let seed = self.random.next_long();
        LootContext {
            queried_table_id: self.query.id(),
            queried_stack: self.query.queried_stack.clone(),
            entity: self.entity.map(|e| &e.this),
            damage: self.entity.and_then(|e| e.damage.as_ref()),
            player: self.entity.and_then(|e| e.player.as_ref()),
            tool: self.query.tool.as_ref().map(|stack| LootTool {
                item: stack.item.clone(),
                enchantments: stack.enchantments.clone(),
            }),
            block: None,
            luck: self.luck,
            biome: self.biome,
            seed,
            place: current_native_loot_place(),
        }
    }
}

impl LootContext<'_> {
    /// Queried id, including the unknown fallback before the root completes.
    pub fn table_id(&self) -> &str {
        self.queried_table_id
            .as_deref()
            .unwrap_or(query::UNKNOWN_LOOT_TABLE)
    }
}
impl LootData {
    /// LootTable.getRandomItems with the given random (its state is
    /// advanced), luck and, for fishing, whether the hook is in open water.
    pub fn roll<R: RandomSource + Clone>(
        &self,
        table: &str,
        random: &mut R,
        luck: f32,
        biome: Option<&str>,
        open_water: Option<bool>,
    ) -> Vec<LootStack> {
        let Some(json) = self.tables.get(table) else {
            return Vec::new();
        };
        let mut c = Context {
            query: query::current_query(),
            data: self,
            random,
            biome,
            visited: Vec::new(),
            luck,
            open_water,
            entity: None,
            enchanted_level: None,
            origin: None,
            enchant_level: 0,
            thrown: false,
        };
        let mut items = Vec::new();
        c.table_raw(table, json, &mut |c, stack| c.data.split(stack, &mut items));
        c.finish_root(Some(table), &mut items);
        items
    }

    /// Roll an unnamed root, sharing any caller-supplied queried parameters.
    #[cfg(test)]
    pub fn roll_inline<R: RandomSource + Clone>(
        &self,
        table: &Value,
        random: &mut R,
    ) -> Vec<LootStack> {
        let mut c = Context {
            query: query::current_query(),
            data: self,
            random,
            biome: None,
            visited: Vec::new(),
            luck: 0.0,
            open_water: None,
            entity: None,
            enchanted_level: None,
            origin: None,
            enchant_level: 0,
            thrown: false,
        };
        let mut items = Vec::new();
        c.table_raw("<root>", table, &mut |c, stack| {
            c.data.split(stack, &mut items)
        });
        c.finish_root(None, &mut items);
        items
    }
}
#[cfg(test)]
#[path = "loot_query_tests.rs"]
mod tests;
