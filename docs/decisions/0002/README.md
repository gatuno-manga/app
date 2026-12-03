# ADR 0002 fixture: newtypes across UniFFI

Throwaway measurement fixture behind
[ADR 0002](../0002-newtypes-across-uniffi.md). It is not a workspace member (own
`[workspace]` in `Cargo.toml`), is not built by CI and has no `just` recipe.

- `src/newtype.rs`, `src/record.rs`, `src/raw.rs`: the same API surface for
  candidates (a)/(b), (c) and (d). They are generated from one template, so a
  change to one belongs in all three.
- `uniffi-a.toml` .. `uniffi-d.toml`: per-candidate bindings config. (a) and (b)
  share the Rust code and differ only here.
- `harness/`: Kotlin benchmark. `Bench.kt` and `Main.kt` are shared; `harness/<x>/Adapter.kt`
  is the per-candidate call site.
- `run-host.sh`: host JVM pass (builds, generates bindings, compiles, benchmarks).
- `run-emulator.sh`: ART pass on an `adb` device, reusing the host pass's classes.

## Reproduce

From the repository root, inside `nix develop`:

```sh
J=$(nix build nixpkgs#jna --no-link --print-out-paths)
export KOTLINC=$(nix build nixpkgs#kotlin --no-link --print-out-paths)/bin/kotlinc
export JNA_JAR=$J/share/java/jna.jar
nix develop --command docs/decisions/0002/run-host.sh /tmp/newtype-spike-out      # about 40 minutes
# ART pass: an x86_64 emulator on adb, and the unzipped net.java.dev.jna:jna:5.19.1 aar.
export JNA_AAR_DIR=/path/to/unzipped/jna-5.19.1-aar
nix develop --command docs/decisions/0002/run-emulator.sh /tmp/newtype-spike-out  # about 40 minutes
```

`BUILD_ONLY=1` makes `run-host.sh` stop after compiling the harness. Results land in
`results.csv` and `results-art.csv` (`label,op,median_ns_per_call,p99_ns_per_call`),
`build-times.csv` and `sizes.csv`.

Lint gate, run in place so the root `clippy.toml` and `rust-toolchain.toml` apply:

```sh
cd docs/decisions/0002
cargo clippy --locked --all-targets --all-features -- -D warnings
```
