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

## Next

- A sampling profile (needs `perf`) to find the last percent on one core.
- Fast-profile shortcuts proper (decision G-007): rules computed differently but proven
  statistically equivalent; none needed so far.
