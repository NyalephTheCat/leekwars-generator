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

### Native compiled code (2026-12-10, `perf2` branches)

The JIT and plugin bodies now work on the runtime's values in place instead of calling a
helper per node: `Value` has a fixed layout (`repr(C, u8)`), and where `Rc`s, instances,
arrays, vectors and class statics keep their data is measured once per process and checked
(no layout: helpers only). Plugins bake the offsets in; they are part of the helper
fingerprint (plugin ABI 2).

Same sets, scenarios and machine as above, but sprout is the deployed `d9df2c5` (fewer
operations than 77b6d2e) and the machine was much busier (load 15–21, a lab match on 10
threads): before = leekscript-rs `main` 4ea8f29, after = `perf2` (25487fc); two interleaved
rounds, best kept. Wall time is noisy at that load; user cycles (`perf stat -e cycles:u`,
best round) and instructions are the steadier measure.

| AI | Mode | Before | After | Time | Cycles | Instructions |
|---|---|---|---|---|---|---|
| verdant | JIT | 28.7 s (0.279) | 14.8 s (0.541) | 1.94× | **1.48×** | −34 % |
| verdant | plugin | 25.6 s (0.313) | 12.3 s (0.651) | 2.08× | **1.72×** | −38 % |
| sprout | JIT | 52.7 s (0.152) | 38.9 s (0.206) | 1.36× | **1.29×** | −28 % |
| sprout | plugin | 60.1 s (0.133) | 35.5 s (0.226) | 1.69× | **1.36×** | −31 % |

(JIT mode includes compiling the AI with Cranelift for every fight, 3–5 % of its profile;
plugins do not.)

| Change (leekscript-rs `perf2`) | Why |
|---|---|
| Instance field reads (`o.name`, `this` fields) through a per-site cache of class and reading class, array element reads with an integer key in range, global, static field and `this` reads: in place | `h_member` and `h_index_of` were the top two symbols of the profiles (25 % of verdant's) |
| Temporaries in place: scalars stored, values moved, copied and dropped (strong counts in place, the last reference still dropped by a helper), parameters moved into temporaries by the backend and read in place, helper results read from their temporary | a helper call per value boxed, moved or dropped and per parameter; every result reported its tag through a mispredicted jump |
| Calls by name (library, host, user functions, methods of `this` and of instances) take their arguments from the temporaries, no argument buffer | the call path moved every argument twice |
| Method lookups cached by class, name and count (interpreter, all modes) | every method call searched the class chain comparing names |
| Statement positions recorded in place; arrays walked in place by `for … in`; typed array checks without copying the array | a call before every helper; a helper per element |

Exactness, after these changes: conformance (v1 2,344/2,345, v2–v5 100 %, identical detail
table), the JIT and plugin differential and fuzz tests, the private corpus replay
(2,696/2,696) and the Java oracle comparison of 100 verdant and 100 private-AI scenarios in
the three modes (100 % exact: actions, operations, logs).

### Calls (2026-12-10, `perf3` branches)

Same 8-scenario sets; sprout is the deployed `3c3ad14`. Before = leekscript-rs `main`
c45cd66 (tag v0.7.0), after = `perf3`; two interleaved rounds on the busy shared machine
(load 14–30, lab matches running), best round kept. User cycles and instructions
(`perf stat -e cycles:u,instructions:u`) are the steady measure; wall time is given for
reference only (it varied by up to 1.7× between rounds at that load).

| AI | Mode | Before | After | Cycles | Instructions | Time (best round) |
|---|---|---|---|---|---|---|
| verdant | JIT | 56.4 G | 44.2 G | **1.28×** | −20 % | 19.2 s → 11.3 s (0.42 → 0.71 fights/s) |
| verdant | plugin | 52.1 G | 40.5 G | **1.29×** | −21 % | 13.5 s → 10.2 s (0.59 → 0.78 fights/s) |
| sprout | JIT | 119.4 G | 105.7 G | **1.13×** | −13 % | 34.6 s → 29.9 s (0.23 → 0.27 fights/s) |
| sprout | plugin | 115.3 G | 100.5 G | **1.15×** | −14 % | 33.2 s → 25.9 s (0.24 → 0.31 fights/s) |

On call-bound snippets (JIT, instructions): recursive `fib` −16 %, method calls −24 %,
`abs` / `min` / `max` / `count` in a loop −55 %.

| Change (leekscript-rs `perf3`) | Why |
|---|---|
| A call into a compiled body binds its parameters straight into the temporaries the body reads them from; the frame only has the slots the body uses; the body's own locals stay in its temporaries until the frame is freed; its buffers are borrowed, not moved in and out of a pool (`BodyLayout`, plugin ABI 3) | each parameter was converted into the frame then moved again by the backend, every frame had all the function's slots, the dynamic locals went back to the frame only to be dropped with it |
| Conversions skipped for parameters and returned values whose tag the conversion keeps | a match on the type and the value, and its result, per parameter and per return |
| One call helper per kind of callee (library, host, user function, `m(…)`, `o.m(…)`) | a single helper matched every callee kind in a large function on every call |
| Method calls through a per-site cache (receiver class → method; class of `this` → method and its `this`); the interpreter's method cache matches call-site names by address | `o.m(…)` searched the method at every call, `m(…)` up to three times |
| Returned values stored in place; instance field writes (`o.x = v`, `x = v` in a class) in place through a per-site cache | a helper per `return`; field lookup, final/visibility checks and conversion per write |
| `abs`, `min`, `max` on numbers and `count` on arrays computed inline (the library for any other argument) | a call and the library's argument handling for a few instructions |

Not kept: checking the native stack every fourth call instead of every call (no gain), more
inline conversion cases (made the common ones slower).

Exactness, after these changes: conformance (v1 2,344/2,345, v2–v5 100 %), the JIT and
plugin differential and fuzz tests plus targeted snippets (library functions on every kind of
argument, conversions, defaults, recursion limit, typed/final/private field writes) under
several operation limits, the private corpus replay (2,696/2,696) and the Java oracle
comparison of 100 verdant and 100 private-AI scenarios in the three modes (100 % exact:
actions, operations, logs).

### Calls, second pass (2026-12-10, `perf4` branches)

Same 8-scenario sets (sprout `3c3ad14`). Before = leekscript-rs `main` da6ead2 (v0.8.0),
after = `perf4`; two interleaved rounds on the shared machine at load 14–21 (lab matches
running). Instructions (`perf stat -e instructions:u`) are the steady measure; cycles, best
round, are noisy at that load and wall time even more so.

| AI | Mode | Instructions before → after | Cycles before → after |
|---|---|---|---|
| verdant | JIT | 91.2 G → 87.0 G (−4.7 %) | 42.2 G → 42.9 G (noise) |
| verdant | plugin | 84.3 G → 79.9 G (−5.2 %) | 41.6 G → 38.8 G (1.07×) |
| sprout | JIT | 178.6 G → 157.2 G (−12 %) | 113.3 G → 89.1 G (1.27×) |
| sprout | plugin | 165.2 G → 143.6 G (−13 %) | 117.2 G → 87.3 G (1.34×) |

Call-bound snippets (JIT, instructions): recursive `fib` −35 % (1,009 → 650 per call),
calls of a user function −33 %, static methods with typed parameters −36 %, instance
methods −25 %, object-heavy loop −19 %.

| Change (leekscript-rs `perf4`) | Why |
|---|---|
| The native stack checked by comparing an address with the current segment's limit (`stacker` only to grow it) | `stacker::maybe_grow` asked for the stack pointer and a thread-local limit on every call |
| Compiled calls: the backend lent to the VM for the run, the compiled-body check and the common binding inlined, the rare cases (copies, cells, conversions, defaults) out of line, empty frames and walks not freed, arguments dropped again only after an error | several hundred instructions of bookkeeping around a body of a few dozen |
| User functions passed by index and host functions by id to their helpers (plugin ABI 4) | the helper matched the callee's IR node |
| Arguments and results that their typed conversion keeps (containers before v5, instances of the class, allowed `null`) kept inline | sprout's methods take `Array`, `Map` and instances: the general conversion ran on every call |
| `C.m(…)` from compiled code invoked in place when found and visible | static calls went through the general path: argument buffer, uncached lookup |
| Call values dropped without the generic drop; instances and arrays decremented inline | three out-of-line drops per method call, mostly of null |
| The free of a last reference out of the straight-line JIT code | the release sequences were a fifth of verdant's largest bodies |

Exactness: conformance (v1 2,344/2,345, v2–v5 100 %) and the JIT and plugin differential
and fuzz tests at every commit; on the final commit the workspace CI checks, the private
corpus replay (2,696/2,696) and the Java oracle comparison of 100 verdant and 100
private-AI scenarios in the three modes (100 % exact: actions, operations, logs; the oracle
run with 2 jobs and a 20-minute limit per fight so that none timed out at that load).

Not kept: one shared failure exit per body for the operation-limit checks (Cranelift's edge
blocks made the code larger and slower to compile).

## Next

- A sampling profile of the engine benchmark to find the last percent on one core (`perf`
  now works for user code: `perf record -e cycles:u`, callers through branch stacks `-b`).
- Fast-profile shortcuts proper (decision G-007): rules computed differently but proven
  statistically equivalent; none needed so far.
- LeekScript fights: the call protocol is now about 400 instructions per compiled call
  (Rust: frame, temporaries, body set-up, two dynamic calls, results through `Result`s);
  the rest needs a native compiled-to-compiled call. Then host calls (`LsHost::call` /
  `dispatch`, ~8 % of verdant's profile), verdant's two largest bodies (`planFrom`,
  `useValue`: a third of its cycles, flat profile, spill-heavy), element writes and `push`
  in place (≈1 % each), sprout's map operations.
