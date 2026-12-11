# Wasm hook baseline

**Decision: defer instance pooling.** For the bundled article filter, compiling
once and creating a fresh instance per hook removed over 98% of median direct
call latency in each run. Reusing a live instance saved a further 0.51–0.73 ms
per call in this serial comparison. That small absolute saving does not yet
justify shared mutable state or pool contention. Production still uses the
manifest path. This experiment changes no runtime behavior.

## Reproduce

From the repository root with the normal build prerequisites and
`SQLX_OFFLINE=true`, run the following command three times.

```sh
cargo run --locked --release -p colophon-core --example wasm_hook_bench
```

The [probe](../examples/wasm_hook_bench.rs) uses the bundled
`hello-world-a3f9b2c1/plugin.wasm` (SHA-256
`a99c1f68ba80196df4f5c565744c4dd3ebb698ba4641f0a74b05fe65102b7868`),
`post.before_save`, a 4 KiB ASCII article body and the production manifest.
Each process runs the rows in order, discarding five warmups per row. The
probe reports nearest-rank percentiles in nanoseconds and checks the modified
title for each handler call and matching output for every direct call.

## Results

Windows x86-64, Core Ultra 5 125H, Rust 1.95.0, Extism 1.30.0, release profile.
Each cell shows p50 / p95 in milliseconds for one process, rounded to 4 decimals.

| Path | Samples per process | Run 1 | Run 2 | Run 3 |
| --- | ---: | ---: | ---: | ---: |
| Current handler | 100 | 65.5101 / 80.9451 | 67.9441 / 80.5377 | 74.9462 / 86.8117 |
| Manifest, fresh instance | 100 | 70.5084 / 86.1236 | 73.6366 / 87.6108 | 74.7244 / 90.9944 |
| Precompiled, fresh instance | 1000 | 0.5348 / 0.8839 | 0.7705 / 0.9416 | 0.5764 / 0.9133 |
| Single reused instance | 1000 | 0.0244 / 0.0441 | 0.0403 / 0.0492 | 0.0269 / 0.0491 |

First handler calls took 92.1832, 79.4775 and 87.0957 ms. OS file caches
were not cleared. Handler timing includes host JSON processing, blocking
task scheduling, instantiation, execution and teardown. It excludes registry
dispatch and database operations. The three direct paths share pre-serialized
input. Fresh paths include instance creation and teardown. Compilation of the
cached module and construction of the reusable instance happen outside their
timed loops. Separate rows are independent samples, not additive stages.

The last row excludes checkout, synchronization and isolation checks. It is
an optimistic comparison, not a measured pool. No Linux RSS, concurrent
throughput or multi-plugin conclusions follow from these timings. After the
[lifecycle fixes](WASM_AUDIT.md), benchmark a bounded compiled-module cache
with fresh instances on Linux. Reconsider pooling only if instance creation
still dominates representative workloads and isolation tests pass.
