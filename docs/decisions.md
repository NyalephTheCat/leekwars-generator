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

