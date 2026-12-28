//! What each effect type does when created (effects spec §4) and on its periodic ticks (§4.2-4.4).

use leekwars_data::{EffectModifiers, EffectType, EntityState};
use leekwars_fightlog::{Action, DamageKind as LogDamage};

use crate::effect::EffectInstance;
use crate::fight::Fight;
use crate::map::EntityId;
use crate::numeric::{jround, jtrunc};
use crate::stat::FightStat as S;

fn fid(id: EntityId) -> i32 {
    i32::from(id.0)
}

impl Fight<'_> {
    fn s(&self, id: EntityId, stat: S) -> i32 {
        self.entity(id).stat(stat)
    }

    /// The cast's base roll `v1 + jet × v2`.
    fn roll(e: &EffectInstance) -> f64 {
        e.v1 + e.jet * e.v2
    }

    /// Buffs (`sign` = 1) or debuffs (`sign` = −1) a stat by the effect's value if positive.
    fn buff(&mut self, e: &mut EffectInstance, stat: S, sign: i32) {
        if e.value > 0 {
            self.push_stat(e, stat, sign * e.value);
        }
    }

    /// Runs the effect's `apply` (effects spec §4).
    pub(crate) fn apply_effect(&mut self, e: &mut EffectInstance) {
        use EffectType as T;
        let crit = e.critical_power();
        let (c, t) = (e.caster, e.target);
        match e.kind {
            T::Damage => self.apply_damage(e),
            T::Heal => {
                e.value = jround(
                    Self::roll(e)
                        * (1.0 + f64::from(self.s(c, S::Wisdom)) / 100.0)
                        * e.aoe
                        * crit
                        * f64::from(e.target_count),
                )
                .max(0);
                if e.turns == 0 {
                    if self.has_state(t, EntityState::Unhealable) {
                        return;
                    }
                    let target = self.entity(t);
                    e.value = e.value.min(target.max_life - target.life);
                    self.log(Action::Care {
                        entity: fid(t),
                        amount: i64::from(e.value),
                    });
                    self.entity_mut(t).add_life(e.value);
                }
            }
            T::RawHeal => {
                if self.has_state(t, EntityState::Unhealable) {
                    return;
                }
                e.value = jround(Self::roll(e) * e.aoe * crit * f64::from(e.target_count));
                let target = self.entity(t);
                e.value = e.value.min(target.max_life - target.life);
                self.log(Action::Care {
                    entity: fid(t),
                    amount: i64::from(e.value),
                });
                self.entity_mut(t).add_life(e.value);
            }
            T::Poison => {
                e.value = jround(
                    Self::roll(e)
                        * (1.0 + f64::from(self.s(c, S::Magic).max(0)) / 100.0)
                        * e.aoe
                        * crit
                        * (1.0 + f64::from(self.s(c, S::Power)) / 100.0),
                );
            }
            T::Aftereffect => {
                e.value = jround(
                    Self::roll(e) * (1.0 + f64::from(self.s(c, S::Science)) / 100.0) * e.aoe * crit,
                )
                .max(0);
                if self.has_state(t, EntityState::Invincible) {
                    e.value = 0;
                }
                e.value = e.value.min(self.entity(t).life);
                let erosion = jround(f64::from(e.value) * e.erosion_rate);
                self.log_damage(LogDamage::Poison, t, e.value, erosion);
                self.remove_life(t, e.value, erosion, Some(c));
                self.passive(t, EffectType::NovaDamageToMagic, erosion);
            }
            T::LifeDamage => self.apply_life_damage(e),
            T::Superinfection => self.apply_superinfection(e),
            // Stat buffs scaled by science.
            T::BuffStrength
            | T::BuffAgility
            | T::BuffMp
            | T::BuffTp
            | T::BuffResistance
            | T::BuffWisdom => {
                e.value = jround(
                    Self::roll(e) * (1.0 + f64::from(self.s(c, S::Science)) / 100.0) * e.aoe * crit,
                );
                let stat = match e.kind {
                    T::BuffStrength => S::Strength,
                    T::BuffAgility => S::Agility,
                    T::BuffMp => S::Mp,
                    T::BuffTp => S::Tp,
                    T::BuffResistance => S::Resistance,
                    _ => S::Wisdom,
                };
                self.buff(e, stat, 1);
            }
            // Raw buffs.
            T::RawBuffStrength
            | T::RawBuffMagic
            | T::RawBuffScience
            | T::RawBuffAgility
            | T::RawBuffResistance
            | T::RawBuffWisdom
            | T::RawBuffPower => {
                e.value = jround(Self::roll(e) * e.aoe * crit);
                let stat = match e.kind {
                    T::RawBuffStrength => S::Strength,
                    T::RawBuffMagic => S::Magic,
                    T::RawBuffScience => S::Science,
                    T::RawBuffAgility => S::Agility,
                    T::RawBuffResistance => S::Resistance,
                    T::RawBuffWisdom => S::Wisdom,
                    _ => S::Power,
                };
                self.buff(e, stat, 1);
            }
            T::RawBuffMp | T::RawBuffTp => {
                e.value = jround(Self::roll(e) * f64::from(e.target_count) * crit);
                let stat = if e.kind == T::RawBuffMp { S::Mp } else { S::Tp };
                self.buff(e, stat, 1);
            }
            // Shields.
            T::RelativeShield | T::AbsoluteShield => {
                e.value = jround(
                    Self::roll(e)
                        * (1.0 + f64::from(self.s(c, S::Resistance)) / 100.0)
                        * e.aoe
                        * crit,
                );
                let stat = if e.kind == T::RelativeShield {
                    S::RelativeShield
                } else {
                    S::AbsoluteShield
                };
                self.buff(e, stat, 1);
            }
            T::RawAbsoluteShield | T::RawRelativeShield => {
                e.value = jround(Self::roll(e) * e.aoe * crit);
                let stat = if e.kind == T::RawAbsoluteShield {
                    S::AbsoluteShield
                } else {
                    S::RelativeShield
                };
                self.buff(e, stat, 1);
            }
            T::DamageReturn => {
                e.value = jround(
                    Self::roll(e) * (1.0 + f64::from(self.s(c, S::Agility)) / 100.0) * e.aoe * crit,
                );
                self.buff(e, S::DamageReturn, 1);
            }
            // Shackles.
            T::ShackleMp
            | T::ShackleTp
            | T::ShackleStrength
            | T::ShackleMagic
            | T::ShackleAgility
            | T::ShackleWisdom => {
                e.value = jround(
                    Self::roll(e)
                        * (1.0 + f64::from(self.s(c, S::Magic).max(0)) / 100.0)
                        * e.aoe
                        * crit,
                );
                let stat = match e.kind {
                    T::ShackleMp => S::Mp,
                    T::ShackleTp => S::Tp,
                    T::ShackleStrength => S::Strength,
                    T::ShackleMagic => S::Magic,
                    T::ShackleAgility => S::Agility,
                    _ => S::Wisdom,
                };
                self.buff(e, stat, -1);
            }
            T::RawShackleStrength => {
                e.value = jround(Self::roll(e) * e.aoe * crit);
                self.buff(e, S::Strength, -1);
            }
            T::Vulnerability | T::AbsoluteVulnerability => {
                e.value = jround(Self::roll(e) * e.aoe * crit);
                let stat = if e.kind == T::Vulnerability {
                    S::RelativeShield
                } else {
                    S::AbsoluteShield
                };
                self.buff(e, stat, -1);
            }
            T::BoostMaxLife => {
                e.value = jround(
                    Self::roll(e) * (1.0 + f64::from(self.s(c, S::Wisdom)) / 100.0) * e.aoe * crit,
                )
                .max(0);
                if self.has_state(t, EntityState::Unhealable) {
                    self.gain_max_life(t, e.value);
                } else {
                    self.log(Action::BoostVitality {
                        entity: fid(t),
                        amount: i64::from(e.value),
                    });
                    let target = self.entity_mut(t);
                    target.max_life += e.value;
                    target.add_life(e.value);
                }
            }
            T::NovaVitality => {
                e.value = jround(
                    Self::roll(e) * (1.0 + f64::from(self.s(c, S::Science)) / 100.0) * e.aoe * crit,
                );
                self.gain_max_life(t, e.value);
            }
            T::NovaDamage => {
                let mut d = Self::roll(e)
                    * (1.0 + f64::from(self.s(c, S::Science).max(0)) / 100.0)
                    * e.aoe
                    * crit
                    * (1.0 + f64::from(self.s(c, S::Power)) / 100.0);
                if self.has_state(t, EntityState::Invincible) {
                    d = 0.0;
                }
                let target = self.entity(t);
                e.value = jround(d).min(target.max_life - target.life);
                self.log(Action::NovaDamage {
                    entity: fid(t),
                    amount: i64::from(e.value),
                    erosion: 0,
                });
                self.remove_life(t, 0, e.value, Some(c));
                self.passive(t, EffectType::NovaDamageToMagic, e.value);
            }
            T::Kill => {
                e.value = self.entity(t).life;
                self.log(Action::Kill {
                    caster: fid(t),
                    target: fid(t),
                });
                self.remove_life(t, e.value, 0, Some(c));
            }
            T::MultiplyStats => self.apply_multiply_stats(e),
            T::Debuff | T::TotalDebuff => self.apply_debuff(e),
            T::Antidote => {
                let poisons: Vec<_> = self
                    .entity(t)
                    .effects
                    .iter()
                    .copied()
                    .filter(|&k| self.effect(k).kind == T::Poison)
                    .collect();
                for key in poisons {
                    self.expire_effect(key);
                }
                self.log(Action::RemovePoisons { target: fid(t) });
            }
            T::RemoveShackles => {
                let shackles: Vec<_> = self
                    .entity(t)
                    .effects
                    .iter()
                    .copied()
                    .filter(|&k| {
                        let x = self.effect(k);
                        matches!(
                            x.kind,
                            T::ShackleMp
                                | T::ShackleTp
                                | T::ShackleStrength
                                | T::ShackleMagic
                                | T::ShackleAgility
                                | T::ShackleWisdom
                                | T::RawShackleStrength
                        ) && !x.modifiers.contains(EffectModifiers::IRREDUCTIBLE)
                    })
                    .collect();
                for key in shackles {
                    self.expire_effect(key);
                }
                self.log(Action::RemoveShackles { target: fid(t) });
            }
            T::StealLife => {
                if self.has_state(t, EntityState::Unhealable) {
                    return;
                }
                e.value = e.previous_total;
                if e.value > 0 {
                    let target = self.entity(t);
                    e.value = e.value.min(target.max_life - target.life);
                    self.log(Action::Care {
                        entity: fid(t),
                        amount: i64::from(e.value),
                    });
                    self.entity_mut(t).add_life(e.value);
                }
            }
            T::StealAbsoluteShield => {
                e.value = e.previous_total;
                self.buff(e, S::AbsoluteShield, 1);
            }
            T::AddState => {
                e.value = jtrunc(e.v1);
                let state = EntityState::from(i64::from(e.value));
                e.state = Some(state);
                self.entity_mut(t).states.insert(state);
                if state == EntityState::Amputated {
                    self.entity_mut(t).weapon = None;
                }
            }
            T::Invert => self.permutation(c, t),
            // Handled by the cast (teleport, slides, propagation) or separate entry points
            // (summon, resurrect): their apply does nothing.
            _ => {}
        }
    }

    fn log_damage(&mut self, kind: LogDamage, target: EntityId, value: i32, erosion: i32) {
        self.log(Action::Damage {
            kind,
            entity: fid(target),
            amount: i64::from(value),
            erosion: i64::from(erosion),
        });
    }

    fn apply_damage(&mut self, e: &mut EffectInstance) {
        let (c, t) = (e.caster, e.target);
        let mut d = Self::roll(e)
            * (1.0 + f64::from(self.s(c, S::Strength).max(0)) / 100.0)
            * e.aoe
            * e.critical_power()
            * f64::from(e.target_count)
            * (1.0 + f64::from(self.s(c, S::Power)) / 100.0);
        let ret = if t != c {
            jround(d * f64::from(self.s(t, S::DamageReturn)) / 100.0)
        } else {
            0
        };
        d -= d * (f64::from(self.s(t, S::RelativeShield)) / 100.0)
            + f64::from(self.s(t, S::AbsoluteShield));
        d = d.max(0.0);
        if self.has_state(t, EntityState::Invincible) {
            d = 0.0;
        }
        e.value = jround(d).min(self.entity(t).life);
        let steal = if t != c {
            jround(f64::from(e.value.wrapping_mul(self.s(c, S::Wisdom))) / 1000.0)
        } else {
            0
        };
        let erosion = jround(f64::from(e.value) * e.erosion_rate);
        self.log_damage(LogDamage::Direct, t, e.value, erosion);
        self.remove_life(t, e.value, erosion, Some(c));
        self.on_damage_passives(t, e.value);
        self.passive(t, EffectType::NovaDamageToMagic, erosion);
        // Life steal.
        let caster = self.entity(c);
        if caster.is_alive()
            && steal > 0
            && caster.life < caster.max_life
            && !caster.has_state(EntityState::Unhealable)
        {
            let steal = steal.min(caster.max_life - caster.life);
            if steal > 0 {
                self.log(Action::Care {
                    entity: fid(c),
                    amount: i64::from(steal),
                });
                self.entity_mut(c).add_life(steal);
            }
        }
        // Damage return.
        if ret > 0 && !self.has_state(c, EntityState::Invincible) {
            let ret = ret.min(self.entity(c).life);
            let ret_erosion = jround(f64::from(ret) * e.erosion_rate);
            if ret > 0 {
                self.log_damage(LogDamage::Return, c, ret, ret_erosion);
                self.remove_life(c, ret, ret_erosion, Some(t));
                self.passive(c, EffectType::NovaDamageToMagic, ret_erosion);
            }
        }
    }

    fn on_damage_passives(&mut self, id: EntityId, value: i32) {
        self.passive(id, EffectType::DamageToAbsoluteShield, value);
        self.passive(id, EffectType::DamageToStrength, value);
        self.passive(id, EffectType::DamageToResistance, value);
        self.damage_to_vitality(id, value);
    }

    /// DAMAGE_TO_VITALITY passives: a share of the direct damage taken goes to the max life,
    /// at once and without healing (no effect is created).
    fn damage_to_vitality(&mut self, id: EntityId, damage: i32) {
        if !self.entity(id).is_alive() {
            return;
        }
        let catalog = self.catalog;
        for i in 0..self.entity(id).weapons.len() {
            let Some(attack) = catalog.weapon(self.entity(id).weapons[i]) else {
                continue;
            };
            let passives = attack.passives.iter();
            for p in passives.filter(|p| p.kind == EffectType::DamageToVitality) {
                let gain = jround(f64::from(damage) * (p.value1 / 100.0));
                if gain > 0 {
                    self.gain_max_life(id, gain);
                }
            }
        }
    }

    /// More max life without healing.
    fn gain_max_life(&mut self, id: EntityId, value: i32) {
        self.log(Action::NovaVitality {
            entity: fid(id),
            amount: i64::from(value),
        });
        self.entity_mut(id).max_life += value;
    }

    fn apply_life_damage(&mut self, e: &mut EffectInstance) {
        let (c, t) = (e.caster, e.target);
        let mut d = (Self::roll(e) / 100.0)
            * f64::from(self.entity(c).life)
            * e.aoe
            * e.critical_power()
            * (1.0 + f64::from(self.s(c, S::Power)) / 100.0);
        if self.has_state(t, EntityState::Invincible) {
            d = 0.0;
        }
        let ret = if t != c {
            jround(d * f64::from(self.s(t, S::DamageReturn)) / 100.0)
        } else {
            0
        };
        d -= d * (f64::from(self.s(t, S::RelativeShield)) / 100.0)
            + f64::from(self.s(t, S::AbsoluteShield));
        d = d.max(0.0);
        e.value = jround(d).min(self.entity(t).life);
        let erosion = jround(f64::from(e.value) * e.erosion_rate);
        self.log_damage(LogDamage::Life, t, e.value, erosion);
        self.remove_life(t, e.value, erosion, Some(c));
        self.on_damage_passives(t, e.value);
        self.passive(t, EffectType::NovaDamageToMagic, erosion);
        if ret > 0 && !self.has_state(c, EntityState::Invincible) {
            let ret = ret.min(self.entity(c).life);
            let ret_erosion = jround(f64::from(ret) * e.erosion_rate);
            if ret > 0 {
                self.log_damage(LogDamage::Return, c, ret, ret_erosion);
                self.remove_life(c, ret, ret_erosion, Some(t));
            }
        }
    }

    fn apply_superinfection(&mut self, e: &mut EffectInstance) {
        let t = e.target;
        let ratio = ((Self::roll(e) / 100.0) * e.critical_power()).min(1.0);
        let mut sum = 0i32;
        let poisons: Vec<_> = self
            .entity(t)
            .effects
            .iter()
            .copied()
            .filter(|&k| {
                let x = self.effect(k);
                x.kind == EffectType::Poison && x.turns != -1
            })
            .collect();
        for key in poisons {
            let (value, turns, log_id) = {
                let x = self.effects.get_mut(key).expect("live effect");
                sum = sum.wrapping_add(x.value);
                x.turns -= 1;
                (x.value, x.turns, x.log_id)
            };
            let _ = value;
            if turns <= 0 {
                self.expire_effect(key);
            } else {
                self.log(Action::UpdateEffectTurns {
                    effect: log_id,
                    turns,
                });
            }
        }
        let mut dmg = jround(f64::from(sum) * ratio).min(self.entity(t).life);
        if self.has_state(t, EntityState::Invincible) {
            dmg = 0;
        }
        if dmg > 0 {
            let rate = if e.critical { 0.20 } else { 0.10 };
            let erosion = jround(f64::from(dmg) * rate);
            self.log_damage(LogDamage::Poison, t, dmg, erosion);
            self.remove_life(t, dmg, erosion, Some(e.caster));
            self.passive(t, EffectType::PoisonToScience, dmg);
            self.passive(t, EffectType::NovaDamageToMagic, erosion);
        }
        e.value = dmg;
    }

    fn apply_multiply_stats(&mut self, e: &mut EffectInstance) {
        let t = e.target;
        let f = jtrunc(e.v1);
        if f <= 1 {
            e.value = 0;
            return;
        }
        e.value = f;
        for stat in [
            S::Strength,
            S::Agility,
            S::Resistance,
            S::Wisdom,
            S::Science,
            S::Magic,
            S::Frequency,
            S::Tp,
            S::Mp,
        ] {
            let b = self.entity(t).base[stat].wrapping_mul(f - 1);
            if b > 0 {
                self.push_stat(e, stat, b);
            }
        }
        let entity = self.entity(t);
        let lb = entity.base[S::Life];
        let delta = if entity.max_life <= lb {
            lb.wrapping_mul(f - 1)
        } else {
            lb
        };
        let ratio = if entity.max_life <= 0 {
            1.0
        } else {
            f64::from(entity.life) / f64::from(entity.max_life)
        };
        let entity = self.entity_mut(t);
        entity.max_life += delta;
        let heal = jround(f64::from(entity.max_life) * ratio) - entity.life;
        if heal > 0 {
            entity.add_life(heal);
        }
    }

    fn apply_debuff(&mut self, e: &mut EffectInstance) {
        let t = e.target;
        e.value = jtrunc(Self::roll(e) * e.aoe * e.critical_power() * f64::from(e.target_count));
        let r = (1.0 - f64::from(e.value) / 100.0).max(0.0);
        let total = e.kind == EffectType::TotalDebuff;
        let keys: Vec<_> = self.entity(t).effects.clone();
        for key in keys {
            let Some(x) = self.effects.get(key) else {
                continue;
            };
            if !total && x.modifiers.contains(EffectModifiers::IRREDUCTIBLE) {
                continue;
            }
            let (new_value, log_id) = {
                let x = self.effects.get_mut(key).expect("live effect");
                if x.kind == EffectType::AddState {
                    if jround(r) == 0 {
                        x.value = 0;
                    }
                } else {
                    x.value = jround(f64::from(x.value) * r);
                    let mut deltas = Vec::new();
                    for slot in 0..x.stats.0.len() {
                        let s = x.stats.0[slot];
                        if s == 0 {
                            continue;
                        }
                        let sign = if s > 0 { 1.0f32 } else { -1.0f32 };
                        let new =
                            (jround(f64::from(s.unsigned_abs() as f32) * r) as f32 * sign) as i32;
                        let delta = new - s;
                        x.stats.0[slot] += delta;
                        deltas.push((slot, delta));
                    }
                    let entity_buff = &mut self.entities[usize::from(t.0)].buff;
                    for (slot, delta) in deltas {
                        entity_buff.0[slot] += delta;
                    }
                }
                (x.value, x.log_id)
            };
            if new_value <= 0 {
                self.expire_effect(key);
            } else {
                self.log(Action::UpdateEffect {
                    effect: log_id,
                    value: i64::from(new_value),
                });
            }
        }
        self.recompute_buffs(t);
        self.log(Action::ReduceEffects {
            target: fid(t),
            amount: i64::from(e.value),
        });
    }

    // ----------------------------------------------------------------------------------------
    // Periodic ticks (effects spec §4.2-4.4, §6.1)
    // ----------------------------------------------------------------------------------------

    /// Runs the tick of a periodic effect on its target.
    pub(crate) fn tick_effect(&mut self, key: crate::effect::EffectKey) {
        let Some(e) = self.effects.get(key).cloned() else {
            return;
        };
        let t = e.target;
        match e.kind {
            EffectType::Poison => {
                let mut dmg = e.value.min(self.entity(t).life);
                if self.has_state(t, EntityState::Invincible) {
                    dmg = 0;
                }
                if dmg > 0 {
                    let erosion = jround(f64::from(dmg) * e.erosion_rate);
                    self.log_damage(LogDamage::Poison, t, dmg, erosion);
                    self.remove_life(t, dmg, erosion, Some(e.caster));
                    self.passive(t, EffectType::PoisonToScience, dmg);
                    self.passive(t, EffectType::NovaDamageToMagic, erosion);
                }
            }
            EffectType::Aftereffect => {
                if self.has_state(t, EntityState::Invincible) {
                    return;
                }
                let value = e.value.min(self.entity(t).life);
                if let Some(x) = self.effects.get_mut(key) {
                    x.value = value;
                }
                let erosion = jround(f64::from(value) * e.erosion_rate);
                self.log_damage(LogDamage::Poison, t, value, erosion);
                self.remove_life(t, value, erosion, Some(e.caster));
                self.passive(t, EffectType::NovaDamageToMagic, erosion);
            }
            EffectType::Heal => {
                if self.has_state(t, EntityState::Unhealable) {
                    return;
                }
                let target = self.entity(t);
                let amount = e.value.min(target.max_life - target.life);
                self.log(Action::Care {
                    entity: fid(t),
                    amount: i64::from(amount),
                });
                self.entity_mut(t).add_life(amount);
            }
            _ => {}
        }
    }
}
