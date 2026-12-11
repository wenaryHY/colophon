# Wasm hook baseline

**Decision: defer instance pooling.** For the bundled article filter, compiling
once and creating a fresh instance per hook removed over 98% of median direct
call latency in each run. Reusing a live instance saved a further 0.51–0.73 ms
per call in this serial comparison. That small absolute saving does not yet
justify shared mutable state or pool contention. The original
baseline used the manifest path. See the [post-change results](#compiled-handler-retest)
for the production implementation in `9c8a67b`.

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

## Results before caching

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
throughput or multi-plugin conclusions follow from these timings. The [architecture review](WASM_AUDIT.md)
describes the lifecycle risks identified before the change.

## Compiled handler retest

Commit `93e9794` separates discovery from activation and replaces registrations
per plugin. In `9c8a67b` each active plugin shares one compiled module across
its hooks. Each call still gets a fresh instance. Changes to the Wasm file take
effect on reactivation or restart. Disabling drops the registry's references
while already dispatched calls can finish with their original module.

The same Windows release probe and payload were run in three separate
processes. Activation includes loading, compiling and validating the export.
It is measured separately from the handler. Times are milliseconds.

| Measurement | Run 1 | Run 2 | Run 3 |
| --- | ---: | ---: | ---: |
| Activation | 119.3607 | 100.1299 | 99.1126 |
| First handler call | 0.9266 | 1.2788 | 1.3253 |
| Handler p50 | 0.6823 | 0.5240 | 0.5397 |
| Handler p95 | 1.2037 | 1.0431 | 1.0286 |

The median of the three handler p50 values fell from 67.9441 to 0.5397 ms
(99.2%). This measures a single filter, excluding the rest of the article
save request. The probe's direct reuse row remains experimental only.

### Linux idle RSS

Debian 13 on WSL2 x86-64, kernel 6.6.114.1, glibc 2.41, Rust 1.96.0.
Build with `cargo build --locked --release -p colophon-server` and the
same admin assets for both revisions. Run the standalone server in a fresh
directory with production mode, loopback HTTP and default SQLite storage.
For plugin rows, copy the bundled fixture under `plugins/` before launch
and verify the published title contains the plugin marker.
For cold runs, set `XDG_CACHE_HOME` to a new empty directory and retain it
for the restart. The single-core run pins only the server to CPU 0.

After each operation wait 15 s and sample `Rss` in
`/proc/<pid>/smaps_rollup` 15 times at two-second intervals. Cells show
maximum sampled idle RSS in decimal MB, rounded to two places. The restart
reuses the installed database. The last step requests the homepage and
published article. These samples exclude transient allocations during work.

| Version and starting conditions | First health check | Install and publish | Restart and health check | Serve homepage and article |
| --- | ---: | ---: | ---: | ---: |
| Before, `baf0645`, plugin, default cache, 18 CPUs | 24.59 | 66.39 | 24.98 | 27.48 |
| After, minimal deployment, 18 CPUs | 24.38 | 28.02 | 24.19 | 27.20 |
| After, plugin, warm disk cache, 18 CPUs | 31.23 | 34.24 | 31.37 | 33.71 |
| After, plugin, empty disk cache, 18 CPUs | 66.48 | 69.14 | 30.96 | 33.23 |
| After, plugin, empty disk cache, 1 CPU | 42.79 | 45.60 | 30.14 | 33.69 |

Minimal deployment passed the 64 MB limit. On 18 CPUs the cold plugin run
exceeded it even before publication. Compilation now happens at activation.
The single-core comparison suggests testing bounded compiler parallelism
separately. It does not establish causality or predict native VPS memory.
The before run used the default cache without controlling its initial
contents, so its first publication is not a matched cold-cache comparison.
