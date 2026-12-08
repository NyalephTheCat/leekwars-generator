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
| 2 | Entities and turns, moves, weapons, chips, damage and effects | solo fights, action by action |
| 3 | Summons, deaths, end of fight | solo fights to the end |
| 4 | Farmer, team, battle royale | those fights to the end |
| 5 | Boss (fixed maps, mobs), war, chest hunt, colossus | those fights to the end |
| 6 | Java oracle, Fast profile, benchmarks | scenarios, throughput |
