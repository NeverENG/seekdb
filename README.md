# pg_trgm similarity · Release comparison

Measurements for [seekdb PR #2966](https://github.com/oceanbase/seekdb/pull/2966). Both builds use one HashSet per scanned input. For C-locale words, 26 folded letters, 10 digits and a padding symbol give 37 symbols. The largest base-37 key is 50,652, so a u16 stores every triple exactly. The change keeps the existing hasher, number of insert attempts, short-circuit order and 4 KiB cancellation interval.

| Local workload | [Baseline](https://github.com/oceanbase/seekdb/commit/a3c6c0a0ae6dce125a04c7ba2a7dc446dc666603) | [Packed](https://github.com/oceanbase/seekdb/commit/cc401850fbd449ad78f2dedcb92b97371686c6e7) |
| --- | ---: | ---: |
| 100,000 shop names, ms | 125.34 | 115.92 |
| 100,000 short pairs, ms | 81.82 | 77.56 |
| 5 MB of repeated ocean vs ocean, ms | 40.64 | 32.17 |
| 5 MB vs empty, ms | 3.27 | 3.25 |
| 200,000 mixed characters vs the same text, ms | 6.51 | 6.15 |
| Peak live requested bytes per shop call | 208 | 160 |
| Peak live requested bytes for the mixed pair | 655,384 | 491,544 |

Apple M5 Pro, macOS arm64, rustc 1.100.0, Release, UTF8/C. One warmup per query and version, then 12 measured pairs in alternating order. The table shows medians of psql timings from [the original run](timings.json). The two servers used independent copies of a seeded database. Results matched for every pair. [The repeat run](reproduced.json) used the included driver to create two fresh databases' test tables. Shop timings were 130.15 and 121.86 ms and the repeated word took 42.92 and 33.64 ms. Very short cases can move either way, e.g. the empty-string batch took 64.94 and 65.73 ms on the repeat. These are synthetic local measurements.

## Run the SQL comparison

Use the two revisions linked above in separate checkouts. In each, run `cargo build --locked --release -p server --bin seekdb`. Start each binary with a separate, fresh base directory on an isolated test host. For example, in the baseline checkout run the following command, and use port 25433 in the packed checkout.

```sh
target/release/seekdb --base-dir="$(mktemp -d)" --port=25432
```

Run the following command from this evidence directory with Python 3 and psql on PATH. It creates two extensions and synthetic tables in each local server's empty test database as root. Use disposable instances only. It checks matching query outputs, writes individual timings in ms to stdout and prints medians to stderr. See [queries.json](queries.json) for all 18 workloads.

```sh
python3 bench.py 25432 25433 > run.json
```

## Measure allocation separately

From each seekdb checkout, run `bash "$EVIDENCE_DIR/alloc.sh"` with EVIDENCE_DIR set to the absolute path of this directory. The script expects a clean Cargo target directory for the selected revision and the pinned toolchain. It links an external probe against the Release libraries. The probe prepares similarity via FunctionManager, builds inputs before counting, and checks that live requested bytes return to their starting value after each invocation.

[Baseline counters](baseline.mem) and [packed counters](packed.mem) show cumulative allocation requests, requested bytes and peak live requested bytes for a single call. The 100,000-shop run requested 20,793,804 and 15,995,356 bytes respectively across the same 200,003 allocations. The probe excludes input construction, stack, allocator rounding and server RSS. Do not infer a whole-server memory reduction from these numbers.
