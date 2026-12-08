# Decisions

Local decisions of this repo. Project-wide decisions:
[leekwars-dev decisions log](https://nyalephthecat.github.io/leekwars-dev/decisions.html).

## G-001 — Fixed-size map state for the standard map · 2026-12-08

Fights always use the 18 × 18 map (613 cells), so per-fight map state is fixed-size arrays
(walkability, obstacles, occupants, components): no allocation, clone by copy. The geometry
(coordinates, neighbours) is computed once and shared.

## G-002 — Replay tries both start-order variants · 2026-12-08

The log cannot say whether a `beforeFight()` hook changed a frequency, so the replay accepts
the plain order or the redrawn one (one discarded draw per team first) and reports which.

## G-003 — Censorship draws inferred from the censored text · 2026-12-08

Production `say()` censors forbidden words with random symbols drawn from the fight RNG, and
the word list is the server's. The replay infers censored runs from the logged text (run of
`* & @ # !` symbols not glued to a letter, at least 3 long, reproduced exactly by the current
generator). The engine's own `say()` censors with a host-supplied list (empty by default).
Measured: without inference ~30 fights diverge after a censored `say`; with it, none.

## G-004 — The controller is passed to the actions that can wake plants · 2026-12-08

Awakening plants run their AI synchronously in the middle of a walk, a slide, a teleport or a
summon. Actions that can move entities take `&mut dyn Controller` and call
`Controller::awaken`; a permutation inside an effect defers its triggers to right after that
effect, which keeps the generator's order. Walks are logged in pieces cut at zone entries.

## G-005 — The replay supplies host data from the log · 2026-12-08

Fight records omit data the server gives the generator: mob, turret and chest equipment, the
max life of entities dead at start, chest loot. The replay derives them from the log (weapon
effects an entity casts on itself and the weapons it equips; the `RESURRECT` action's max life;
`OPEN_CHEST`). The engine takes them as ordinary fight inputs (`EntitySpec`). On fixed maps,
chests have no start cell: the generator draws one, and so does the engine.

## G-006 — Fixed maps · 2026-12-08

Boss arenas: obstacles by obstacle id, each id with a size (1 cell, 2 × 2, 3 × 3, or two
special shapes) from a fixed table; entities start on their own cells; the obstacle count and
the theme are still drawn so later draws stay aligned, and the map's own theme wins (unless
the context imposes one). The graal mob's ally area skips crystals.

## G-007 — Fast profile: same rules, no log, for now · 2026-12-08

The `Exact`/`Fast` split (project decision D-007) starts as a runtime switch: `Fight::log_enabled`.
With the log off the engine runs the very same rules and random draws, so the fast mode is exact
by construction; it already reaches 2× the C port on all threads. A type-level profile and
genuine shortcuts (with statistical equivalence tests) come only if profiling shows they pay.

## G-008 — Java oracle deferred to the LeekScript phase · 2026-12-08

The replay of 2,696 real fights already checks the random generator, Java numerics and every
rule exercised by real fights. The official generator only runs LeekScript AIs, so a
scenario-level oracle comparison needs our LeekScript engine: the fetch-and-patch Java oracle
is built with it (P2), not before.

