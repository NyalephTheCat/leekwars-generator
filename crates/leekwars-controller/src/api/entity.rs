//! Entity functions (fight functions §3).

use leekwars_data::{EntityState, EntityType};
use leekwars_engine::catalog::EffectParams;
use leekwars_engine::map::EntityId;
use leekwars_engine::stat::FightStat;

use super::{Api, Billing, Interrupt, Level, Meter, Warning, codes, fid};

/// An effect as `getEffects` describes it: `[type, value, caster, turns, critical, item,
/// target, modifiers]`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct EffectView {
    /// Effect type.
    pub kind: i64,
    /// Value.
    pub value: i32,
    /// Caster fid.
    pub caster: i32,
    /// Remaining turns (−1 infinite).
    pub turns: i32,
    /// Critical.
    pub critical: bool,
    /// Item id (0 for none).
    pub item: i32,
    /// Target fid.
    pub target: i32,
    /// Modifier bits.
    pub modifiers: i64,
}

/// An effect template as `getWeaponEffects` describes it: `[type, min, max, turns, targets,
/// modifiers]`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TemplateView {
    /// Effect type.
    pub kind: i64,
    /// Minimum (`value1`).
    pub min: f64,
    /// Maximum (`value1 + value2`).
    pub max: f64,
    /// Duration.
    pub turns: i32,
    /// Target mask bits.
    pub targets: i64,
    /// Modifier bits.
    pub modifiers: i64,
}

impl TemplateView {
    /// From item data.
    pub fn of(p: &EffectParams) -> Self {
        TemplateView {
            kind: i64::from(p.kind),
            min: p.value1,
            max: p.value1 + p.value2,
            turns: p.turns,
            targets: i64::from(p.targets.bits()),
            modifiers: i64::from(p.modifiers.bits()),
        }
    }
}

/// `getStats` key order.
pub const STATS_ORDER: [usize; 16] = [0, 1, 2, 3, 4, 5, 6, 9, 10, 11, 12, 13, 14, 15, 16, 17];

/// The characteristics read by `getStrength` & co.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Characteristic {
    /// Current life.
    Life,
    /// Max life.
    TotalLife,
    /// A stat slot (`base + buff`).
    Stat(FightStat),
    /// Available TP.
    Tp,
    /// Available MP.
    Mp,
}

impl Api<'_, '_> {
    /// `getLife`, `getStrength`… (stat resolver).
    pub fn characteristic(&self, e: Option<i32>, c: Characteristic) -> Option<i32> {
        let e = self.fight.entity(self.stat(e)?);
        Some(match c {
            Characteristic::Life => e.life,
            Characteristic::TotalLife => e.max_life,
            Characteristic::Stat(s) => e.stat(s),
            Characteristic::Tp => e.tp(),
            Characteristic::Mp => e.mp(),
        })
    }

    /// `getStat(entity, stat)`: 0 for a stat id outside 0…17.
    pub fn get_stat(&self, e: Option<i32>, stat: i32) -> Option<i32> {
        let e = self.fight.entity(self.stat(e)?);
        Some(match usize::try_from(stat).ok().filter(|&s| s < 18) {
            Some(s) => e.base.0[s].wrapping_add(e.buff.0[s]),
            None => 0,
        })
    }

    /// `getStats`: `(stat id, value)` in key order.
    pub fn get_stats(&self, e: Option<i32>) -> Option<Vec<(i32, i32)>> {
        let e = self.fight.entity(self.stat(e)?);
        Some(
            STATS_ORDER
                .iter()
                .map(|&s| (s as i32, e.base.0[s].wrapping_add(e.buff.0[s])))
                .collect(),
        )
    }

    /// `getCell`.
    pub fn get_cell(&self, e: Option<i32>) -> Option<i32> {
        self.fight
            .entity(self.plain(e)?)
            .cell
            .map(|c| i32::from(c.0))
    }

    /// `getWeapon`: `Some(None)` = no weapon held.
    pub fn get_weapon(&self, e: Option<i32>) -> Option<Option<i32>> {
        Some(self.fight.entity(self.stat(e)?).weapon)
    }

    /// `getWeapons`.
    pub fn get_weapons(&self, e: Option<i32>) -> Option<Vec<i32>> {
        Some(self.fight.entity(self.stat(e)?).weapons.clone())
    }

    /// `getChips`: ascending chip id.
    pub fn get_chips(&self, e: Option<i32>) -> Option<Vec<i32>> {
        let mut chips = self.fight.entity(self.stat(e)?).chips.clone();
        chips.sort_unstable();
        Some(chips)
    }

    /// `getComponents` (the engine has no components: always empty).
    pub fn get_components(&self, e: Option<i32>) -> Option<Vec<i32>> {
        self.stat(e).map(|_| Vec::new())
    }

    fn effect_views(&self, keys: &[leekwars_engine::effect::EffectKey]) -> Vec<EffectView> {
        keys.iter()
            .filter_map(|&k| self.fight.effects.get(k))
            .map(|e| EffectView {
                kind: i64::from(e.kind),
                value: e.value,
                caster: fid(e.caster),
                turns: e.turns,
                critical: e.critical,
                item: e.item.map_or(0, |i| i.id),
                target: fid(e.target),
                modifiers: i64::from(e.modifiers.bits()),
            })
            .collect()
    }

    /// `getEffects`.
    pub fn get_effects(&self, e: Option<i32>) -> Option<Vec<EffectView>> {
        let id = self.stat(e)?;
        Some(self.effect_views(&self.fight.entity(id).effects))
    }

    /// `getLaunchedEffects`.
    pub fn get_launched_effects(&self, e: Option<i32>) -> Option<Vec<EffectView>> {
        let id = self.stat(e)?;
        Some(self.effect_views(&self.fight.entity(id).launched))
    }

    /// `getPassiveEffects`: the passives of its weapons, weapon by weapon.
    pub fn get_passive_effects(&self, e: Option<i32>) -> Option<Vec<TemplateView>> {
        let id = self.stat(e)?;
        let catalog = self.fight.catalog;
        Some(
            self.fight
                .entity(id)
                .weapons
                .iter()
                .filter_map(|&w| catalog.weapon(w))
                .flat_map(|w| w.passives.iter().map(TemplateView::of))
                .collect(),
        )
    }

    /// `getStates`: state codes, ascending.
    pub fn get_states(&self, e: Option<i32>) -> Option<Vec<i32>> {
        let states = self.fight.entity(self.stat(e)?).states.0;
        Some((0..32).filter(|b| states & (1 << b) != 0).collect())
    }

    /// `getName`.
    pub fn get_name(&self, e: Option<i32>) -> Option<String> {
        Some(self.fight.entity(self.plain(e)?).name.clone())
    }

    fn starting_info(&self, id: EntityId) -> Option<&super::EntityInfo> {
        let e = self.fight.entity(id);
        let owner = if e.summon { e.owner? } else { id };
        self.info.entities.get(usize::from(owner.0))
    }

    /// `getAIName`.
    pub fn get_ai_name(&self, e: Option<i32>) -> Option<String> {
        let id = self.plain(e)?;
        self.starting_info(id)?.ai_name.clone()
    }

    /// `getAIPath`: only for a file of the caller's AI owner.
    pub fn get_ai_path(&self, e: Option<i32>) -> Option<String> {
        let id = self.plain(e)?;
        let target = self.starting_info(id)?;
        let mine = self.starting_info(self.actor.me)?;
        if target.ai_owner != mine.ai_owner {
            return None;
        }
        target.ai_path.clone()
    }

    /// `getAIID`.
    pub fn get_ai_id(&self, e: Option<i32>) -> Option<i64> {
        let id = self.identity(e)?;
        Some(self.starting_info(id)?.ai_id)
    }

    /// `getFarmerName`.
    pub fn get_farmer_name(&self, e: Option<i32>) -> Option<String> {
        let id = self.plain(e)?;
        self.starting_info(id)?.farmer_name.clone()
    }

    /// `getFarmerCountry`.
    pub fn get_farmer_country(&self, e: Option<i32>) -> Option<String> {
        let id = self.identity(e)?;
        self.starting_info(id)?.farmer_country.clone()
    }

    /// `getFarmerID`.
    pub fn get_farmer_id(&self, e: Option<i32>) -> Option<i64> {
        Some(self.fight.entity(self.identity(e)?).farmer)
    }

    /// `getTeamName` (`composition = false`) / `getCompositionName`.
    pub fn get_team_name(&self, e: Option<i32>, composition: bool) -> Option<String> {
        let team = self.fight.entity(self.plain(e)?).team;
        let t = self.info.teams.get(team)?;
        if composition {
            t.composition.clone()
        } else {
            t.name.clone()
        }
    }

    /// `getTeamID`.
    pub fn get_team_id(&self, e: Option<i32>) -> Option<i64> {
        let team = self.fight.entity(self.plain(e)?).team;
        Some(self.info.teams.get(team).map_or(0, |t| t.id))
    }

    /// `getSide`.
    pub fn get_side(&self, e: Option<i32>) -> Option<i32> {
        Some(self.fight.entity(self.plain(e)?).team as i32)
    }

    /// `getLeekID`.
    pub fn get_leek_id(&self, e: Option<i32>) -> Option<i64> {
        Some(self.fight.entity(self.plain(e)?).real_id)
    }

    /// `getLevel`.
    pub fn get_level(&self, e: Option<i32>) -> Option<i32> {
        Some(self.fight.entity(self.plain(e)?).level)
    }

    /// `getType`.
    pub fn get_type(&self, e: Option<i32>) -> Option<i64> {
        Some(i64::from(self.fight.entity(self.plain(e)?).kind))
    }

    /// `getBulbType`, `getPlantType`, `getMobType`, `getChestType`: the skin when the entity
    /// is of that kind, else −1.
    pub fn get_kind_skin(&self, e: Option<i32>, kind: EntityType) -> Option<i64> {
        let id = self.plain(e)?;
        let entity = self.fight.entity(id);
        if entity.kind != kind {
            return Some(-1);
        }
        Some(match kind {
            EntityType::Bulb | EntityType::Plant => entity.summon_template.map_or(-1, i64::from),
            _ => self.starting_info(id).map_or(0, |i| i.skin),
        })
    }

    /// `isSummon`.
    pub fn is_summon(&self, e: Option<i32>) -> Option<bool> {
        Some(self.fight.entity(self.plain(e)?).summon)
    }

    /// `getSummoner`: −1 if not a summon.
    pub fn get_summoner(&self, e: Option<i32>) -> Option<i32> {
        let e = self.fight.entity(self.plain(e)?);
        Some(if e.summon {
            e.owner.map_or(-1, fid)
        } else {
            -1
        })
    }

    /// `getSummons`: its living summons, in team order.
    pub fn get_summons(&self, e: Option<i32>) -> Option<Vec<i32>> {
        let id = self.plain(e)?;
        let team = self.fight.entity(id).team;
        Some(
            self.fight.teams[team]
                .members
                .iter()
                .filter(|&&m| {
                    let s = self.fight.entity(m);
                    s.summon && s.owner == Some(id) && s.is_alive()
                })
                .map(|&m| fid(m))
                .collect(),
        )
    }

    /// `isStatic`: false for an unknown entity.
    pub fn is_static(&self, e: Option<i32>) -> bool {
        self.plain(e)
            .is_some_and(|id| self.fight.entity(id).has_state(EntityState::Static))
    }

    /// `getBirthTurn`.
    pub fn get_birth_turn(&self, e: Option<i32>) -> Option<i32> {
        Some(self.fight.entity(self.plain(e)?).birth_turn)
    }

    /// `getEntityTurnOrder`: 1-based position, 0 if absent; `None` for unknown or dead.
    pub fn get_entity_turn_order(&self, e: Option<i32>) -> Option<i32> {
        let id = self.plain(e)?;
        if !self.fight.entity(id).is_alive() {
            return None;
        }
        Some(self.fight.order.index_of(id).map_or(0, |i| i as i32 + 1))
    }

    /// `getAwakeningZone`.
    pub fn get_awakening_zone(&self, e: Option<i32>) -> Option<i32> {
        let entity = self.fight.entity(self.plain(e)?);
        Some(
            entity
                .summon_template
                .filter(|_| entity.kind == EntityType::Plant)
                .and_then(|t| self.fight.catalog.summon(t))
                .map_or(0, |t| t.zone),
        )
    }

    /// `getPlantTrigger`.
    pub fn get_plant_trigger(&self) -> i32 {
        self.actor.plant_trigger.map_or(-1, fid)
    }

    /// `getPlantTriggers`: alive entities that woke it, ascending fid.
    pub fn get_plant_triggers(&self, e: Option<i32>) -> Option<Vec<i32>> {
        let id = self.plain(e)?;
        let mut out: Vec<i32> = self
            .fight
            .woken
            .iter()
            .filter(|&&(mover, plant)| plant == id && self.fight.entity(mover).is_alive())
            .map(|&(mover, _)| fid(mover))
            .collect();
        out.sort_unstable();
        out.dedup();
        Some(out)
    }

    /// `isAlive`.
    pub fn is_alive(&self, e: i32) -> bool {
        self.entity_id(e)
            .is_some_and(|id| self.fight.entity(id).is_alive())
    }

    /// `isDead`.
    pub fn is_dead(&self, e: i32) -> bool {
        self.entity_id(e)
            .is_some_and(|id| !self.fight.entity(id).is_alive())
    }

    /// `isAlly`.
    pub fn is_ally(&self, e: i32) -> bool {
        self.entity_id(e)
            .is_some_and(|id| self.fight.entity(id).team == self.my_team())
    }

    /// `isEnemy`.
    pub fn is_enemy(&self, e: i32) -> bool {
        self.entity_id(e)
            .is_some_and(|id| self.fight.entity(id).team != self.my_team())
    }

    /// `getItemUses`.
    pub fn get_item_uses(&self, item: i32) -> i32 {
        self.fight.entity(self.actor.me).uses(item)
    }

    /// `setWeapon`.
    pub fn set_weapon(&mut self, weapon: i32, meter: &mut dyn Meter) -> Result<bool, Interrupt> {
        if self.deny_in_hook("setWeapon", meter)? {
            return Ok(false);
        }
        if self.fight.catalog.weapon(weapon).is_none() {
            meter.warn(Warning {
                action: self.last_action(),
                level: Level::Warning,
                code: codes::WEAPON_NOT_EXISTS,
                params: Some(vec![weapon.to_string()]),
                billing: Billing::Unchecked,
            })?;
            return Ok(false);
        }
        if !self.fight.entity(self.actor.me).weapons.contains(&weapon) {
            meter.warn(Warning {
                action: self.last_action(),
                level: Level::Warning,
                code: codes::WEAPON_NOT_EQUIPPED,
                params: Some(vec![
                    weapon.to_string(),
                    self.fight
                        .catalog
                        .weapon(weapon)
                        .map_or_else(String::new, |w| w.name.clone()),
                ]),
                billing: Billing::Unchecked,
            })?;
            return Ok(false);
        }
        Ok(self.fight.set_weapon(self.actor.me, weapon))
    }

    /// The TP and count checks of `say` (turns spec §8.3); `true` when the message must be
    /// rendered and logged with [`Api::say_log`].
    pub fn say_pay(&mut self) -> bool {
        let me = self.actor.me;
        if !self.fight.can_act(me) || self.fight.entity(me).tp() < 1 {
            return false;
        }
        let entity = self.fight.entity_mut(me);
        entity.used_tp += 1;
        if entity.says >= 2 {
            return false;
        }
        entity.says += 1;
        true
    }

    /// Logs a paid `say` (text cut to 100 UTF-16 units, tabs as four spaces) and returns the
    /// logged text.
    pub fn say_log(&mut self, message: &str) -> String {
        let units: Vec<u16> = message.encode_utf16().take(100).collect();
        let text = String::from_utf16_lossy(&units);
        self.fight.log(leekwars_fightlog::Action::Say {
            message: text.replace('\t', "    "),
        });
        text
    }

    /// `lama`.
    pub fn lama(&mut self, meter: &mut dyn Meter) -> Result<(), Interrupt> {
        if self.deny_in_hook("lama", meter)? {
            return Ok(());
        }
        self.fight.lama(self.actor.me);
        Ok(())
    }
}
