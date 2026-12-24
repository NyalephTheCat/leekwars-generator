# Controllers: the fight-function catalogue and LeekScript AIs

Two crates sit between the engine and the AIs (design: `leekwars-dev`
`docs/design/host-interface.md` §2):

| Crate | What | Depends on | WASM |
|---|---|---|---|
| `leekwars-controller` | the **fight-function catalogue**: the 218 functions: the 214 the official generator registered before 3.07 and the 4 of capture the flag (214 listed on the site, plus `lama`, `getCurrentCooldown`, `getFarestEnemy`, `getFarestAlly`) as data (`catalogue`), the 464 fight constants, their export as a `leekscript-host` manifest (`manifest`), and the functions themselves as typed Rust over a running `Fight` (`api`), with the searches they need (`search`) | engine, `leekscript-host` (plain data) | yes |
| `leekwars-ls` | the **LeekScript controller**: compiles each distinct AI once per fight, runs the AIs with `leekscript-vm` — lifecycle, budgets, errors, logs, registers, messages, summons, plant awakenings, hooks (`docs/rules/ai.md`) | controller, `leekscript-vm` | not checked |

## How a call flows

```text
engine turn loop ── Controller::play_turn(fight, entity) ──▶ leekwars-ls
   leekwars-ls takes the entity's Ai out of its slot (or its summoner's for a summon),
   Ai::run_turn(host = LsHost { fight, state }, budget)
      LeekScript code calls getCellToUseChip(…)  ── HostFunctions::call(id, args, vm) ──▶
         LsHost: farmer-log entries written so far get the current action index;
         converts the arguments (fight functions §2.1), then
         leekwars_controller::api::Api { fight, info, actor }.cell_to_use(…, env)
            env = Bridge { state, vm }: Meter (C(n)/U(n) charges on the running AI's counter,
            console warnings with the LeekScript trace) + engine Controller (plant awakenings)
         converts the result back to a LeekScript value (legacy arrays in v1–3)
   the turn's outcome: logs, fatal error → [1002, fid] + farmer-log entries (U(10 000) each),
   heard says and message box emptied, [turn, fid, operations] recorded
```

- **Where AIs live**: `leekwars-ls` keeps one `leekscript_vm::Ai` per starting entity with an AI,
  in its own state, *outside* the host object a running AI receives; the running AI is taken
  out of its slot for its run. A summon has no instance: its closure runs on its summoner's
  `Ai` with "self" switched (`Ai::call`, counter continued). A plant woken during one of its
  own summoner's actions runs through the running AI's `HostVm::call`; one woken by somebody
  else's action takes its summoner's `Ai` out of its slot. Both save the counter, reset it,
  and bill `saved + spent` unchecked afterwards.
- **Native controllers** use `leekwars_controller::api` directly with any `Meter` (for
  instance `FreeMeter`) and the engine `Controller` they implement, or the engine's step API
  (`step.md`). `leekwars_ls::run_fight_with_natives` plays some entities of a LeekScript fight
  with native AIs (`NativeAis`: which starting entities, their turns and plants; their summons
  follow them), each run recorded in `turn_ops` with the cost the native AI reports (G-015).
- **Operation profiles**: `leekwars_ls::run_fight_profiled` (`Prepared::play_profiled`,
  `leekwars_batch::run_one_profiled`) plays the same fight with the AIs of chosen starting
  entities profiled by `leekscript-vm` (leekscript-rs `docs/profiling.md`): they run in the
  interpreter whatever the mode, and every run of their AI object (own turns, summons' turns,
  plant awakenings outside their own runs, hooks) is attributed to the LeekScript functions and
  lines that spent it. An `AiProfile` per entity holds the fight's merged profile (functions,
  lines) and each run's function totals (`RunProfile`: turn, kind, entity played, operations).
  A plant woken during its summoner's own run is part of that run. The fight, its logs and
  `turn_ops` are the same as without profiling; an own turn's profiled operations are its
  `turn_ops` entry less the farmer-log charges of a fatal error, billed after the run.
- **Console lines**: `debug`, `debugW`, `debugE`, `debugC` are taken over by the controller
  (extra manifest entries, same costs as the library's) so that their lines carry the source
  file and line, as the reference's farmer log does.

## Grading against the Java oracle

`cargo xtask oracle compare <scenarios.jsonl>` runs every scenario through the official
generator (responses cached under `oracle/build/cache`, keyed by scenario text and upstream
build) and through the engine with `leekwars-ls`, and compares: the fight log action by
action, every AI run's operations `[turn, fid, ops]`, the AI logs entry by entry (types,
texts, traces, codes, parameters, action indexes), the registers saved and the winner. It
prints pass rates per set and the first-divergence categories, and writes every divergence
with context (`--mismatches`).

Scenario sets (`cargo xtask oracle scenarios <set> --output …`):

| Set | Content |
|---|---|
| `probes` | one AI per fight function calling every overload with a spread of arguments (valid, invalid, `null`, out of range, every entity), logging each result with the operation counter; farmer and battle-royale fights |
| `behaviour` | the validation AIs of `oracle validate` (shooter, chip caster, chatty, looper, broken, empty) |
| `verdant` | the public AI verdant against itself with realistic leeks (characteristics and equipment of real fights), solo/farmer/team/battle royale, many seeds |
| `private` | the private AI (`LEEKWARS_PRIVATE_AI` = its folder, entry `main.ls`); never copied into the repository |

Our side runs the AIs with the interpreter by default; `--jit` runs them with the Cranelift
JIT, `--plugin` from native plugins compiled ahead of time (`leekscript-aot`): each distinct AI
of the set is compiled once into the plugin cache (`target/ai-plugins`, or `--plugin-cache`),
and the fights load it (`leekwars_ls::compile_plugin`, `run_fight_with_plugins`; native only).
`cargo xtask oracle bench <scenarios.jsonl>` times the three modes on one thread (AI load
times, fights per second; no oracle).

Results: see the decision log (G-009 to G-012) and the status in the README.

## Batches (`leekwars-batch`)

Many fights at once (the lab's matches, training data): `leekwars_batch::Batch` owns a pool of
worker threads that live as long as it does, so what the engine and the controller keep per
thread — the path-search scratch, the JIT's compiled programs, the loaded plugins — is built once
per worker and reused by every later fight and batch. `Batch::run` plays `Scenario`s and returns,
in input order, a compact `FightSummary` per fight (winner, turns, per-entity life, operations,
AI runs, most expensive run, summons' operations, system errors, wall time) instead of the whole
record; `Batch::map` runs any job on the same pool; `Batch::compile_plugins` builds the plugins
of several AIs in parallel into a cache folder (reused when present). A `Control` carries a
progress callback (called from the workers after each fight) and a `Cancel` token (fights not
started are skipped; running ones finish). A fight that panics or a scenario that does not
prepare fails alone (`Outcome::Failed`).

Fights depend only on their scenario and every AI mode gives the same results, so a batch gives
the same summaries on 1 or 64 threads (tested in `crates/leekwars-batch/tests`); only the wall
time varies. Native only (threads, JIT, plugins).
