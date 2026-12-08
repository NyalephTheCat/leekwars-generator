# leekwars-generator

The fight engine. Goals (project decisions D-007, D-009, D-029 to D-031 in
[leekwars-dev](https://nyalephthecat.github.io/leekwars-dev/decisions.html)):

- **Exact** where it matters: same seed and same decisions give the same fight as the official
  generator, checked by replaying real fight records.
- **Fast**: at least twice the throughput of the C port; a `Fast` profile for training.
- **All eight fight types** before LeekScript AIs come in.
- **Plain data**: the fight state is a set of plain structs (fixed-size arrays), so a clone is
  a memory copy — cheap for search.
- **WASM-clean** engine (the viewer replays and branches fights in the browser).

Built as a vertical slice: solo first, exact end to end, then the other fight types.

| Step | Content | Checked by |
|---|---|---|
| 1 ✅ | RNG, grid, map generation and placement, start order | setup of 2,692 / 2,692 random-map fights |
| 2 ✅ | Entities, turns, moves, weapons, chips, every effect type, summons, plants, deaths, resurrection, end of fight, every fight type incl. fixed maps | **2,696 / 2,696 fights replayed action by action** |
| 3 ✅ | Benchmarks, fast mode (no log), optimisation | 51.8k fights/s on one core (1.95× the C port), 355k on 12 threads (2.24×) |
| — | Java oracle (with the LeekScript engine, G-008) | scenarios |
| 4 | AI interface for native controllers, LeekScript binding (with the toolchain) | — |

The rules the engine implements are specified in [`docs/rules/`](https://github.com/NyalephTheCat/leekwars-generator/tree/main/docs/rules) (attacks, effects, turns), written clean-room from the official generator's behaviour with source citations.
