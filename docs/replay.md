# Replay

`leekwars-replay` checks the engine against real fight records (`fight/get`): the record gives
the seed, the entities (stats, equipment, start cells) and every action; the engine must make
the same random draws and reach the same results.

## Current checks

`check_setup`: map obstacles, every start cell, map theme and start order, from the seed.

| Corpus (2,696 fights) | Result |
|---|---|
| random maps, start order drawn once | 2,632 ✅ |
| random maps, start order redrawn (`beforeFight()` frequency change) | 60 ✅ |
| fixed maps (boss) | 4, not supported yet |

The log only shows frequencies after `beforeFight()`, so a redrawn order cannot be told apart
in advance: the replay tries the plain draw, then the redrawn one.

## Running

- Public fixtures (one anonymised fight per fight type): `cargo test -p leekwars-replay`.
- Whole private corpus: `LEEKWARS_PRIVATE=… just test-private`.
