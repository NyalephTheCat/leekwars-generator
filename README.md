# leekwars-generator

Fast fight engine for an **unofficial** Rust toolkit around [Leek Wars](https://leekwars.com),
bit-exact with the official generator where it matters. Part of the multi-repo project
described in [leekwars-dev](https://github.com/NyalephTheCat/leekwars-dev).

| Crate | What it does | WASM |
|---|---|---|
| [`leekwars-engine`](crates/leekwars-engine) | Fight RNG, map geometry, map generation and placement, start order (more to come: turns, moves, weapons, chips, effects, summons) | yes |
| [`leekwars-replay`](crates/leekwars-replay) | Replays real fight records through the engine and reports the first divergence | — |

**Status (P1, step 1):** from the seed alone, the engine regenerates the obstacles, every
start cell, the map theme and the start order of **all 2,692 random-map fights** of our corpus
(solo, farmer, team, battle royale, war, chest hunt, colossus). Fixed maps (bosses) come later.

```sh
just check          # fmt, clippy, tests, wasm32 build, docs, deny
just test-private   # replay over the private corpus ($LEEKWARS_PRIVATE)
```

Design notes: [`docs/`](docs/introduction.md) (`mdbook serve`).

## Licence

Dual-licensed under either of [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your
option. Written from the game's rules and observed behaviour; not affiliated with Leek Wars.
