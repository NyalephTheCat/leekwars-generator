# Step API: actions as values, for search and learning

Search AIs (beam search, Monte-Carlo search, expectimax) and learning need what a
`Controller` hides: the list of what an entity may do now, a way to play one choice and look
at the result, cheap copies of the fight to try alternatives on, and a way to run other
entities' turns in between. `leekwars_engine::step` provides them on the plain `Fight` (WASM-
clean, no new dependency). Decision G-014.

## Types

```rust
pub enum Action {
    Move { path: Path },                               // cells after the start
    SetWeapon { weapon: i32 },                         // owned weapon, 1 TP
    UseWeapon { cell: CellId },                        // held weapon
    UseChip { chip: i32, cell: CellId },               // owned chip; a summon chip summons
    Resurrect { chip: i32, target: EntityId, cell: CellId },
    EndTurn,
}
pub type Path = SmallVec<[CellId; 8]>;
pub enum Applied { Done, Critical, TurnEnded, Refused(i32) }
pub struct Legal { pub moves: bool, pub prune_casts: bool }   // Legal::ALL, Legal::PRUNED
```

| Method | What |
|---|---|
| `fight.legal_actions(entity, &mut out)` | every legal action now, in a fixed order |
| `fight.legal_actions_with(entity, Legal::PRUNED, &mut out)` | without the casts that change nothing |
| `fight.apply(entity, &action, ctl)` | plays it through the action functions |
| `fight.advance(others, stop)` | runs turns until `stop` accepts the entity starting its turn |
| `fight.snapshot()` / `dst.copy_from(&fight)` | copies without the log (logging off), the second reusing `dst`'s buffers |
| `fight.stepped_entity()`, `fight.turn_in_progress()` | whose turn the step API waits on; whose AI turn is in progress |

`apply` calls the very functions a controller calls (`move_entity`, `set_weapon`,
`use_weapon`, `use_chip`, `resurrect`), so rules, random draws and the log are those of a
controller playing the same choices. It adds the checks the fight functions make before
reaching the engine (owned weapon or chip, no weapon use on one's own cell) and validates
walks (each cell next to the previous one, walkable, free, within the MP left), which the
engine function trusts its caller on.

## Legal actions

Legal means the action function would act. Order:

1. `SetWeapon` for each owned weapon other than the held one, in equipment order;
2. `UseWeapon` on each target cell, by increasing cell number;
3. per owned chip, in equipment order: `UseChip` by target cell (summon chips: available
   cells), or for a resurrection chip `Resurrect` by dead entity (fid order) then cell;
4. `Move` to each cell reachable with the MP left, by increasing cell number;
5. `EndTurn`.

Candidate cells are those within the item's maximum range (a diamond around the caster),
then range, launch type and line of sight are checked exactly as the action functions do
(`geometry::can_target`, walkable target, teleport needs a free cell, dense states, cooldowns,
uses per turn, TP, summon limit, sterile, amputated…). The list is empty when the entity cannot
act (not its turn, dead): during its turn a dead entity has only `EndTurn`.

What is left out, on purpose (each one only spends TP or ends in a state another listed
action reaches):

- changing to the held weapon (1 TP, nothing else);
- using a resurrection chip as a plain chip (it does nothing);
- `say`, `show`, `lama` (TP and log only);
- walks other than one shortest path per destination: breadth first from the entity, the
  neighbours in the path-search order (south, west, north, east). Two walks to the same cell
  end in the same state, except for which awakening-plant zones they cross; longer walks to a
  cell only spend more MP.

`Legal::PRUNED` also drops weapon and chip uses whose area holds no living entity (unless the
item teleports or has an effect on its caster), and, for areas that do not depend on the
target cell (all enemies, all allies), keeps only the first target cell.

## Turns: two drivers

- **Loop** (`Fight::run(controller)`): the turn loop calls `Controller::play_turn`; the
  controller may play through `apply` (`EndTurn` then does nothing: the loop ends the turn when
  the controller returns).
- **Step** (`Fight::advance(others, stop)`): the loop runs turn starts (effects, cooldowns) and
  plays the turns of entities `stop` declines with `others` (an opponent model); it returns the
  first entity `stop` accepts, its turn in progress. `apply` plays its actions, `EndTurn` ends
  the turn (end-of-turn effects, next entity, new round), then `advance` again. `None` once the
  fight is over or the turn limit is reached. `Fight::run` on a stepped fight first hands the
  turn in progress to its controller, then runs to the end.

The two mix: a controller given the real fight in `play_turn` may take a `snapshot()`, step it
across any number of turns — its own, the opponents' (`advance` with an opponent model) —
then play its choice on the real fight with `apply`. A snapshot taken during a turn can be
stepped: `EndTurn` on it ends that turn. Searches should give their copies their own random
draws (`sim.rng = FightRng::new(…)`): the real generator's next draws are the coming critical
hits and damage rolls.

## Equivalence

`crates/leekwars-engine/tests/step.rs`:

- the benchmark AI playing through the action functions, through `apply` inside `run`, and
  through the step driver (`advance` + `apply`) gives identical fight logs and random states
  (100 seeds);
- a random player over the legal actions (every kind exercised: walks, weapon changes and
  uses, chips, summons, resurrections, teleports, permutations), once through `apply` and once
  calling the action functions directly, gives identical logs; every legal action is accepted
  (solo and farmer fights, 30 seeds each);
- a snapshot (and a `copy_from` into a reused state) of a fight in progress plays on exactly
  like the original;
- a controller that searches on snapshots — stepping across the opponent's turn — before
  playing leaves the fight identical to one that does not search.

The replay of the whole corpus stays exact (2,696 fights) and the benchmark is unchanged: the
turn loop only gained the split of `play_entity_turn` into its start and end.

## Costs

`leekwars-gen step --fights 2000` (benchmark fights, one core; see `performance.md`):

| Operation | Cost |
|---|---|
| `snapshot()` (allocates) | 0.56 µs |
| `copy_from` into a reused state | 0.12 µs |
| `legal_actions`, all (323 actions on average) | 11.9 µs |
| `legal_actions_with(PRUNED)` (58 actions) | 12.7 µs |
| `apply` of a pruned action on a copy | 0.05 µs |

The state is plain data: fixed-size map arrays, entities with a few small vectors, an effect
store; `copy_from` copies them into the destination's buffers (`Clone::clone_from` of
entities, teams and the order reuses their vectors) and leaves the log out. Legal action
generation is dominated by range and line-of-sight checks of each item over its range
diamond.
