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
