# Replay

`leekwars-replay` checks the engine against real fight records (`fight/get`): the record gives
the seed, the entities (stats, equipment, start cells) and every action; the engine must make
the same random draws and reach the same results.

## Current checks

1. `check_setup`: map obstacles, every start cell, map theme and start order, from the seed.
2. `replay`: the whole fight. The engine plays every turn; a controller feeds it each logged
   decision of the entity whose AI runs (moves, weapon and chip uses, weapon changes,
   resurrections, `say`/`show`/`lama`, AI errors), including plants woken mid-move; every
   action the engine logs is compared with the record and the first difference is reported
   with its context.

### Full replay (2026-12-08)

| Fight type | Exact replays |
|---|---|
| solo | 1,669 / 1,671 |
| farmer | 489 / 489 |
| team | 523 / 524 |
| battle royale | 3 / 3 |
| war | 1 / 1 |
| chest hunt | 2 / 2 |
| colossus | 2 / 2 |
| boss (fixed maps) | not supported yet |

Two things only the log can resolve are handled by the replay, not the engine:

- **Start order redrawn to the same order**: when the plain variant diverges and the redrawn
  variant gives the same order, the redrawn one is tried (decision G-002).
- **`say()` censorship**: production replaces each forbidden word by one random symbol
  (`* & @ # !`, one `int(0, 4)` draw per UTF-16 unit). The original text is unknown, so a
  symbol run counts as censored when it is not glued to a letter, is at least 3 long, and the
  current generator reproduces it exactly; the draws are then consumed (decision G-003).

| Corpus (2,696 fights) | Result |
|---|---|
| random maps, start order drawn once | 2,632 ✅ |
| random maps, start order redrawn (`beforeFight()` frequency change) | 60 ✅ |
| fixed maps (boss) | 4, not supported yet |

The log only shows frequencies after `beforeFight()`, so a redrawn order cannot be told apart
in advance: the replay tries the plain draw, then the redrawn one.

## Running

- Public fixtures (one anonymised fight per fight type, fully replayed except the boss fight):
  `cargo test -p leekwars-replay`. Their game data, `tests/fixtures/game-data.json`, keeps
  only the weapon, chip and summon tables of the 2026-12-06 snapshot (other tables empty).
- Whole private corpus: `LEEKWARS_PRIVATE=… just test-private`.
