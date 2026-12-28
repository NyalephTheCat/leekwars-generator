# Effects: rules specification

Clean-room description of how the reference fight generator creates, applies, stores, ticks and
removes effects. Written from a reading of the Java generator (facts only); nothing here is copied
code. File references are relative to
`leek-wars-generator/src/main/java/com/leekwars/generator/` and cite `File.java:line`.

Conventions used below:

- `v1`, `v2`: the effect's `value1` / `value2` (f64, from the item definition).
- `jet`: the roll in (0, 1) drawn once per cast (see [RNG](#9-rng-draws)).
- `aoe`: the area factor of the target (f64), `crit`: 1.3 on a critical cast, else 1.0.
- `tc`: `targetCount` (an int, multiplied as f64).
- `S(stat)`: the current value of a stat = base + buff (see [§2.1](#21-stats-and-buff-stats)).
- `jround(x)`: Java `Math.round` (nearest integer, ties toward +infinity), then narrowed to int.
- `trunc(x)`: Java `(int)` cast of an f64 (toward zero; NaN gives 0; saturating).
- All f64 arithmetic is evaluated **strictly left to right** as written; the order of the
  products is given exactly because it changes the last bit.
- Action codes and argument order follow `leekwars-core/docs/fightlog.md`. An action written
  `[101, target, pv, erosion]` is the JSON array as it appears in the log.

---

## 1. Effect types

| Code | Name | Class behaviour | Periodic |
|---|---|---|---|
| 1 | DAMAGE | §4.1 | no |
| 2 | HEAL | §4.2 | **yes** |
| 3 | BUFF_STRENGTH | §4.6 | no |
| 4 | BUFF_AGILITY | §4.6 | no |
| 5 | RELATIVE_SHIELD | §4.7 | no |
| 6 | ABSOLUTE_SHIELD | §4.7 | no |
| 7 | BUFF_MP | §4.6 | no |
| 8 | BUFF_TP | §4.6 | no |
| 9 | DEBUFF | §4.15 | no |
| 10 | TELEPORT | §4.20 (handled by the attack) | no |
| 11 | PERMUTATION (invert) | §4.20 | no |
| 12 | VITALITY | §4.11 | no |
| 13 | POISON | §4.3 | **yes** |
| 14 | SUMMON | no-op class, §4.21 | no |
| 15 | RESURRECT | no-op class, §4.21 | no |
| 16 | KILL | §4.13 | no |
| 17 | SHACKLE_MP | §4.9 | no |
| 18 | SHACKLE_TP | §4.9 | no |
| 19 | SHACKLE_STRENGTH | §4.9 | no |
| 20 | DAMAGE_RETURN | §4.8 | no |
| 21 | BUFF_RESISTANCE | §4.6 | no |
| 22 | BUFF_WISDOM | §4.6 | no |
| 23 | ANTIDOTE | §4.16 | no |
| 24 | SHACKLE_MAGIC | §4.9 | no |
| 25 | AFTEREFFECT | §4.4 | **yes** |
| 26 | VULNERABILITY | §4.10 | no |
| 27 | ABSOLUTE_VULNERABILITY | §4.10 | no |
| 28 | LIFE_DAMAGE | §4.5 | no |
| 29 | STEAL_ABSOLUTE_SHIELD | §4.18 | no |
| 30 | NOVA_DAMAGE | §4.12 | no |
| 31 | RAW_BUFF_MP | §4.6 (raw, special) | no |
| 32 | RAW_BUFF_TP | §4.6 (raw, special) | no |
| 33 | POISON_TO_SCIENCE | passive only, §5 | — |
| 34 | DAMAGE_TO_ABSOLUTE_SHIELD | passive only, §5 | — |
| 35 | DAMAGE_TO_STRENGTH | passive only, §5 | — |
| 36 | NOVA_DAMAGE_TO_MAGIC | passive only, §5 | — |
| 37 | RAW_ABSOLUTE_SHIELD | §4.7 (raw) | no |
| 38 | RAW_BUFF_STRENGTH | §4.6 (raw) | no |
| 39 | RAW_BUFF_MAGIC | §4.6 (raw) | no |
| 40 | RAW_BUFF_SCIENCE | §4.6 (raw) | no |
| 41 | RAW_BUFF_AGILITY | §4.6 (raw) | no |
| 42 | RAW_BUFF_RESISTANCE | §4.6 (raw) | no |
| 43 | PROPAGATION | handled by the attack, §4.22 | — |
| 44 | RAW_BUFF_WISDOM | §4.6 (raw) | no |
| 45 | NOVA_VITALITY | §4.11 | no |
| 46 | ATTRACT | §4.20 (handled by the attack) | no |
| 47 | SHACKLE_AGILITY | §4.9 | no |
| 48 | SHACKLE_WISDOM | §4.9 | no |
| 49 | REMOVE_SHACKLES | §4.17 | no |
| 50 | MOVED_TO_MP | passive only, §5 | — |
| 51 | PUSH | §4.20 (handled by the attack) | no |
| 52 | RAW_BUFF_POWER | §4.6 (raw) | no |
| 53 | REPEL | §4.20 (handled by the attack) | no |
| 54 | RAW_RELATIVE_SHIELD | §4.7 (raw) | no |
| 55 | ALLY_KILLED_TO_AGILITY | passive only, §5 | — |
| 56 | KILL_TO_TP | passive only, §5 | — |
| 57 | RAW_HEAL | §4.2 | no |
| 58 | CRITICAL_TO_HEAL | passive only, §5 | — |
| 59 | ADD_STATE | §4.19 | no |
| 60 | TOTAL_DEBUFF | §4.15 | no |
| 61 | STEAL_LIFE | §4.18 | no |
| 62 | MULTIPLY_STATS | §4.14 | no |
| 63 | DAMAGE_TO_RESISTANCE | passive only, §5 | — |
| 64 | SUPERINFECTION | §4.3b | no |
| 65 | RAW_SHACKLE_STRENGTH | §4.9 (raw) | no |
| 66 | DAMAGE_TO_VITALITY | passive only, §5 | — |

Codes: `Effect.java:17-81`. Factory table (one slot per code, `null` for 33-36, 43, 50, 55, 56,
58, 63, 66): `Effect.java:112-178`. "Periodic" means the class is one of Heal, Poison, Aftereffect
(the only subclasses of the periodic base, `PeriodicEffect.java:11`, `EffectHeal.java:7`,
`EffectPoison.java:8`, `EffectAftereffect.java:8`). Periodicity changes how the duration is
counted (§6).

Constants (`Effect.java:84-103`):

- Target filter bits: ENEMIES 1, ALLIES 2, CASTER 4, NON_SUMMONS 8, SUMMONS 16.
- Modifier bits: STACKABLE 1, MULTIPLIED_BY_TARGETS 2, ON_CASTER 4, NOT_REPLACEABLE 8,
  IRREDUCTIBLE 16.
- `CRITICAL_FACTOR = 1.3`.
- `EROSION_DAMAGE = 0.05`, `EROSION_POISON = 0.10`, `EROSION_CRITICAL_BONUS = 0.10`.

Entity states (ordinal = id, `attack/EntityState.java:4-17`): 0 NONE, 1 RESURRECTED, 2 UNHEALABLE,
3 INVINCIBLE, 4 PACIFIST, 5 HEAVY, 6 DENSE, 7 MAGNETIZED, 8 CHAINED, 9 ROOTED, 10 PETRIFIED,
11 STATIC, 12 STERILE, 13 AMPUTATED.

Damage kinds and the action code each one logs (`attack/DamageType.java:4-9`):
DIRECT 101, NOVA 107, RETURN 108, LIFE 109, POISON 110, **AFTEREFFECT 110** (not 111; see §10).

---

## 2. Data model

### 2.1 Stats and buff stats

1. Stat ids: LIFE 0, TP 1, MP 2, STRENGTH 3, AGILITY 4, FREQUENCY 5, WISDOM 6, ABSOLUTE_SHIELD 9,
   RELATIVE_SHIELD 10, RESISTANCE 11, SCIENCE 12, MAGIC 13, DAMAGE_RETURN 14, POWER 15, CORES 16,
   RAM 17. `state/Entity.java:59-74`. A stat container is an int array of 18 slots; iteration
   visits only non-zero slots in ascending id order (`state/Stats.java`).
2. Every entity has base stats and buff stats; the value used by every formula is
   `base + buff` (`Entity.java:724-726`). Relative/absolute shield and damage return are stats
   like any other (base normally 0).
3. Every effect instance owns its own stat container (`Effect.java:192`), filled by `apply`
   (e.g. a strength buff of 50 stores STRENGTH=+50; a shackle stores a negative value).
4. Buff stats are maintained two ways:
   - incrementally: `apply`, `reduce` and `mergeWith` push a delta into the target's buff stats
     at the moment they run (`Entity.java:1125-1129`);
   - full recompute: clear the buff stats **and the set of states**, then re-add the stat
     container and the state (if any) of every effect currently on the entity, in list order
     (`Entity.java:1113-1123`). This runs on every `removeEffect`, after a debuff pass, and on
     death.
5. Consequence: a delta pushed by an effect that is **not** stored on the entity (turns = 0,
   or value ≤ 0 after apply) survives only until the next full recompute of that entity, which
   silently drops it. Same for a state added by an ADD_STATE that is not stored.
   **Open:** no shipped item is known to rely on this transient behaviour (buffs with 0 turns);
   reproduce it literally.

### 2.2 Effect instance fields

Set at creation (`Effect.java:225-241`): `type`, `turns` (remaining; `-1` = infinite), `aoe`,
`v1`, `v2`, `critical`, `criticalPower` (1.3 or 1.0), `caster`, `target`, `attack` (the item; may
be null for engine-made effects), `jet`, `erosionRate`, `previousEffectTotalValue`, `targetCount`,
`propagate`, `modifiers`. Computed by `apply`: `value` (int) and the stat container, plus `state`
for ADD_STATE. `logID` is assigned when the effect is logged (§3.5).

### 2.3 Lists

- `target.effects`: ordered list of effects currently on an entity (`Entity.java:136`).
- `caster.launchedEffects`: ordered list of effects an entity has cast that are still stored
  somewhere (`Entity.java:139`). Every stored effect is in exactly one `effects` list and one
  `launchedEffects` list (they can be the same entity).
- "Same item" comparison used throughout: both effects have no item, or both have one and the
  item ids are equal (`Effect.java:255`, `Effect.java:269`).

---

## 3. Effect lifecycle (`createEffect`)

Inputs: `(type, turns, aoe, v1, v2, critical, target, caster, attack, jet, stackable,
previousEffectTotalValue, targetCount, propagate, modifiers)`. Returns an int, the
**effect total value** of this application. `Effect.java:207`.

### 3.1 Construction

1. If `type ≤ 0`, `type > 65`, or the type has no class (33-36, 43, 50, 55, 56, 58, 63): return 0,
   nothing happens, no log. `Effect.java:210-216`.
2. Copy all inputs into a new instance. `criticalPower = 1.3` if critical else `1.0`.
   `Effect.java:225-241`.
3. Erosion rate: `0.10` if type is POISON (13), else `0.05`; add `0.10` if critical.
   (So: 0.05 / 0.15 for every non-poison type, 0.10 / 0.20 for poison.) `Effect.java:236-237`.
4. `stacks = stackable AND type != ADD_STATE` (ADD_STATE never stacks). `Effect.java:247`.

### 3.2 Replacement (before apply)

5. If `turns != 0` (this includes -1) and not `stacks`: scan `target.effects` in order and find
   the **first** effect with the same type and the same item (any caster). If found: remove it
   from its caster's `launchedEffects`, then `target.removeEffect(it)`, which logs
   `[303, it.logID]` and fully recomputes the target's buff stats. Only one is removed.
   `Effect.java:250-262`, `Entity.java:1138-1144`.
   - This happens **before** apply and regardless of the new value: a replacement that ends with
     value 0 still deletes the old effect.
   - Because it happens before apply, formulas that read the target's (or, when caster ==
     target, the caster's) stats see them without the replaced effect.

### 3.3 Apply

6. Run the type's `apply` (§4). It computes `value`, may fill the stat container, may push
   incremental buff deltas, may log actions and change life. `Effect.java:264`.

### 3.4 Stacking (merge into an existing instance)

7. If `value > 0` and type is not ADD_STATE: scan `target.effects` in order for the first effect
   `e` with the same item, same type, `e.turns == turns` (remaining turns of the old one equal to
   the new effect's initial turns) and the **same caster**. If found:
   1. `e.value += new.value`;
   2. for every non-zero stat of `e`'s container (ascending id): add `+new.value` if that stat
      is positive, `-new.value` otherwise;
   3. log `[14, e.logID, new.value]` (STACK_EFFECT);
   4. return `new.value` (the new effect is discarded; no new id).
   `Effect.java:267-277`, `Effect.java:381-387`.
   - The target's buff stats were already moved by the new effect's apply (incremental), and the
     merged container now carries the same total, so the next recompute is consistent.
   - The search is **not** gated by `stackable`. For a non-stackable effect the replacement step
     has normally removed the only candidate, so merging cannot happen; for turns = 0 no stored
     effect has `turns == 0`, so it cannot happen either.
   - ADD_STACKED_EFFECT (305) is never emitted by this generator; stacking always produces
     STACK_EFFECT (14). `action/Action.java:47` (commented out).

### 3.5 Storing and the effect id

8. If `turns != 0` and `value > 0`: append to `target.effects`, append to
   `caster.launchedEffects`, then log the add. `Effect.java:280-285`.
9. The add action is `[kind, itemId, logID, caster, target, type, value, turns]`, plus a ninth
   element `modifiers` **only when modifiers != 0**. `kind` = 301 for a weapon item, 302 for a
   chip, and 302 with `itemId = 0` when the effect has no item. `turns` is the initial duration
   (`-1` for infinite). `Effect.java:297-302`, `action/ActionAddEffect.java:22`,
   `action/ActionAddEffect.java:49-58`.
10. `logID` comes from a per-fight counter starting at **0**, incremented by one at each add
    action, and only there (not on stack, not on rejected effects). `action/Actions.java:35`,
    `action/Actions.java:45-47`.
11. Return `value` (stored, stacked or neither). `Effect.java:286`.

### 3.6 Emission order of one `createEffect`

`[303 old]` (replacement) → actions logged by apply (damage, heal, death cascade, passive
reactions...) → `[14 …]` **or** `[301/302 …]` (or nothing). The add/stack action always comes
**after** the apply's own actions.

### 3.7 Effect total value and the cast loop

How an item cast feeds `createEffect` (`attack/Attack.java:164-282`):

1. Collect the area cells; every **alive** entity on them becomes a candidate, with
   `aoe = 1 - 0.2 × manhattan(targetCell, entityCell)`, or `aoe = 1.0` for the laser-line,
   first-in-line, all-allies and all-enemies areas. `Attack.java:175-182`, `Attack.java:315-325`.
2. Draw `jet` (one RNG draw, even if there are no candidates). `Attack.java:185`.
3. `previousEffectTotalValue = 0`, `propagate = 0`. For each effect parameter of the item, in
   definition order:
   1. If the caster is dead, skip this parameter (all remaining ones too). `Attack.java:193`.
   2. ATTRACT / PUSH / REPEL: move the candidates first (§4.20), **then** fall through to step 6
      like any ordinary effect (their classes do nothing, value 0).
   3. TELEPORT: teleport the caster (§4.20); does **not** touch `previousEffectTotalValue`.
   4. PROPAGATION: `propagate = trunc(v1)`; does not touch `previousEffectTotalValue`. Every
      later parameter of this cast receives this `propagate`. `Attack.java:230-232`.
   5. Otherwise (including types 46, 51, 53, 11, 14, 15):
   6. Build the effect's target list from the candidates, in candidate order: skip dead ones;
      skip those failing the target filter (§3.8); if ON_CASTER, skip the caster; if
      NOT_REPLACEABLE, skip any entity holding **any** effect from this item (any type, any
      caster). `Attack.java:244-260`, `Entity.java:1076-1081`.
   7. `tc` = size of that list if MULTIPLIED_BY_TARGETS, else 1. `Attack.java:261`.
   8. If not ON_CASTER: for each target in order, `total += createEffect(type, turns, aoe(target),
      v1, v2, critical, target, caster, item, jet, STACKABLE bit, previousEffectTotalValue, tc,
      propagate, modifiers)`. `Attack.java:263-270`.
   9. If ON_CASTER: one `createEffect` on the caster with `aoe = 1.0` and the same `tc`; its
      result is **not** added to `total`. `Attack.java:273-276`.
   10. `previousEffectTotalValue = total` (so it is 0 after an ON_CASTER effect, and after
       movement effects). `Attack.java:278`.
4. The target list of step 6 is built once; an entity that dies while the list is being
   processed (e.g. a summon killed by its summoner's death) is still visited. Damage to a dead
   entity still logs `[101, id, 0, 0]` (life is 0, so the clamp gives 0) and changes nothing.
5. A caster killed mid-list (by damage return) does not stop the current parameter's loop.
   **Open:** effects with turns created by a dead caster are stored and added to the dead
   caster's launched list after it was purged; they would never expire. Reproduce literally.

### 3.8 Target filter (`Attack.java:284-312`)

An entity passes when none of these holds: it is an enemy and bit ENEMIES is off; it is an ally
(same team, includes the caster) and bit ALLIES is off; it is the caster and bit CASTER is off;
it is not a summon and NON_SUMMONS is off; it is a summon and SUMMONS is off.

---

## 4. Effect types in detail

Unless stated otherwise: the formula computes `value`; "buff X by value" means: if `value > 0`,
set the stat container's X to `+value` and push `+value` to the target's buff X; "debuff X"
is the same with `-value`; otherwise nothing. No action is logged by apply unless listed.

### 4.1 DAMAGE (1) — `effect/EffectDamage.java:15-78`

1. `d = (v1 + jet×v2) × (1 + max(0, S_c(STRENGTH))/100.0) × aoe × crit × tc × (1 + S_c(POWER)/100.0)`
   (caster stats). `:18`
2. If target ≠ caster: `ret = jround(d × S_t(DAMAGE_RETURN) / 100.0)` (computed on the raw `d`,
   before shields **and before invincibility**). Else `ret = 0`. `:21-23`
3. Shields: `d = d − (d × (S_t(RELATIVE_SHIELD)/100.0) + S_t(ABSOLUTE_SHIELD))`; then
   `d = max(0, d)`. Negative shield stats (vulnerabilities) increase damage. `:26-27`
4. If target is INVINCIBLE: `d = 0`. `:29-31`
5. `value = jround(d)`; `value = min(value, target.life)`. `:33-37`
6. If target ≠ caster: `steal = jround(value × S_c(WISDOM) / 1000.0)` (the product is an int
   product first). `:40-42`
7. `erosion = jround(value × erosionRate)`. `:44`
8. Log `[101, target, value, erosion]` — always, even when value is 0. `:46`
9. `target.removeLife(value, erosion, attacker=caster, DIRECT)` (§7.1; may log death). `:47`
10. Target passives: on-direct-damage with `value`, then on-nova-damage with `erosion` (§5; both
    do nothing if the target is dead). `:48-49`
11. Life steal: if caster alive, `steal > 0`, caster not at full life and caster not UNHEALABLE:
    `steal = min(steal, caster.maxLife − caster.life)`; if still > 0, log `[103, caster, steal]`
    and heal the caster. `:52-61`
12. Damage return: if `ret > 0` and caster not INVINCIBLE: `ret = min(ret, caster.life)`;
    `retErosion = jround(ret × erosionRate)` (the attacking effect's rate, crit bonus included);
    if `ret > 0`: log `[108, caster, ret, retErosion]`, `caster.removeLife(ret, retErosion,
    attacker=target, RETURN)`, then caster on-nova-damage passives with `retErosion`. Return
    damage is applied even if the target died in step 9. `:64-77`
13. Effect total value = `value` (damage after clamp).

Emission order: `101` → [target death cascade] → [target passive effects] → [`103` caster] →
[`108` caster] → [caster death cascade] → [caster passive effects].

### 4.2 HEAL (2) and RAW_HEAL (57)

HEAL — `effect/EffectHeal.java:10-39`:

1. `value = jround((v1 + jet×v2) × (1 + S_c(WISDOM)/100.0) × aoe × crit × tc)`, then
   `value = max(0, value)`. `:12-14`
2. If `turns == 0` (instant): if target UNHEALABLE, stop (**value is kept**, so the computed
   amount is still returned as effect total value). Otherwise
   `value = min(value, maxLife − life)`, log `[103, target, value]` (even 0), heal. `:16-25`
3. If `turns != 0`: nothing happens now; the effect is stored (value = per-tick amount). `apply`
   does not check UNHEALABLE in this case.
4. Tick (start of the **target's** turn, §6.1): if target UNHEALABLE, skip (no log, turn still
   consumed). Else `amount = min(value, maxLife − life)`; log `[103, target, amount]` (even 0);
   heal, credited to the caster. `:29-39`

RAW_HEAL — `effect/EffectRawHeal.java:10-21`: if target UNHEALABLE, value stays 0 and nothing
happens. Else `value = jround((v1 + jet×v2) × aoe × crit × tc)`,
`value = min(value, maxLife − life)`, log `[103, target, value]`, heal. Always instant (not
periodic even if turns > 0; a stored RAW_HEAL would just be a display effect).

### 4.3 POISON (13) — `effect/EffectPoison.java:11-35`

1. Apply: `value = jround((v1 + jet×v2) × (1 + max(0, S_c(MAGIC))/100.0) × aoe × crit × (1 + S_c(POWER)/100.0))`.
   No `tc`. No damage now, no clamp. Stored if `turns != 0` and value > 0. `:12`
2. Tick (start of the target's turn): `dmg = min(value, life)`; if INVINCIBLE, `dmg = 0`.
   If `dmg > 0`: `erosion = jround(dmg × erosionRate)` (0.10 or 0.20); log
   `[110, target, dmg, erosion]`; `removeLife(dmg, erosion, attacker=poison caster, POISON)`;
   target on-poison-damage passives with `dmg`; target on-nova-damage passives with `erosion`.
   No log when `dmg == 0`. The stored `value` is not modified by a tick. `:16-35`
3. A poison with turns = 0 does nothing at all but still returns its computed value.

### 4.3b SUPERINFECTION (64) — `effect/EffectSuperinfection.java:29-76`

1. `ratio = min(1.0, ((v1 + jet×v2) / 100.0) × crit)` (no aoe, no tc, no stat). `:32`
2. `sum = 0`. Walk `target.effects` in order; for each POISON (type 13) whose turns ≠ -1:
   1. `sum += poison.value`;
   2. lose one turn: `turns -= 1`; if now ≤ 0, remove it from its caster's launched list and
      `removeEffect` (log `[303, id]`); else log `[309, id, newTurns]` (UPDATE_EFFECT_TURNS).
   `:36-54`, `Entity.java:1163-1171`, `Entity.java:1158-1160`
3. `dmg = jround(sum × ratio)`; `dmg = min(dmg, life)`; INVINCIBLE → 0 (poisons still lost
   their turn). `:56-62`
4. If `dmg > 0`: rate = 0.10 (+0.10 if critical); `erosion = jround(dmg × rate)`; log
   `[110, target, dmg, erosion]`; `removeLife(..., attacker=caster, POISON)`; on-poison-damage
   then on-nova-damage passives. `:64-73`
5. `value = dmg` (so it is stored only if it has turns and dmg > 0). Irreducible poisons are
   included.

### 4.4 AFTEREFFECT (25) — `effect/EffectAftereffect.java:11-46`

1. Apply: `value = jround((v1 + v2×jet) × (1 + S_c(SCIENCE)/100.0) × aoe × crit)`;
   `value = max(0, value)`; INVINCIBLE → 0; `value = min(value, life)` — the **stored** per-turn
   value is clamped to the target's life at cast time. `:13-21`
2. `erosion = jround(value × erosionRate)` (0.05/0.15: aftereffect uses the damage rate). Log
   `[110, target, value, erosion]` (always, even 0; code 110, see DamageType);
   `removeLife(value, erosion, caster, AFTEREFFECT)`; on-nova-damage passives with erosion.
   No on-direct-damage. `:23-27`
3. Stored if `turns != 0` and value > 0: hits once now plus once per tick.
4. Tick: if INVINCIBLE, skip entirely (no log; turn still consumed). Else
   `value = min(value, life)` (**persistently** lowers the stored value), erosion as above, log
   `[110, target, value, erosion]`, removeLife, on-nova-damage. `:31-46`

### 4.5 LIFE_DAMAGE (28) — `effect/EffectLifeDamage.java:13-58`

1. `d = ((v1 + jet×v2) / 100) × caster.life × aoe × crit × (1 + S_c(POWER)/100.0)` (caster's
   **current** life). `:16`
2. INVINCIBLE target → `d = 0` (here **before** the return computation). `:18-20`
3. If target ≠ caster: `ret = jround(d × S_t(DAMAGE_RETURN) / 100.0)`. `:23-25`
4. Shields exactly as DAMAGE step 3. `value = jround(d)`, `min(value, life)`. `:28-35`
5. `erosion = jround(value × erosionRate)`; log `[109, target, value, erosion]`;
   `removeLife(..., caster, LIFE)`; on-direct-damage(value); on-nova-damage(erosion). `:37-42`
6. No life steal.
7. Return as DAMAGE step 12 but: log `[108, caster, ret, retErosion]`, removeLife with attacker
   = target, **no** on-nova-damage passive call for the caster. `:45-57`

### 4.6 Stat buffs

Scaled by the caster's SCIENCE (not clamped at 0) — BUFF_STRENGTH 3 → STRENGTH, BUFF_AGILITY 4 →
AGILITY, BUFF_MP 7 → MP, BUFF_TP 8 → TP, BUFF_RESISTANCE 21 → RESISTANCE, BUFF_WISDOM 22 →
WISDOM:
`value = jround((v1 + v2×jet) × (1 + S_c(SCIENCE)/100.0) × aoe × crit)`, then buff the stat.
`EffectBuffStrength.java:11-15`, `EffectBuffAgility.java:11-15`, `EffectBuffMP.java:11-15`,
`EffectBuffTP.java:11-15`, `EffectBuffResistance.java:11-15`, `EffectBuffWisdom.java:11-15`.

Raw (no caster stat) — RAW_BUFF_STRENGTH 38, RAW_BUFF_MAGIC 39, RAW_BUFF_SCIENCE 40,
RAW_BUFF_AGILITY 41, RAW_BUFF_RESISTANCE 42, RAW_BUFF_WISDOM 44, RAW_BUFF_POWER 52 (→ POWER):
`value = jround((v1 + jet×v2) × aoe × crit)`, then buff. `EffectRawBuffStrength.java:11-15` and
siblings, `EffectRawBuffPower.java:11-15`.

Raw MP/TP — RAW_BUFF_MP 31, RAW_BUFF_TP 32: `value = jround((v1 + v2×jet) × tc × crit)` —
uses `tc` and **ignores aoe**. `EffectRawBuffMP.java:10-14`, `EffectRawBuffTP.java:10-14`.

No action besides the add/stack action. A buff of MP/TP changes the total MP/TP; the used
counters are separate, so remaining = total − used.

### 4.7 Shields

- RELATIVE_SHIELD 5 / ABSOLUTE_SHIELD 6: `value = jround((v1 + jet×v2) × (1 + S_c(RESISTANCE)/100.0) × aoe × crit)`;
  buff RELATIVE_SHIELD / ABSOLUTE_SHIELD. `EffectRelativeShield.java:10-14`,
  `EffectAbsoluteShield.java:11-15`.
- RAW_ABSOLUTE_SHIELD 37 / RAW_RELATIVE_SHIELD 54: `value = jround((v1 + jet×v2) × aoe × crit)`;
  buff. `EffectRawAbsoluteShield.java:11-15`, `EffectRawRelativeShield.java:10-14`.

### 4.8 DAMAGE_RETURN (20) — `EffectDamageReturn.java:11-15`

`value = jround((v1 + jet×v2) × (1 + S_c(AGILITY)/100.0) × aoe × crit)`; buff DAMAGE_RETURN
(percent of incoming raw damage, see §4.1 step 2).

### 4.9 Shackles

Scaled by the caster's MAGIC clamped at 0:
`value = jround((v1 + jet×v2) × (1.0 + max(0, S_c(MAGIC))/100.0) × aoe × crit)`, then debuff:
SHACKLE_MP 17 → MP, SHACKLE_TP 18 → TP, SHACKLE_STRENGTH 19 → STRENGTH, SHACKLE_MAGIC 24 →
MAGIC, SHACKLE_AGILITY 47 → AGILITY, SHACKLE_WISDOM 48 → WISDOM. `EffectShackleMP.java:11-15`,
`EffectShackleTP.java:12-16`, `EffectShackleStrength.java:12-16`, `EffectShackleMagic.java:12-16`,
`EffectShackleAgility.java:12-16`, `EffectShackleWisdom.java:12-16`.

RAW_SHACKLE_STRENGTH 65: `value = jround((v1 + jet×v2) × aoe × crit)`; debuff STRENGTH.
`EffectRawShackleStrength.java:15-19`.

Stats can go negative (no floor here). Consumers clamp where noted (damage uses
`max(0, strength)`, poison/shackles `max(0, magic)`, nova `max(0, science)`; heal, vitality,
buffs, shields, return do **not** clamp).

### 4.10 Vulnerabilities

- VULNERABILITY 26: `value = jround((v1 + v2×jet) × aoe × crit)`; debuff RELATIVE_SHIELD.
  `EffectVulnerability.java:11-15`.
- ABSOLUTE_VULNERABILITY 27: same formula; debuff ABSOLUTE_SHIELD.
  `EffectAbsoluteVulnerability.java:11-15`.

Not removed by REMOVE_SHACKLES.

### 4.11 VITALITY (12) and NOVA_VITALITY (45)

VITALITY — `EffectVitality.java:13-35`:
1. `value = jround((v1 + jet×v2) × (1 + S_c(WISDOM)/100.0) × aoe × crit)`; `value = max(0, value)`.
2. If target UNHEALABLE: log `[112, target, value]`, max life += value (current life unchanged).
3. Else: log `[104, target, value]`, max life += value, then heal by value (clamped to the new
   missing life by `addLife`).

NOVA_VITALITY — `EffectNovaVitality.java:11-14`:
`value = jround((v1 + jet×v2) × (1 + S_c(SCIENCE)/100.0) × aoe × crit)` (no floor: a negative
science can make it negative, and max life is then reduced; there is no floor at 1 on this path);
log `[112, target, value]`; max life += value.

### 4.12 NOVA_DAMAGE (30) — `EffectNovaDamage.java:14-28`

1. `d = (v1 + jet×v2) × (1 + max(0, S_c(SCIENCE))/100.0) × aoe × crit × (1 + S_c(POWER)/100.0)`.
2. INVINCIBLE → `d = 0`. `value = jround(d)`; `value = min(value, maxLife − life)` (only missing
   life can be eroded).
3. Log `[107, target, value, 0]`; `removeLife(pv=0, erosion=value, caster, NOVA)` (max life −=
   value, floor 1); target on-nova-damage passives with `value`.
4. No shields, no return, no extra erosion.

### 4.13 KILL (16) — `EffectKill.java:10-17`

`value = target.life`; log `[11, target, target]` (both fields carry the **target** id — the
caster id is not written, `action/ActionKill.java:13`); `removeLife(life, 0, caster, DIRECT)` →
death credited to the caster. Ignores INVINCIBLE. Total value = the life removed.

### 4.14 MULTIPLY_STATS (62) — `EffectMultiplyStats.java:13-61`

Used by the engine (Colossus), not by items.
1. `f = trunc(v1)`; if `f ≤ 1`, value 0, stop.
2. `value = f`. For STRENGTH, AGILITY, RESISTANCE, WISDOM, SCIENCE, MAGIC, FREQUENCY, TP, MP (this
   order): `b = base(stat) × (f − 1)`; if `b > 0` store it in the container and push `+b`.
3. Life: `lb = base(LIFE)`. If `maxLife ≤ lb`, `delta = lb × (f − 1)`, else `delta = lb` (the
   previous boost is still in max life because removing the old effect does not undo
   `addTotalLife`). `ratio = life / maxLife` (f64; 1.0 if maxLife ≤ 0). max life += delta. Then
   `heal = jround(maxLife × ratio) − life`; if > 0, add that much life (no log).
4. No action other than the add effect. Engine call: turns −1, not stackable, no item,
   IRREDUCTIBLE, caster = target (`state/State.java:817-819`), so each new call replaces the
   previous one (§3.2).

### 4.15 DEBUFF (9) and TOTAL_DEBUFF (60)

1. `value = trunc((v1 + jet×v2) × aoe × crit × tc)` — **truncation**, not rounding.
   `EffectDebuff.java:10`, `EffectTotalDebuff.java:10`.
2. `p = value / 100.0`; reduction factor `r = max(0.0, 1.0 − p)`. `Effect.java:365-367`.
3. For each effect `e` of the target, in list order (DEBUFF skips effects with the IRREDUCTIBLE
   bit; TOTAL_DEBUFF does not skip anything): `Entity.java:1187-1219`
   1. `e.value = jround(e.value × r)`;
   2. for each non-zero stat `s` of `e` (ascending id): `new = jround(|s| × r) × sign(s)`;
      `delta = new − s`; set `s += delta`; push `delta` to the target's buff stats;
      `Effect.java:369-379`
   3. if `e.value ≤ 0`: remove from its caster's launched list and `removeEffect` (log
      `[303, e.logID]`); else log `[304, e.logID, e.value]` (UPDATE_EFFECT, even if
      unchanged).
   4. ADD_STATE overrides step 1-2: its value becomes 0 (→ removed) iff `jround(r) == 0`, i.e.
      `r < 0.5`; otherwise unchanged (and logged as 304 with the state id). `EffectAddState.java:31-35`
4. Full recompute of buff stats and states. `Entity.java:1202`
5. Log `[306, target, value]` (REDUCE_EFFECTS) — **after** all 303/304 of step 3.
6. Total value = `value` (the percentage).

Poisons, heals over time, aftereffects and damage return are reduced like stat effects.

### 4.16 ANTIDOTE (23) — `EffectAntidote.java:9-15`, `Entity.java:1221-1233`

For each POISON on the target in order (irreducible ones included): remove from its caster's
launched list, `removeEffect` (log `[303, id]`). Then log `[307, target]`. Value 0.

### 4.17 REMOVE_SHACKLES (49) — `EffectRemoveShackles.java:9-14`, `Entity.java:1235-1246`

For each effect on the target in order that is a shackle (17, 18, 19, 24, 47, 48, 65) and is not
IRREDUCTIBLE: remove from caster's launched list, `removeEffect` (log `[303, id]`). Then log
`[308, target]`. Vulnerabilities are not shackles. Value 0.

### 4.18 STEAL_LIFE (61) and STEAL_ABSOLUTE_SHIELD (29)

Both read `previousEffectTotalValue` (sum of the previous parameter's totals, §3.7).
- STEAL_LIFE: if target UNHEALABLE → value 0. Else `value = prev`; if > 0:
  `value = min(value, maxLife − life)`, log `[103, target, value]`, heal. `EffectStealLife.java:12-23`
- STEAL_ABSOLUTE_SHIELD: `value = prev`; buff ABSOLUTE_SHIELD. `EffectStealAbsoluteShield.java:11-15`

No aoe/crit/jet involved.

### 4.19 ADD_STATE (59) — `EffectAddState.java:13-21`

1. `value = trunc(v1)` (the state id); `state = states[value]`; add it to the target's state set.
2. If the state is AMPUTATED: the target's equipped weapon becomes none (no log).
3. Stored (turns ≠ 0, value > 0) with value = state id; never stacks; replaces the previous
   ADD_STATE **from the same item** whatever its state (two ADD_STATE parameters with duration on
   one item: the second evicts the first). The add action's value is the state id.
4. States exist only through stored ADD_STATE effects: a full recompute rebuilds the state set
   from them (§2.1). Engine-made permanent states: turns −1, no item, not stackable,
   IRREDUCTIBLE, caster = target (`Entity.java:1647-1649`).

State consequences inside effects: INVINCIBLE zeroes DAMAGE, LIFE_DAMAGE, NOVA_DAMAGE, POISON
ticks, AFTEREFFECT, SUPERINFECTION, and blocks damage return onto an invincible caster; it does
not block KILL nor the return reflected by an invincible target of DAMAGE. UNHEALABLE blocks HEAL
(instant and tick), RAW_HEAL, STEAL_LIFE, DAMAGE life steal (checked on the caster) and turns
VITALITY into NOVA_VITALITY. STATIC/ROOTED block slides; STATIC blocks permutation (§4.20).

### 4.20 Movement: TELEPORT 10, PERMUTATION 11, ATTRACT 46, PUSH 51, REPEL 53

No movement effect logs an action of its own; the client derives moves from the use action.
Movement can trigger plant awakenings and the target's on-moved passive (§5).

- TELEPORT: handled by the cast loop, once, regardless of targets: move the caster to the target
  cell; if it actually moved, caster on-moved passive (by itself → ignored, `Entity.java:875`).
  `Attack.java:225-228`, `State.java:1357-1371`.
- PERMUTATION: a normal createEffect per filtered target; `apply` swaps caster and target cells
  unless the target is STATIC or either has no cell; then on-moved for the target, then for the
  caster (self-move, ignored). ROOTED does not block it. Value 0. `EffectPermutation.java:8-10`,
  `State.java:1393-1417`.
- ATTRACT / PUSH / REPEL act on **all** area candidates (no target filter; dead or cell-less
  ones skipped), in candidate order, before the (no-op) createEffect pass. `Attack.java:198-223`.
  - PUSH: `cd` = sign of (entity − caster) per axis, `d` = sign of (targetCell − entity). If
    `cd ≠ d` no move. Else step by `d` from the entity towards the target cell, stopping before
    the first unavailable cell or on the target cell. `maps/Map.java:1364-1382`
  - ATTRACT: same with the condition `cd == −d`. `maps/Map.java:1402-1420`
  - REPEL: distance `n = jround(v1 × crit)`; skips the caster; direction = sign of (entity −
    caster); if both 0 no move; step up to `n` cells, stopping before an unavailable cell.
    `Attack.java:216-222`, `maps/Map.java:1389-1400`
  - Slide: STATIC or ROOTED → nothing; if the destination differs, move, then target on-moved
    passive (if mover ≠ itself). `State.java:1373-1391`

### 4.21 SUMMON (14), RESURRECT (15)

The effect classes do nothing. Summoning and resurrection are separate entry points
(`State.java:1423-1491`, `State.java:1493-1543`) that draw the critical and log their own actions.
Effect-relevant facts of resurrection: life/max life are reset (full: life = max life; else
`max = max(10, jround(max × 0.5 × factor))`, `life = max / 2` (int division), factor 1.3 on
critical) `Entity.java:1379-1388`; `[105, caster, target, cell, life, maxLife]` is logged; then
the entity's permanent states and start effects are re-created (add actions). With the chip
whose id is 415, an extra ADD_STATE INVINCIBLE is created on the resurrected entity with
turns −1, IRREDUCTIBLE, item = the chip. `State.java:1536-1538`
**Open:** as written that invincibility never expires (turns −1); verify against real logs.

### 4.22 PROPAGATION (43)

See §3.7 (sets `propagate` for later parameters of the cast) and §6.3 (spreading at end of turn).

---

## 5. Passive (weapon) effects

Passive parameters belong to weapons; every weapon the entity **owns** (not only the equipped
one) is scanned, in weapon order then passive order. Each hook does nothing if the entity is
dead. All created effects have caster = target = the owner, item = the weapon, `aoe = 1`,
`jet = 0`, no critical, the passive's turns and modifiers, `stackable` = its STACKABLE bit
(except KILL_TO_TP, always stackable). `Entity.java:848-976`.

| Passive | Trigger (caller) | Creates | v1 used | tc |
|---|---|---|---|---|
| DAMAGE_TO_ABSOLUTE_SHIELD 34 | direct damage taken (DAMAGE, LIFE_DAMAGE) | RAW_ABSOLUTE_SHIELD | `input × (pv1/100)` | 0 |
| DAMAGE_TO_STRENGTH 35 | same | RAW_BUFF_STRENGTH | same | 0 |
| DAMAGE_TO_RESISTANCE 63 | same | RAW_BUFF_RESISTANCE | same | 0 |
| DAMAGE_TO_VITALITY 66 | same | nothing: max life, see below | same | — |
| NOVA_DAMAGE_TO_MAGIC 36 | erosion/nova taken | RAW_BUFF_MAGIC | `input × (pv1/100)` | 0 |
| POISON_TO_SCIENCE 33 | poison damage taken | RAW_BUFF_SCIENCE | `input × (pv1/100)` | 0 |
| MOVED_TO_MP 50 | moved by someone else | RAW_BUFF_MP | `pv1` | 1 |
| ALLY_KILLED_TO_AGILITY 55 | a non-summon teammate dies | RAW_BUFF_AGILITY | `pv1` | 0 |
| KILL_TO_TP 56 | this entity is credited a kill | RAW_BUFF_TP (v1 = v2 = pv1) | `pv1` | 1 |
| CRITICAL_TO_HEAL 58 | this entity casts a critical | RAW_HEAL, turns 0, not stackable | `pv1`, `pv2`, own jet | 1 |

Notes:
- `input` is an int; `pv1/100` is f64. The resulting f64 goes in as `v1` (not rounded before
  the raw formula rounds it).
- The hooks fire even with input 0 (e.g. a fully shielded hit): the created effect has value 0
  and is not stored, **but** if the passive is not stackable and has turns, the replacement step
  (§3.2) still removes the previous effect from that weapon.
- DAMAGE_TO_VITALITY (new in 3.07, `Entity.java:951-955` and `:711-714`, generator `d5b387c`)
  creates no effect: `gain = jround(input × (pv1/100))`; if `gain > 0`, log the nova vitality
  action with `gain` and add it to the max life. The current life does not change.
- CRITICAL_TO_HEAL: only if `life < maxLife`; then **draws one RNG value** as its jet. It runs
  after the use action is logged and before the cast's own jet is drawn (`State.java:1212-1219`,
  `State.java:1276-1282`, `Entity.java:960-969`).
- On-nova-damage is called with the erosion amount of DAMAGE, LIFE_DAMAGE, POISON,
  AFTEREFFECT, SUPERINFECTION and with the full value of NOVA_DAMAGE; DAMAGE also calls it on the
  caster for the return erosion (LIFE_DAMAGE does not).

---

## 6. Per-turn processing

Turn of entity X (`fight/Fight.java:391-441`): log `[7, X]` → clear plant triggers →
`X.startTurn()` → if alive: AI runs, `X.endTurn()`, log `[8, X, …]` → fight-level end of turn.

### 6.1 Start of X's turn (`Entity.java:999-1046`)

1. Cooldowns of X are decremented (not for awakening plants).
2. Periodic effects **on X**: iterate a snapshot of `X.effects` (effects added during the pass
   are not visited); for each HEAL / POISON / AFTEREFFECT:
   1. run its tick (§4.2, §4.3, §4.4);
   2. if X is now dead, stop the whole start-of-turn processing (death already purged
      everything);
   3. if its turns ≠ −1: `turns −= 1`; if now ≤ 0, remove it from its caster's launched list and
      `removeEffect` (log `[303, id]`). No action when it only decrements (the client counts
      ticks itself; log format version 1, `action/Actions.java:24`).
3. Non-periodic effects **launched by X** (wherever they are): iterate `X.launchedEffects` in
   order; skip periodic ones; if turns ≠ −1, `turns −= 1`; if turns == 0, `target.removeEffect`
   (log `[303, id]`, recompute the target's buff stats) and drop it from the launched list.

So a periodic effect with N turns acts N times, at its target's turn starts, whoever cast it; a
non-periodic effect with N turns is removed at the N-th start of its caster's turn after it was
cast. An AFTEREFFECT also hits once at cast time.

**Open:** an effect that was removed from `X.effects` earlier in the same pass is still in the
snapshot and would still tick; no known path triggers this.

### 6.2 Effects that change other effects

- UPDATE_EFFECT `[304, id, value]`: only from DEBUFF / TOTAL_DEBUFF (§4.15).
- UPDATE_EFFECT_TURNS `[309, id, turns]`: only from SUPERINFECTION (§4.3b).
- REDUCE_EFFECTS `[306, target, percent]`: DEBUFF / TOTAL_DEBUFF.
- REMOVE_POISONS `[307, target]`: ANTIDOTE. REMOVE_SHACKLES `[308, target]`.

### 6.3 End of X's turn: propagation (`Entity.java:1049-1074`)

After resetting X's used TP/MP and per-turn counters, for each effect on X (list order) with
`propagate > 0`:
1. `prop` = the item's **first** parameter (the PROPAGATION one), `orig` = its **second**.
2. Draw one RNG value `jet` (even if nobody is in range).
3. For every entity E ≠ X, alive, with manhattan distance to X ≤ `propagate`, in fight-id
   iteration order (the generator iterates a hash map keyed by fight id; with contiguous small
   ids this is ascending id): if `prop` has NOT_REPLACEABLE and E holds any effect of this item,
   skip; else `createEffect(type = effect's type, turns = orig.turns, aoe = 1.0, v1 = orig.v1,
   v2 = orig.v2, critical = effect.critical, target = E, caster = effect.caster, item, jet,
   stackable = prop's STACKABLE bit, previous = 0, tc = 0, propagate = effect.propagate,
   modifiers = effect.modifiers)`.
4. No team filter: allies of the original caster are infected too. `tc = 0` zeroes any formula
   using `tc` (damage, heal, raw heal, debuff, raw MP/TP); poison is unaffected.
5. The propagated copy carries `propagate`, so it spreads again at the end of E's turn.

**Open:** if a propagated effect kills E and E's death removes effects from X's list (E launched
them), the Java iteration would fail; reproduce only the normal path.
**Open:** hash-map order for non-contiguous ids (after a summon entry is force-removed) can
differ from ascending order; see `state/State.java:666-675`.

### 6.4 Fight-level hooks creating effects

- Battle royale, each new turn: every alive entity gets RAW_BUFF_POWER v1 = 2, turns −1, no item,
  stackable, IRREDUCTIBLE, caster = itself (merges into the existing one → `[14 …]`).
  `State.java:1126-1128`, `State.java:1147-1153`
- Battle royale kill: killer gets RAW_BUFF_POWER `10` (or `2` for a summon victim) plus
  `trunc(victimPower.value / 2)` where victimPower is the victim's item-less RAW_BUFF_POWER.
  `State.java:857-864`
- Chest kill: killer gets RAW_BUFF_POWER 10 / 50 / 100 (level 100 / 200 / other).
  `State.java:875-876`
- Colossus: MULTIPLY_STATS on team 1 every 5 turns (turn % 5 == 1) and on new summons.
  `State.java:1130-1137`, `State.java:1477-1479`
- Start effects of an entity (type, v1 pairs): turns −1, no item, stackable, IRREDUCTIBLE, self
  cast. `State.java:808-812`

---

## 7. Damage pipeline, life and death

### 7.1 `removeLife(pv, erosion, attacker, kind)` — `Entity.java:820-846`

1. If already dead (life ≤ 0): do nothing.
2. Clamp `pv` and `erosion` to ≥ 0; clamp `pv` to current life.
3. `life −= pv`; `maxLife −= erosion`; if `maxLife < 1` then `maxLife = 1`.
4. If `life ≤ 0`: death (§7.3) with killer = `attacker`.

`addLife(healer, pv)`: clamp to `[0, maxLife − life]`, add (`Entity.java:978-986`).
`addTotalLife(v)`: `maxLife += v` with no clamp (`Entity.java:699-707`).

### 7.2 Order of a hit (summary)

For DAMAGE: raw → return% on raw (target ≠ caster) → relative + absolute shields together
(`d − (d × rel% + abs)`) → floor 0 → INVINCIBLE → round → clamp to life → life steal on the
clamped value → erosion on the clamped value → log 101 → life/maxLife → target passives →
caster heal 103 → return 108 → caster passives. Resistance and wisdom are not read on the
target: resistance only scales shields cast by its owner, wisdom only heals/life steal of its
owner.

Erosion rates (fraction of the damage actually dealt that is removed from max life):

| Source | Normal | Critical |
|---|---|---|
| DAMAGE, LIFE_DAMAGE, AFTEREFFECT, their damage return | 0.05 | 0.15 |
| POISON ticks, SUPERINFECTION | 0.10 | 0.20 |
| NOVA_DAMAGE | 100 % of value (it is pure erosion) | same |
| KILL | 0 | 0 |

### 7.3 Death (`State.java:846-891`, `Entity.java:1084-1111`)

1. Remove the entity from the play order and from the map (its cell becomes empty).
2. Log `[5, dead, killer]` — the killer element is omitted when there is no killer.
   `action/ActionEntityDie.java:21-24`
3. Battle royale / chest rewards for the killer (§6.4; add/stack actions).
4. If the dead entity is not a summon: every other alive teammate runs its ally-killed passive.
5. The killer (if any and alive) runs its kill passive.
6. Then the purge: every effect the dead entity **launched** is removed from its target with a
   log `[303, id]` (launched-list order); then every effect **on** the dead entity is removed
   silently (no 303; the client clears them) and dropped from its caster's launched list; full
   recompute (states cleared).
7. Each alive summon of the dead entity dies: step 1-6 recursively with **no killer**.

Killer credit by damage kind: DIRECT / LIFE / AFTEREFFECT / POISON / KILL → the effect's caster;
RETURN → the entity that reflected (the original target); summoner-death cascade → none.

---

## 8. Numeric semantics

1. `jround(x)`: Java `Math.round(double)`: nearest integer, exact halves go **up** (toward +∞):
   `jround(2.5) = 3`, `jround(−2.5) = −2`, `jround(0.49999999999999994) = 0`. Rust's
   `f64::round` differs for negative halves; implement as `floor(x)` then `+1` if
   `x − floor(x) ≥ 0.5`. The long result is narrowed to int.
2. `trunc(x)`: Java `(int)` on f64: toward zero, NaN → 0, saturates at the int range. Used by
   DEBUFF / TOTAL_DEBUFF value, PROPAGATION distance, ADD_STATE id, MULTIPLY_STATS factor and the
   BR kill bonus.
3. Stat divisions are always f64 (`stat / 100.0` or `(double) stat / 100`); there is no integer
   division in any effect formula. `max(0, stat)` clamps are on the int before conversion.
4. In life steal, `value × wisdom` is an int multiplication before the f64 division.
5. Reduction of stats: `round(|s| × r)` is a long multiplied by `signum(s)` evaluated as f32
   (Java picks `Math.signum(float)` for an int argument), then truncated to int; exact for
   |s| < 2^24.
6. `aoe` is f64 (`1 − 0.2 × dist`); `0.2 × dist` is not exact, so e.g. `aoe` at distance 3 is
   `0.3999999999999999`, not 0.4.
7. Values are int everywhere else; an effect's stored `value` is int.

---

## 9. RNG draws

Generator (`state/State.java:106-133`): a 64-bit LCG, `n = n × 1103515245 + 12345` (wrapping
i64), `r = (n / 65536) % 32768 + 32768` with Java truncating division and sign-keeping remainder,
`double = r / 65536`.

Draws related to effects, in order of a cast (`State.java:1212-1219`, `State.java:1276-1282`):
1. critical: `draw < agility / 1000.0` (caster's current agility) — `State.java:1545-1547`;
2. log the use action;
3. if critical: CRITICAL_TO_HEAL passives of the caster, one draw each when the caster is
   not at full life;
4. the cast's `jet` (one draw, shared by every parameter and every target of the cast) —
   `Attack.java:185`.

Plus one draw per propagating effect at the end of its holder's turn (§6.3). No effect `apply`
or tick draws on its own. KILL_TO_TP and other passives use jet 0.

---

## 10. Open points and oddities (summary)

- AFTEREFFECT damage is logged with code **110** (same as poison); 111 is never emitted.
  `attack/DamageType.java:9`
- KILL logs `[11, target, target]`; the caster id is lost. `action/ActionKill.java:13`
- HEAL on an UNHEALABLE target returns its computed amount as effect total value (feeds a
  following STEAL_LIFE / STEAL_ABSOLUTE_SHIELD), while RAW_HEAL and STEAL_LIFE return 0.
- DAMAGE computes damage return before invincibility (an invincible target still reflects);
  LIFE_DAMAGE computes it after.
- NOVA_VITALITY has no `max(0, …)` and can lower max life without the floor of 1.
- Buffs, heals and shields with turns = 0 leave transient deltas until the next recompute (§2.1).
- Effects created by a caster who died earlier in the same cast are never expired (§3.7).
- Awakening (chip 415) invincibility has turns −1 (§4.21).
- Propagation edge cases: iteration order of the entity hash map, and deaths during the
  propagation loop (§6.3).
