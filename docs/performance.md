# Performance

## Benchmark

`leekwars-gen bench` runs the throughput scenario used to compare engines: solo 1v1, two
identical level-301 leeks (magnum + destroyer, flame, spark, cure, helmet), a random map from
the seed, and a simple native AI on both sides (equip the magnum, shield, heal below half life,
then weapon, flame, spark, and one move toward the nearest enemy per turn). The same scenario
and AI exist for the C port (`leekwars-generator-c`), so the work per fight is comparable;
sanity statistics agree (6.56 turns per fight here, 6.59 for the C port whose A\* tie-breaking
differs from the official generator).

```sh
RUSTFLAGS="-C target-cpu=native" cargo build --release -p leekwars-gen
taskset -c 0 target/release/leekwars-gen bench --fights 20000            # one core
target/release/leekwars-gen bench --fights 1200000 --threads 12          # all threads
target/release/leekwars-gen bench --log ...                              # with the action log
```

## Results (2026-12-08, Ryzen AI 5 340, CPU 0 = Zen 5 core)

| Engine | One core | 12 threads / processes |
|---|---|---|
| C port `cada39dc`, gcc `-O3 -march=native -flto` (rebuilt and run the same day) | 26.6k fights/s | 158.5k |
| leekwars-engine, no log | **51.8k (1.95×)** | **355k (2.24×)** |

Target D-015: 2× the C port. Met on all threads; one core is at 1.95×.

## What mattered

Measured with `dhat` (heap profiling, `--features dhat-heap`) and phase timers, without a
sampling profiler (`perf` is not available on the measuring machine):

| Change | Effect |
|---|---|
| The fight borrows the item catalog (`Fight<'c>`) instead of cloning items on every use attempt | no allocation per use |
| Connectivity check by targeted flood fill instead of numbering every component | setup 12 → 4.6 µs |
| Precomputed neighbour table (grid), used by the flood fill and A\* | setup 4.6 → 2.9 µs; A\* −25 % |
| A\* state in a reused per-thread buffer with generation stamps (no clearing) | A\* −25 % |
| Small-vector buffers for area cells, attack targets, turn snapshots; cached area masks; no plant checks in fights without plants | 427 → 56 allocations per fight |

The exact replay of the whole corpus is re-run after every optimisation: behaviour and random
draws are unchanged.

## Step API

`leekwars-gen step --fights 2000` plays the benchmark fights through the step API and times,
at every turn start: a snapshot (0.56 µs), a copy into a reused state (0.12 µs), the legal
actions (11.9 µs for 323 actions; 12.7 µs for the 58 left after pruning) and applying each
pruned action to a copy (0.05 µs). Same machine, CPU 2. The split of the turn loop for the
step API left the benchmark unchanged (52.5k fights/s before and after on that core, within
run-to-run noise). Details: `step.md`.

## LeekScript fights

Fights between LeekScript AIs (what the lab plays) spend more than 99 % of their time in the
AIs: the engine, the fight functions (paths, lines of sight, cells) and the controller are
under 1 % of a profile, and compiling the AI is milliseconds against seconds per fight. With
the JIT or a plugin, about 85 % of the cycles are in the runtime the compiled code calls
(calls, member and element reads, conversions, value copies and drops), not in the compiled
code itself.

### Benchmark

`cargo xtask oracle bench` plays a scenario set single-threaded in each mode (`--modes`,
`--no-load-times` to time one mode alone, e.g. under `perf stat`). Sets: the first 8 scenarios
of `cargo xtask oracle scenarios verdant --count 100` (two each of solo, farmer, team and
battle royale, realistic leeks), with verdant on every leek, and the same 8 scenarios with
sprout (`leekwars-sprout` 77b6d2e) on every leek. Release build, before = `main` (484c807 here,
leekscript-rs 47efe60), after = the `perf` branches; two interleaved rounds, the best one
kept. Seconds for the 8 fights (fights/s in brackets); the gain in user cycles
(`perf stat -e cycles:u`) is the same within 1 %. Profiles: `perf record -e cycles:u` on one
mode, callers of a hot function from branch stacks (`perf record -b`, then
`perf script -F brstacksym`).

### Results (2026-12-10, Ryzen AI 5 340, shared machine, load ≈ 1)

| AI | Mode | Before | After | Gain |
|---|---|---|---|---|
| verdant | interpreter | 54.9 s (0.146) | 42.9 s (0.186) | **1.28×** |
| verdant | JIT | 23.9 s (0.335) | 21.1 s (0.378) | **1.13×** |
| verdant | plugin | 23.7 s (0.338) | 21.5 s (0.373) | **1.10×** |
| sprout | interpreter | 129.8 s (0.062) | 104.2 s (0.077) | **1.24×** |
| sprout | JIT | 76.9 s (0.104) | 60.4 s (0.132) | **1.27×** |
| sprout | plugin | 76.8 s (0.104) | 60.4 s (0.132) | **1.27×** |

`leekwars-gen bench` (engine alone, native AI) is unchanged: 37.9k fights/s before and after
on CPU 0 of the same, busier, machine (the engine code was not touched).

### What mattered

leekscript-rs (`perf` branch):

| Change | Why |
|---|---|
| No allocation per call: shared empty environment, pooled frame slots and argument buffers, method lookup by reference | every call allocated three times and cloned the method's name |
| Small hot `eval` (common nodes) and the rest out of line | the interpreter set up a 1.7 KB stack frame on every node |
| Direct-mapped caches by node for instance field reads, `this`-field reads and static reads; field declarations cached by class and name | every access walked the class chain comparing names; the JIT hands `this` fields and statics to the interpreter |
| Member names read from the place, not from a key string | `o.x = v` built a UTF-16 string and turned it back into a `String` |
| Scalars cloned and dropped inline (`Value::clone`, `discard`), plain slots read inline, identity conversions inline, scalar `truthy` and `+` inline | most values moved on the hot paths are scalars; the out-of-line clone and drop (a jump on the kind) were the top two symbols of the JIT profiles |

leekwars-generator: host calls borrow their arguments and copy them only when one is
converted (every fight function call copied its argument list).

The changes keep the results bit for bit: leekscript-rs conformance (v1 2,344/2,345, v2–v5
100 %, identical detail table), the JIT and plugin differential and fuzz tests, the private
corpus replay (2,696/2,696) and the Java oracle comparison of 100 verdant and 100 private-AI
scenarios in the three modes (100 % exact: actions, operations, logs).

## Next

- A sampling profile of the engine benchmark to find the last percent on one core (`perf`
  now works for user code: `perf record -e cycles:u`, callers through branch stacks `-b`).
- Fast-profile shortcuts proper (decision G-007): rules computed differently but proven
  statistically equivalent; none needed so far.
- LeekScript fights: the JIT's cost is now the helper protocol itself (a call per member or
  element read, per call and per value boxed, each reporting the result's tag back). The next
  steps are native code for those nodes (instance field reads through the inline cache, array
  reads, direct calls between compiled bodies), which needs the value layout in generated code.
