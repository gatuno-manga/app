# CI latency of the native stack

Spike for #790. Measured on 2026-12-25 over the last 40 runs of the `CI` workflow (14 successful pull
request runs, 8 successful pushes to main), with `gh api repos/gatuno-manga/app/actions/runs/<id>/jobs`
and the job logs. Times are minutes; "run" is the job's own duration, "queue" is `started_at - created_at`.

## Measurements (baseline, before any change)

| Job | Event | Runs | Run median (min..max) | Queue median (max) |
| --- | --- | --- | --- | --- |
| `ci / native-check` | PR | 15 | 23.9 (19.9..31.0) | 0.1 (0.4) |
| `ci / native-check` | main | 8 | 26.3 (20.6..29.4) | 0.1 (0.4) |
| `ci / native-build` | PR | 18 | 13.2 (11.6..16.8) | 0.1 (0.3) |
| `ci / native-instrumented` | PR | 17 | 18.2 (0.1 when skipped..20.1) | 0.1 (0.2) |
| `ci / test-and-analyze` (Flutter) | PR | 18 | 5.5 | 0.1 |
| whole run (last job done minus creation) | PR | 14 | 24.2 (20.1..31.2) | |
| whole run | main | 8 | 29.5 (24.9..33.3) | |

Steps of one representative PR run (51722504398), in minutes:

| Job | Step | Time |
| --- | --- | --- |
| native-check | `nix develop` realising the shell (Rust toolchain, arch-lint and tools compiled, Android SDK/NDK downloaded) | 3.8 |
| native-check | fmt + host clippy 1.6, Android clippy 0.5 | 2.2 |
| native-check | `cargo test` build 3.0, test runs and benches 2.8 | 5.9 |
| native-check | guards, arch, design tokens | 0.5 |
| native-check | `kotlinLint :detekt-rules:test` | 1.7 |
| native-check | `testDebugUnitTest` (builds the Rust core for Android) | 4.6 |
| native-check | `feature-sample-check` (second Gradle and Rust build in a temp copy) | ~2 |
| native-build | nix shell 5.7, Gradle debug build 6.8, release bindings 3.7 | 13 |
| native-instrumented | nix shell + `just avd` 5.8, emulator boot 1.1, tests 9.8 | 16.7 |

## Findings

1. Queue time is not the problem: median 0.1 min, max 0.4. The jobs already run in parallel. A PR waits for
   its slowest job, `native-check`, which was one 24 minute serial step.
2. The Nix dev shell is rebuilt in every job, every run: 3.8 to 6 minutes of 13 to 24. Nothing caches
   `/nix`. Only the cargo registry, the Gradle dependencies and `~/.m2` are cached (all hit).
3. No Rust build output is cached (`target/`): host clippy 1.6, test build 3.0, Android debug library
   2.3 + 0.8, release library 1.9 + 1.5 minutes, and again in `feature-sample-check` (0.9 + 0.6).
   Clippy and test use different profiles, so they cannot share artifacts anyway.
4. Gradle: the dependency cache hits; the local build cache (`org.gradle.caching=true`) is not persisted.
5. Cache quota: the repository sits at 10.3 GB of 10 GB. Each of three jobs saves a new ~0.9 GB Gradle cache
   per run (run id in the key), on PRs too. A full Nix store is 11 GB (5.2 GB compressed for `ci-native`,
   9.8 GB for `ci-native-emulator`), so it cannot be cached whole.
6. Main uses `cancel-in-progress: false`: one run plus one pending; older pending runs are cancelled
   (6 of 17 main runs in the sample, e.g. e8c81e1c). Not a latency cost, but those merges have no main status.
7. Duplicated work: the Rust core is compiled for Android by native-check, native-build and
   native-instrumented, and in a temp copy by `feature-sample-check`; the dev shell in all of them.
8. Docs-only PRs ran `native-check` and `native-build` in full (the instrumented job already skips).
9. 7 of the 25 completed runs failed in `native-check` or instrumented (real failures).

## Pull requests of the spike

| PR | Change | Check names | Measured |
| --- | --- | --- | --- |
| #792 | split `native-check` into 4 parallel jobs plus an aggregator | `ci / native-check` kept (aggregator, `if: always()`); adds `ci / native-check-rust-static`, `-rust-test`, `-kotlin-lint`, `-kotlin-test` | whole run 16.1 min (kotlin-test 16.0, rust-test 10.3, rust-static 8.4, kotlin-lint 7.1) against a 24.2 median |
| #797 | skip native jobs when only docs changed (stacked on #792) | none renamed; `ci / changes` added | skip path not exercised on CI yet; the shell logic was tested locally on 6 file lists |
| #791 | cache the Nix store (cache-nix-action, rooted shell, GC before save) | none | first run (miss) 24.0 min native-check: no change. The first whole-store version saved 9.8 GB and was deleted; the GC version has no hit run yet |
| #793 | rust-cache + `CARGO_PROFILE_DEV_DEBUG=line-tables-only` | none | first run (miss) native-check 25.8 / build 16.2 / instrumented 13.9; the hit run had not finished when this was written |

Expected once the caches hit (an estimate from the step table, not measured): -3.8 to -6 min per job from
Nix, -2 to -6 min per job from Rust, so a PR in roughly 8 to 10 minutes.

## Risks

- #792: the job parts must stay equal to `native-check`; `rust-check` is now `rust-check-static` plus
  `rust-check-test` so they cannot drift silently. A `just` command line `just a b` passes `b` as an argument
  when `a` takes variadic args (found and fixed in the first run).
- #797: a skipped job reports "skipped", which branch protection treats as passing; `native-check` and
  `native-build` still start. The skippable set is conservative (docs outside `docs/architecture/`, `specs/`,
  root Markdown except `DESIGN.md`).
- #791: third-party action and multi-GB caches in a 10 GB quota; needs a hit run to confirm the rooted GC
  leaves a working shell. Do not merge without that measurement.
- #793: the key uses the runner's rustc (`RUSTUP_TOOLCHAIN=stable`), not the pinned one; cargo fingerprints keep
  results correct, only reuse is affected. Lower debug info changes no checked behaviour.

## Tool setup of the native jobs (#906)

Seconds from the start of the first `nix develop` to the first line of its recipe. Before: the median
(min..max) of five green pull request runs of 2026-12-26 (51871651566, 51873276032, 51876563851,
51877986646, 51879822961). After: the two attempts of run 51888815023, on the same commit.

| Job | Shell | Setup before | Setup after | Whole job before | Whole job after |
| --- | --- | --- | --- | --- | --- |
| `native-check-rust-static` | `ci-native-rust-static` | 264 (233..307) | 43, 51 | 360 | 143, 167 |
| `native-check-rust-test` | `ci-native-rust-test` | 297 (237..346) | 25, 24 | 615 | 375, failed |
| `native-check-kotlin-lint` | `ci-native-kotlin-lint` | 329 (224..335) | 27, 18 | 525 | 164, 171 |
| `native-check-kotlin-test` | `ci-native-android` | 280 (254..332) | 61, 57 | 899 | 747, 633 |
| `native-build` | `ci-native-android` | 229 (226..338) | 62, 47 | 637 | 581, 606 |
| `native-instrumented` | `ci-native-emulator` | 353 (291..367) | 120, 101 | 1028 | 920, 1014 |

The failure is one test of `gatuno-browse` that ran out of time waiting for a state
(`a_page_asked_for_before_the_client_knows_is_cut_and_the_list_goes_on_later`); the same commit passed in
the first attempt. The whole-job times also move with the runner and the caches.

What the setup did in every job, whether it used the result or not (sizes unpacked):

| Part | Cost in a run | Now |
| --- | --- | --- |
| `tools` 0.5.0 (`arch-lint`, `clap`, ... compiled, then its tests) | until 3.5 minutes after it started; the last to finish in most jobs | only in rust-static, as the binary of the same release; nixpkgs does not have it |
| NDK 29 (747 MB archive, 2.5 GB) | 1 to 3 minutes: written twice, binaries patched up to three times, 2.5 GB hashed | unpacked once without editor, debugger and profiler tools (1.5 GB); not in rust-test and kotlin-lint |
| 32-bit ncurses 5, compiled for the build-tools | 1 to 1.5 minutes; it hid behind the two above | gone: no binary of build-tools 36 links to it |
| JDK 21 (596 MB, for `ndk-build`), JDK 8 (200 MB) and `androidsdk-tools` (177 MB) | download and patching | gone |
| build-tools 35 and 37, platform 35 in the build SDK, CMake 4.1 | 158, 163, 105 and 78 MB | gone: Gradle uses build-tools 36.0.0 and platform 36 only |
| Rust 1.98.1 (rustc 409 MB, std 161 MB, two Android std of 147 MB) | about 25 seconds | the same; rust-test has no Android std |
| emulator (939 MB), system image (3.8 GB, 1.7 GB archive) | about 100 seconds, in parallel | the same, only in `native-instrumented` |

Closure of a shell (`nix path-info -Sh`): `ci-native` 6.4 to 4.4 GiB, `ci-native-emulator` 11.5 to 7.5 GiB;
rust-static 3.0, rust-test 1.3, kotlin-lint 1.4, android 4.2 GiB. Downloaded from cache.nixos.org on an empty
store (`nix build --dry-run --store <empty>`): `ci-native` was 2.1 GiB; the job shells take 0.2 GiB (Rust) and
0.7 GiB (Android), the emulator one 2.4 instead of 3.8 GiB.

What is left is about 17 seconds to fetch and evaluate the flake inputs, then the NDK, and for the emulator
its image. An image or a cache was measured on a developer machine only, as `tar | zstd -3` of the closure:
the four shells without the emulator are 1.7 GB together (1.6 GB for `ci-native-android` alone, unpacked in 9
seconds on 32 cores), the emulator shell 3.1 GB. Against a setup of 20 to 60 seconds, a pull of 1.6 GB can
save little. #791 as written is not worth finishing; if the setup matters again, the emulator shell is the
only one with more than a minute to win.

## Proposals not implemented (issue #802)

1. Save the Gradle cache only on main under one key per hash (frees ~8 GB of quota).
2. Persist `~/.gradle/caches/build-cache-1` (Kotlin compile outputs) from main.
3. One Rust build shared by native-check, native-build and instrumented; `feature-sample-check` reusing it.
4. Emulator: cache the AVD, use a snapshot; measure with KVM.
5. Merge queue (a repository setting, not changed here).
6. `cargo nextest` for the 5.9 minute Rust test stage.
7. Split `kotlin-test` further: it is the critical path of #792.
