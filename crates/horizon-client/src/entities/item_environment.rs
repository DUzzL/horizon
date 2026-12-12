use super::*;

impl ItemEntity {
    /// `Entity.applyEffectsFromBlocks` after the move: lava, fire and cactus
    /// hurt the item, then water or rain (`in_rain`, `Entity.isInRain`) puts it
    /// out. Each hit posts `entity_damage` at the item's position, and the hit
    /// that destroys it ends the pass. The burning of `Entity.baseTick` is
    /// [`ItemEntity::burning_tick`]'s.
    pub fn environment_tick(
        &mut self,
        mut world: &World,
        facts: &BlockFacts,
        can_be_hurt_by: &dyn Fn(&ItemStack, &str) -> bool,
        in_rain: bool,
    ) -> ItemEnvironmentTick {
        self.environment_tick_inner(&mut world, facts, can_be_hurt_by, in_rain, |_, _| false)
    }
    /// As `environment_tick`, allowing the caller to decide each actual damage attempt.
    pub fn environment_tick_with_hook(
        &mut self,
        mut world: &mut World,
        facts: &BlockFacts,
        can_be_hurt_by: &dyn Fn(&ItemStack, &str) -> bool,
        in_rain: bool,
        mut invulnerable: impl FnMut(&mut World, &str) -> bool,
    ) -> ItemEnvironmentTick {
        self.environment_tick_inner(
            &mut world,
            facts,
            can_be_hurt_by,
            in_rain,
            |world, damage| invulnerable(world, damage),
        )
    }
    fn environment_tick_inner<W: std::ops::Deref<Target = World>>(
        &mut self,
        world: &mut W,
        facts: &BlockFacts,
        can_be_hurt_by: &dyn Fn(&ItemStack, &str) -> bool,
        in_rain: bool,
        mut invulnerable: impl FnMut(&mut W, &str) -> bool,
    ) -> ItemEnvironmentTick {
        let fluid = self.fluid_at_feet(world, facts);
        let fire_immune = !can_be_hurt_by(&self.stack, "minecraft:in_fire");
        let mut hits = ItemHits::default();
        if fire_immune {
            self.fire_ticks = 0;
        }
        // `Entity.applyEffectsFromBlocks` snapshots `isOnFire` before the block
        // contacts, which may ignite the item this tick, then puts it out in
        // water or rain; the hiss compares the two.
        let was_on_fire = self.fire_ticks > 0;
        let blocks_apply = self.health > 0;
        let mut lava_hurt = false;
        // What the sections around the box may hold, for the three scans below:
        // every bit once `invulnerable` may have run, as it is lent the level.
        let mut near = crate::block_contact::contacts_around(world, facts, self.bounds());
        // LavaCauldronBlock.entityInside applies LAVA_IGNITE and then lavaHurt.
        // A cauldron is not a lava fluid, and removed items get no block effects.
        if self.health > 0 && !fire_immune {
            let contacts = usize::from(fluid == Fluid::Lava)
                + lava_cauldron_contacts(world, facts, self.bounds(), near);
            if contacts > 0 {
                self.fire_ticks = self.fire_ticks.max(300);
                near = u16::MAX;
            }
            // StepBasedCollector coalesces ignition but keeps each lavaHurt.
            for _ in 0..contacts {
                if self.health <= 0 {
                    break;
                }
                if can_be_hurt_by(&self.stack, "minecraft:lava")
                    && !invulnerable(world, "minecraft:lava")
                {
                    hits.hit(self, 4);
                    lava_hurt = true;
                }
            }
        }
        let fire_damage =
            crate::motion::environment::fire_contact_gated(world, facts, self.bounds(), near);
        if fire_damage > 0.0 && !fire_immune {
            near = u16::MAX;
            self.fire_ticks = self.fire_ticks.max(160);
            if can_be_hurt_by(&self.stack, "minecraft:in_fire")
                && !invulnerable(world, "minecraft:in_fire")
            {
                hits.hit(self, fire_damage as i32);
            }
        }
        // CactusBlock.entityInside: `entity.hurt(cactus, 1.0)`, a point a tick
        // (an item has no hurt cooldown), unless `canBeHurtBy` skips it.
        if crate::motion::environment::cactus_contact(world, facts, self.bounds(), near)
            && can_be_hurt_by(&self.stack, "minecraft:cactus")
            && !invulnerable(world, "minecraft:cactus")
        {
            hits.hit(self, 1);
        }
        let extinguished =
            blocks_apply && self.extinguish_if_wet(fluid == Fluid::Water, in_rain, was_on_fire);
        ItemEnvironmentTick {
            alive: self.health > 0,
            lava_hurt,
            extinguished,
            spilled: hits.spilled,
            damage_events: hits.events,
        }
    }
}
