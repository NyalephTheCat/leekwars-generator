# leekwars-generator

Fast fight engine for an **unofficial** Rust toolkit around [Leek Wars](https://leekwars.com),
bit-exact with the official generator where it matters. Part of the multi-repo project
described in [leekwars-dev](https://github.com/NyalephTheCat/leekwars-dev).

| Crate | What it does | WASM |
|---|---|---|
| [`leekwars-engine`](crates/leekwars-engine) | The fight engine: RNG, map generation, geometry (ranges, line of sight, areas, paths), entities, every effect type, turns, summons, plants, resurrection, every fight type; the step API for search (legal actions, apply, advance, snapshots) | yes |
| [`leekwars-replay`](crates/leekwars-replay) | Replays real fight records through the engine and reports the first divergence | — |
| [`leekwars-batch`](crates/leekwars-batch) | Parallel batches of scenario fights: persistent worker pool (per-thread JIT and plugin caches), results deterministic by scenario and seed on any thread count, progress, cancellation, parallel plugin builds | — |
| `leekwars-gen` | CLI: throughput benchmark (`bench`), step API costs (`step`) | — |
| [`leekwars-scenario`](crates/leekwars-scenario) | Fight scenarios in JSON (teams, builds, LeekScript AIs) played by the engine and answered with the fight record, replay checks: the layer the bindings wrap | yes |
| [`leekwars-capi`](crates/leekwars-capi) | C ABI: catalog handle, JSON in and out, cbindgen header ([bindings](docs/bindings.md)) | — |
| [`leekwars-py`](crates/leekwars-py) | Python module `leekwars` (PyO3, maturin): fights with the GIL released, parallel batches, snapshots | — |
| [`leekwars-wasm`](crates/leekwars-wasm) | wasm-bindgen package for browsers and Node | yes |

**Status (P1, step 2):** fed the AI decisions of real fights, the engine reproduces their
action logs exactly — every random draw, critical hit, damage, effect, death, summon and plant
awakening — for **all 2,696 fights** of our corpus, every fight type (solo, farmer, team,
battle royale, boss, war, chest hunt, colossus). Throughput: **51.8k fights/s on one core and
355k on 12 threads**, 1.95× and 2.24× the C port on the same machine
([performance](docs/performance.md)).

**LeekScript AIs (P2):** graded against the Java oracle of the official generator with
`cargo xtask oracle compare` ([controllers](docs/controller.md)): the public AI verdant, the
validation AIs, a private AI and per-function probes of every fight function play fights identical
to the reference — fight log, operations of every AI run, AI logs (texts, traces, positions),
registers, winner.

```sh
just check          # fmt, clippy, tests, wasm32 build, docs, deny
just test-private   # replay over the private corpus ($LEEKWARS_PRIVATE)
```

Design notes: [`docs/`](docs/introduction.md) (`mdbook serve`).

## Licence

Dual-licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your
option. Written from the game's rules and observed behaviour; not affiliated with Leek Wars.
