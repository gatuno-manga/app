# Rust core: release size and benchmark baseline

- Issue: #648 (part of #364; history in #331)
- Measured on `main` @ `404da71c` (after #651 and #654) unless a row names another commit,
  on Linux x86_64, with the Nix dev shell of that commit: rustc 1.98.1 (LLVM 22.1.8), cargo 1.98.1, cargo-ndk 4.1.2, NDK
  29.0.14206865, Android Gradle plugin 9.5.3, Gradle 9.9.3, platform level 34 (`MIN_SDK`).
- Sizes are bytes and are exact: the same commit, toolchain and settings give the same file.
  Times are not: other builds ran on the machine during every measurement (the load average
  is beside each number). Read them as an order of magnitude, and rerun on a quiet machine
  before comparing two of them.

## 1. Result

| | `main` | this change | |
| --- | ---: | ---: | ---: |
| `libgatuno_ffi.so` in the APK, arm64-v8a | 7,547,304 | 4,340,040 | -42.5% |
| `libgatuno_ffi.so` in the APK, x86_64 | 8,651,072 | 4,758,704 | -45.0% |
| `app-release-unsigned.apk` | 43,346,971 | 36,236,315 | -16.4% |

The change is three lines of `[profile.release]` (`opt-level = "s"`, `lto = "fat"`,
`codegen-units = 1`) and one flag of the Gradle task that builds the library
(`--crate-type cdylib`, without which cargo does not run the LTO). The benchmarks of the hot
paths do not move outside their noise (§5), and the build of the library did not get
measurably longer (§3).

The two copies of the library were 37% of the APK and are 25% of it now. The larger findings
are outside the Rust profile and have their own issues (§7): the APK is not minified (23 MB of dex), it ships the emulator ABI, and it ships JNA for five ABIs the app does
not build for.

## 2. Baseline

### How the release library is built

`./gradlew :app:assembleRelease` runs `cargoNdkBuildRelease`
(`android-native/build-logic/src/main/kotlin/RustCoreTasks.kt`), which runs, from the
workspace root:

```sh
cargo ndk -P 34 -t arm64-v8a -t x86_64 -o <jniLibs> build --locked -p gatuno-ffi --release
```

That is the command on `main`, and the one of every measurement of §2 and §3. With this
change the task runs `rustc --locked -p gatuno-ffi --crate-type cdylib --release` in place of
`build ...` (§4).

cargo-ndk copies the library as cargo wrote it, with its symbol table. The bindings generator
reads that copy. The Android Gradle plugin then strips the copy that goes into the APK
(`llvm-strip --strip-unneeded`), and stores it uncompressed and page-aligned, so the bytes in
the APK are the bytes on the device. No CI job builds the release variant today: `ci /
native-build` assembles the debug APK.

`just native-size` builds the release APK and prints these numbers:

```text
$ just native-size        # main @ 404da71c
  10501912  as cargo wrote it  arm64-v8a/libgatuno_ffi.so
  10849600  as cargo wrote it  x86_64/libgatuno_ffi.so
  43346971  app-release-unsigned.apk
     10096  in the APK, stored  lib/arm64-v8a/libandroidx.graphics.path.so
   7547304  in the APK, stored  lib/arm64-v8a/libgatuno_ffi.so
    165992  in the APK, stored  lib/arm64-v8a/libjnidispatch.so
      7252  in the APK, stored  lib/armeabi-v7a/libandroidx.graphics.path.so
    116344  in the APK, stored  lib/armeabi-v7a/libjnidispatch.so
    126980  in the APK, stored  lib/armeabi/libjnidispatch.so
    130556  in the APK, stored  lib/mips/libjnidispatch.so
    150256  in the APK, stored  lib/mips64/libjnidispatch.so
      9284  in the APK, stored  lib/x86/libandroidx.graphics.path.so
    116260  in the APK, stored  lib/x86/libjnidispatch.so
     10760  in the APK, stored  lib/x86_64/libandroidx.graphics.path.so
   8651072  in the APK, stored  lib/x86_64/libgatuno_ffi.so
    116904  in the APK, stored  lib/x86_64/libjnidispatch.so
```

The APK is unsigned because the native app has no signing config yet, and it is not minified.

### What is in the APK

Compressed bytes per kind of entry, from the zip directory of the baseline APK:

| Entry | Bytes | Share |
| --- | ---: | ---: |
| `classes*.dex` (no R8) | 23,193,136 | 53.7% |
| `lib/x86_64` | 8,778,736 | 20.3% |
| `lib/arm64-v8a` | 7,723,392 | 17.9% |
| `res` and `resources.arsc` | 2,792,437 | 6.5% |
| `lib/` for `armeabi`, `armeabi-v7a`, `mips`, `mips64`, `x86` (JNA and one AndroidX library) | 656,932 | 1.5% |
| the rest | 57,808 | 0.1% |

### What is in the library

Sections of the arm64-v8a library as cargo wrote it: `.text` 5,327,152, `.rodata` 927,236,
`.eh_frame` 692,796, `.gcc_except_table` 272,744 (the unwind tables the FFI panic boundary
needs), and `.symtab` with `.strtab` 2,954,451, which is what stripping removes.

Per crate, `cargo bloat --release -p gatuno-ffi --target aarch64-linux-android --crates`
(cargo-bloat 0.12.1, the share of `.text`; it reports its numbers as an estimate):

| Crate | `.text` | Share |
| --- | ---: | ---: |
| C code it cannot name (see below) | 1.9 MiB | 38.3% |
| `std` | 552.1 KiB | 10.6% |
| `aws_lc_sys` (the named part) | 509.9 KiB | 9.8% |
| `rustls` | 447.0 KiB | 8.6% |
| `reqwest` | 351.1 KiB | 6.8% |
| `tokio` | 152.7 KiB | 2.9% |
| `jni` | 118.1 KiB | 2.3% |
| `libsqlite3_sys` (the named part) | 101.3 KiB | 1.9% |
| `hyper`, `hyper_util` | 139.8 KiB | 2.7% |
| `uniffi_core` | 78.4 KiB | 1.5% |
| `webpki` | 73.1 KiB | 1.4% |
| the seven `gatuno_*` crates it lists | 254.4 KiB | 4.9% |

cargo-bloat cannot attribute the static functions of the two C libraries. Matching the
function symbols of the library against the symbols of the two archives the build links
(`libsqlite3.a`, `libaws_lc_0_47_0_crypto.a`, with `llvm-nm`) gives the split:

| Origin | Function bytes | Share |
| --- | ---: | ---: |
| Rust, and the C runtime | 2,730,828 | 50.7% |
| SQLite (bundled by `rusqlite`) | 1,540,496 | 28.6% |
| aws-lc (the crypto provider of `rustls`) | 1,111,672 | 20.7% |

So half of the code is two C libraries, and the TLS and HTTP stack (aws-lc, `rustls`,
`webpki`, `reqwest`, `hyper`) is about 2.1 MiB. The code of this repository is 5%.
When this was measured `gatuno-realtime` did not link `rumqttc` (it does since #378, see the
table of section 4), and no crate links `html5ever` or `pulldown-cmark` yet: the library will
grow as the features land.

cargo-bloat is not in the dev shell and cargo-ndk cannot run it (it passes a
`--message-format` cargo-bloat rejects). To repeat it:

```sh
nix shell nixpkgs#cargo-bloat
source <(cargo ndk-env -t arm64-v8a -P 34)
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android34-clang"
cargo bloat --release -p gatuno-ffi --target aarch64-linux-android --crates -n 40
```

cargo-bloat refuses a package that also builds an rlib, and it has no `--crate-type` option.
Change `crate-type` in `crates/ffi/Cargo.toml` to `["cdylib"]` for the run, and do not commit
that: the integration tests of `gatuno-ffi` need the rlib. The table above was measured that
way.

## 3. Candidates

Each row is one full build of both ABIs with the command of §2, after removing
`target/<triple>/release`, so every row compiles the same crates; the host build scripts and
proc macros were already built. A setting was passed as `CARGO_PROFILE_RELEASE_<NAME>`, which
cargo treats as the manifest key. "Stripped" is `llvm-strip --strip-unneeded` of the NDK, the
bytes the APK gets (checked against the APK for the baseline and for the chosen profile).
"gzip" is `gzip -9` of the stripped file: an estimate of a compressed download, not what the
APK stores.

### One setting at a time, against `main`

| Setting | arm64 as built | arm64 stripped | | gzip | x86_64 stripped | | Build (s) | Load |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| none (baseline; `opt-level = 3`) | 10,501,912 | 7,547,304 | | 3,527,063 | 8,651,072 | | 103 | 3.5 |
| `opt-level = "s"` | 9,123,472 | 5,542,856 | -26.6% | 2,481,560 | 5,898,184 | -31.8% | 67 | 15.9 |
| `opt-level = "z"` | 10,606,760 | 5,308,328 | -29.7% | 2,506,025 | 5,751,752 | -33.5% | 81 | 16.8 |
| `lto = "thin"` | 10,501,592 | 7,546,664 | -0.0% | 3,527,119 | 8,652,480 | +0.0% | 138 | 22.9 |
| `lto = "fat"` | 10,498,816 | 7,546,664 | -0.0% | 3,528,229 | 8,650,432 | -0.0% | 95 | 22.3 |
| `codegen-units = 1` | 8,782,888 | 6,802,472 | -9.9% | 3,331,225 | 7,934,024 | -8.3% | 95 | 14.7 |
| `strip = "debuginfo"` | 10,501,912 | 7,547,304 | 0 | 3,527,063 | 8,651,072 | 0 | 96 | 11.0 |
| `strip = "symbols"` | 7,547,312 | 7,547,304 | 0 | 3,527,168 | 8,652,608 | +0.0% | 132 | 16.1 |

What the rows say:

- **`opt-level`.** `"s"` is the largest single gain. `"z"` is 4% smaller than `"s"` on
  arm64; it also turns off loop vectorisation and lowers the inlining threshold further.
  The C libraries are built with the same level (`cc` passes `-Os` or `-Oz`).
- **`lto` does nothing on `main`.** The files differ from the baseline by a few hundred
  bytes. `gatuno-ffi` declared `crate-type = ["cdylib", "lib"]`, and for a package that also
  builds an rlib cargo compiles without LTO and says nothing. The `lib` type has a user: an
  integration test under `crates/ffi/tests/` links the rlib (#381 adds the first). So the
  manifest keeps both, and the next table measures LTO on a unit that is a cdylib alone.
- **`strip`.** `"debuginfo"` changes nothing: the release profile writes none.
  `"symbols"` gives the bytes the Gradle plugin already produces (8 bytes apart), so the APK
  gains nothing, and it removes the symbols the bindings generator reads from the built
  library (`GenerateUniffiKotlinTask` asks for an unstripped build). Not set.
- **`panic = "abort"`** was not measured. It is forbidden: the FFI boundary turns a Rust
  panic into a Kotlin exception (#347).

### A cdylib alone, and the combinations

These rows were measured with `crate-type = ["cdylib"]` in the manifest. The build that ships
passes the crate type on the command line instead (§4); for the chosen row it writes the same
bytes (checked on `18b4aa04`: 5,841,656 and 5,827,040 as built, both ways).

| Setting | arm64 as built | arm64 stripped | | gzip | x86_64 stripped | | Build (s) | Load |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| none | 10,481,944 | 7,543,336 | -0.1% | 3,524,881 | 8,642,240 | -0.1% | 115 | 21.4 |
| `lto = "thin"` | 10,249,680 | 7,543,592 | -0.0% | 3,532,560 | 8,624,560 | -0.3% | 129 | 21.9 |
| `lto = "fat"` | 8,290,056 | 6,769,320 | -10.3% | 3,349,356 | 7,940,656 | -8.2% | 177 | 24.7 |
| `3`, fat, 1 unit | 7,962,304 | 6,543,656 | -13.3% | 3,254,187 | 7,681,968 | -11.2% | 163 | 10.4 |
| `"s"`, 1 unit | 7,657,880 | 4,971,848 | -34.1% | 2,337,408 | 5,355,592 | -38.1% | 116 | 25.7 |
| `"s"`, thin, 1 unit | 7,072,056 | 4,725,064 | -37.4% | 2,244,749 | 5,112,496 | -40.9% | 145 | 14.2 |
| `"s"`, fat | 6,053,120 | 4,463,176 | -40.9% | 2,217,396 | 4,896,560 | -43.4% | 112 | 17.4 |
| **`"s"`, fat, 1 unit (chosen)** | 5,841,464 | 4,340,040 | -42.5% | 2,168,427 | 4,758,704 | -45.0% | 159 | 12.0 |
| `"z"`, fat, 1 unit | 6,326,728 | 4,002,984 | -47.0% | 2,116,138 | 4,538,544 | -47.5% | 92 | 16.1 |

The percentages are against the baseline of `main`. Thin LTO alone gains nothing; fat LTO
gains what one codegen unit gains, and the three settings add up.

**Build time.** Every row of these tables took between 67 and 177 seconds for both ABIs,
and the order of the rows follows the load of the machine more than the setting. The default and the chosen
profile, built one after the other twice: 119 s and 88 s for the default, 139 s and 91 s for
the chosen one (load 3 to 21). A cold build, with the host build scripts and proc macros,
took 213 s, and the two builds on `18b4aa04` took 241 s and 166 s under a load above 30. The
chosen profile is not measurably slower here; on a machine with fewer cores
`codegen-units = 1` and fat LTO cost more, because they use fewer of them.

### Unused features of the heaviest dependencies

Measured on a cdylib alone and with no profile, so against 7,543,336 (arm64) and
8,642,240 (x86_64):

| Change | arm64 stripped | | x86_64 stripped | | Build (s) | Load |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| SQLite without FTS3, FTS5, R-Tree, `dbstat` and `soundex` (`LIBSQLITE3_FLAGS="-USQLITE_ENABLE_FTS3 -USQLITE_ENABLE_FTS3_PARENTHESIS -USQLITE_ENABLE_FTS5 -USQLITE_ENABLE_RTREE -USQLITE_ENABLE_DBSTAT_VTAB -USQLITE_SOUNDEX"`) | 7,047,760 | -6.6% | 8,154,080 | -5.6% | 126 | 29.5 |
| the same, with the chosen profile | 4,036,464 | -7.0% of 4,340,040 | 4,461,136 | -6.3% of 4,758,704 | 173 | 29.4 |
| `android_logger` without its default `regex` feature | 7,489,832 | -0.7% | 8,588,352 | -0.6% | 98 | 22.0 |
| `uniffi` without its default `cargo-metadata` feature | 7,543,720 | 0 | 8,642,112 | 0 | 163 | 17.0 |

None of these landed with the profile. They are #666, and §6 has the decisions and the
measurements on the tree of that day.

## 4. Decision

```toml
[profile.release]
opt-level = "s"
lto = "fat"
codegen-units = 1
```

and, in the Gradle task that builds the library for every variant (`RUST_CARGO_ARGS` in
`android-native/build-logic/src/main/kotlin/RustCoreTasks.kt`):

```sh
cargo ndk -P 34 -t arm64-v8a -t x86_64 -o <jniLibs> rustc --locked -p gatuno-ffi --crate-type cdylib --release
```

`crates/ffi/Cargo.toml` keeps `crate-type = ["cdylib", "lib"]`. cargo runs LTO only for a unit
whose crate types can all be linked with it, and an rlib cannot; `cargo rustc --crate-type`
replaces the list for one build, so the Android build compiles a cdylib alone while
`cargo test` still has the rlib. The debug variant uses the same command without `--release`:
one path, and it costs the debug build nothing. cargo-ndk 4.1.2 passes `rustc` through and
copies the library to `-o` as it does for `build`.

| Setting | Gain alone | What it costs |
| --- | --- | --- |
| `opt-level = "s"` | -26.6% | Slower code where a loop would have been vectorised or a call inlined. The core waits on the network, SQLite and the disk; the benchmarks do not show it (§5). |
| `lto = "fat"` | -10.3% | The link of `gatuno-ffi` is one single-threaded step over every crate. An incremental release build redoes it; nobody builds the release variant in a loop. |
| `codegen-units = 1` | -9.9% | Each crate is compiled on one core. |
| `--crate-type cdylib` on the build | needed by `lto` | The Android build and the manifest say different things about the crate type, and nothing but the size shows when the flag is lost. `just rust-profile-guard` is the check (below). |

`"z"` instead of `"s"` would take another 337 KB (arm64). It is not chosen: the gain is 8%
of the library and 1% of the APK, and it gives up vectorisation in the image and hash code
that the next crates bring. It stays one line away if the size matters more later.

**Debuggability.** Nothing is lost that `main` had. The release profile had no debug info
before and has none now, and the APK had a stripped library before and has one now, so a
native backtrace from a device is addresses and exported names in both. With LTO and
`"s"` more functions are inlined or merged, so a frame may name a caller of the function that
failed. No symbol file is uploaded anywhere today. When a crash reporter is added, the build
should keep debug info in a separate file (`debug = "line-tables-only"`,
`split-debuginfo = "packed"`) and archive it per release; that is noted in #666.

**Unwinding.** The profile does not set `panic`, so it stays `unwind`: `.eh_frame` (420,084
bytes) and `.gcc_except_table` (96,296 bytes) are in the chosen arm64 library.
`just rust-check-unwind` passes, and fails when `panic = "abort"` is added to the new section
(tried, then removed). The instrumented test that sees a Rust panic arrive in Kotlin
(`CoreInstrumentedTest`) runs on the debug variant, the only one that exports the probe, so
it does not exercise this profile. `gate::tests::a_panic_in_a_command_unwinds_out_of_the_gate`
is new and does, on the host: `cargo test --locked --release -p gatuno-ffi --lib gate::`
passes with the chosen profile. No gate runs it, because it needs a release build:
`just native-release` runs it before it assembles the APK, so whoever builds a release runs
it, and the release workflow must too (#667).

**Keeping the LTO.** Losing it fails nothing: the library is 15% bigger and works. Two checks:

- `just rust-profile-guard` (in `just rust-check`, so in `ci / native-check`) reads
  `RUST_CARGO_ARGS` from the build logic, asks cargo for the unit graph of that command with
  `--release`, and fails unless the `gatuno_ffi` unit is a cdylib alone with `lto = "fat"` and
  `panic = "unwind"`. It compiles nothing and takes a second. Tried: without
  `--crate-type cdylib` it fails with `crate types is ['cdylib', 'lib'], expected ['cdylib']`,
  and with `lto = "thin"` in the profile with `lto is 'thin', expected 'fat'`. It checks the
  condition cargo applies, not the linked file. `--unit-graph` is an unstable cargo option
  (the script sets `RUSTC_BOOTSTRAP=1` for that one command); a toolchain that drops it makes
  the check fail, not pass.
- `just native-size` checks the file: it fails when `libgatuno_ffi.so` in the APK is over
  4,650,000 bytes (arm64-v8a) or 5,100,000 (x86_64) (§6 sets it to 5,150,000 and 5,480,000 for the tree of that day).
  The chosen profile gave 4,340,424 and 4,758,960; the same profile without LTO gives 4,971,848 and 5,355,592. It is a tripwire with
  7% of room, not the budget of the next section: a new dependency will cross it, and the
  recipe says to check the guard first and then raise it by what was added.

**The bindings.** `generateUniffiKotlinRelease` reads the LTO build of the library and the
release APK assembles, so the metadata symbols survive LTO.

### A size budget in CI

Not now. Decided:

- No CI job builds the release library today, so a budget would add a release build of both
  ABIs (1 to 4 minutes on this machine, more on a runner) to every pull request.
- The number is meant to grow until the cutover: `rumqttc`, `html5ever`, `pulldown-cmark`
  and ten feature crates are not linked yet. A budget set today would be raised by most
  feature pull requests, which trains everyone to raise it.
- Until then the measurement is a recipe (`just native-size`) and this document. Add a row to
  the table below when a dependency is added or a release is cut.
- After the cutover (#488), when the dependency set is stable, the release workflow should
  print the sizes in its summary and fail on a budget with headroom over the number of that
  day. That is #667.

| Commit | arm64-v8a in the APK | x86_64 in the APK | APK | Note |
| --- | ---: | ---: | ---: | --- |
| `404da71c` | 7,547,304 | 8,651,072 | 43,346,971 | `main`, default profile |
| `404da71c` with this change | 4,340,040 | 4,758,704 | 36,236,315 | `[profile.release]` of #648 |
| `18b4aa04` | 7,548,328 | 8,651,072 | not built | `main` after #656, #658 and #661, default profile |
| `18b4aa04` with this change | 4,340,424 | 4,758,960 | 37,186,461 | built with `rustc --crate-type cdylib`, as every row below; the Kotlin of #656 added 0.95 MB to the APK |
| `27fb91be` with this change | 4,381,392 | 4,799,416 | 38,417,126 | after #664 (`tracing` and the streams in `gatuno-ffi`), #675 and #676; under the ceiling of `just native-size`, which is unchanged |
| `452a5cd3` with #378 | 4,438,096 | 4,856,632 | 38,531,814 | `gatuno-realtime` links `rumqttc` and builds its TLS configuration: +56,704 and +57,216 over the row above. Nothing calls its connect yet, so LTO still drops most of the client; the rest shows when `progress` connects (#549). Under the ceiling, which is unchanged |
| `09850d67` | 5,020,240 | 5,488,184 | 39,908,070 | `main` after the progress and downloads domains; over the ceiling of that day (4,650,000 and 5,100,000), which nobody had raised |
| `09850d67` with #666 | 4,137,584 | 4,436,232 | 37,974,758 | SQLite options, `ring`, `android_logger` and `uniffi` features (§6) |
| `a92549cd` with #666 | 4,811,120 | 5,122,184 | 39,400,166 | the same, merged with `main` (reader parsers and other crates); the ceiling is now 5,150,000 and 5,480,000 |
| `77708833` | 5,443,440 | 5,757,448 | 40,940,262 | `main` before #665 (both ABIs, no R8); over the ceilings of that row, which nobody had raised |
| `77708833` with #665 | 5,443,440 | not shipped | 10,479,518 | R8 and resource shrinking, arm64-v8a only, no `lib/<abi>` for another ABI; `classes.dex` is 2,407,324 bytes. The ceiling is now 5,500,000 for arm64-v8a, and `just native-size` fails when the APK has any other ABI |

## 5. Benchmarks

The harness is [divan](https://docs.rs/divan) 0.1.21, as a dev-dependency of the three crates
that have benchmarks. It adds four crates to `Cargo.lock` (`divan`, `divan-macros`,
`condtype`, `regex-lite`); criterion 0.8 without its default features adds fourteen. Its
attribute macro compiles under the workspace lints, `forbid(unsafe_code)` included (tried in
a scratch crate with the lint table of the workspace).

Every benchmark calls only the public API of its crate (with `test-support`, as the tests do)
and the fixtures of `gatuno-testkit`.

| File | Benchmark | What one iteration is |
| --- | --- | --- |
| `crates/capabilities/images/benches/eviction.rs` | `cover_download_into_a_full_store` | A cover store that holds N unpinned files at its cap gets one more: file and row written, the least recently used file evicted. Scripted transport, real files, in-memory index. |
| | `cover_eviction_pass_at_the_cap` | The eviction alone on the same store (`unpin` of a pin nobody holds): the running total is read, nothing is removed. Before #668 every unpinned row was read. |
| | `page_download_into_a_full_cache` | The same download for the page cache, whose bound is worked out again on every write. |
| | `page_hit` | A cached page is asked for again: key hashed, row found and marked as used. |
| `crates/capabilities/store/benches/read_through.rs` | `online_fetch_and_cache_write` | `read_through` with a fetch that is ready at once and a 4 KiB value written to the in-memory store. |
| | `offline_answer_from_the_cache` | The fetch fails as offline and the 4 KiB value is read from the store. |
| | `offline_with_nothing_cached` | The fetch fails as offline and the cache is empty: the typed offline error. |
| `crates/capabilities/http/benches/request.rs` | `get_from_the_local_mock` | One signed-in GET of a 4 KiB JSON body through reqwest to the `HttpMock` of the testkit: loopback, plain http, a kept-alive connection. |

What they are not: none runs on a device or on ARM, none has TLS or a real network, and the
store is in memory, so no number here contains a commit to flash storage. None decodes JSON
or an image: the bodies are opaque bytes, and the crates that parse a response or resize an
image are not merged yet. Those are the paths where `opt-level = "s"` is most likely to
cost something, so they need benchmarks when they land. They show the cost
of the code of this repository and how it scales, and they would show a regression in it.

### Recipes

- `just rust-bench` builds the benchmarks with the release profile and prints the timings.
  Arguments go to divan: `just rust-bench page_hit`, `just rust-bench --sample-count 500`.
- `just rust-bench-check` runs every benchmark once, as a test, with the dev profile. It is
  part of `just rust-check`, so of `just native-check` and of `ci / native-check`. It reads no
  timing: it fails when a benchmark does not compile or when an operation it measures
  fails. Every result of a benchmark goes through `gatuno_testkit::bench::counted`, and its
  `main` ends with `bench::verdict()`; without that a broken set-up would be timed and
  reported as a fast result. (Tried: with the mock route of the http benchmark changed, the
  run fails with `BenchFailed { failures: 1, first: "Status { status: 404, .. }" }`.)

No job compares a timing with a threshold. A timing on a shared runner varies by more than
any regression worth catching, so a threshold would fail at random or be too loose to mean
anything.

### Baseline

`just rust-bench` on the machine of the size measurements (16 cores, x86_64), with other
builds running: load average 6.8 at the start and 7.9 at the end. Chosen profile, `main` @
`404da71c` with this change. Per iteration:

| Benchmark | N | Fastest | Median | Slowest |
| --- | ---: | ---: | ---: | ---: |
| `get_from_the_local_mock` | | 79.09 µs | 90.1 µs | 114.4 µs |
| `cover_download_into_a_full_store` | 100 | 206.2 µs | 229.3 µs | 285.1 µs |
| | 1000 | 430.1 µs | 478.6 µs | 578.8 µs |
| `cover_eviction_pass_at_the_cap` | 100 | 29.64 µs | 30.66 µs | 44.1 µs |
| | 1000 | 226.6 µs | 236.9 µs | 403.1 µs |
| `page_download_into_a_full_cache` | 100 | 204.7 µs | 211 µs | 246 µs |
| | 1000 | 437 µs | 457.8 µs | 494.5 µs |
| `page_hit` | 100 | 20.44 µs | 20.88 µs | 27.63 µs |
| | 1000 | 60.65 µs | 61.98 µs | 76.51 µs |
| `offline_answer_from_the_cache` | | 2.675 µs | 2.736 µs | 3.633 µs |
| `offline_with_nothing_cached` | | 1.986 µs | 2.132 µs | 3.61 µs |
| `online_fetch_and_cache_write` | | 5.215 µs | 5.305 µs | 7.101 µs |

The same run with the profile of `main` (`opt-level = 3`, no LTO), taken a few minutes
earlier under a higher load (21.6 at the start, 13.8 at the end), medians: request 146.2 µs;
cover download 253.6 µs and 481.5 µs; eviction pass 29.82 µs and 236.9 µs; page download
236.1 µs and 513.1 µs; page hit 22.83 µs and 62.29 µs; read-through 4.26 µs, 1.953 µs and
4.269 µs. The two runs differ in both directions and by no more than the load does: the
request and the downloads were faster with the chosen profile, the eviction pass and the page
hit were equal within 10%, and the cache write was slower (4.3 µs to 5.3 µs). That is the
evidence that `"s"` is affordable. It is not a measurement of what `"s"` costs: for that,
run both profiles on a quiet machine, the default one with
`CARGO_PROFILE_BENCH_OPT_LEVEL=3 CARGO_PROFILE_BENCH_LTO=false CARGO_PROFILE_BENCH_CODEGEN_UNITS=16 just rust-bench`.

A third run, on `18b4aa04` with this change and the chosen profile, under a load of 16 to
26, shows what the load does: the fastest iterations stayed within 25% of the table (206 µs
and 450 µs for the cover download, 25 µs and 77 µs for the page hit), while the medians of
the request and of the page download into 1000 files were 335 µs and 890 µs. Compare fastest
with fastest when the machine is busy.

Building the benchmarks took 1 min 30 s with the chosen profile and 2 min 24 s with the
default one (under the higher load).

### What the baseline shows

- **A request** is about 0.1 ms of client, reqwest, hyper and mock on loopback. Any real
  request is dominated by the network.
- **Eviction was linear in the number of files** (fixed by #668, see below). A pass over 1000 rows costs 0.24 ms, and
  every download pays one. A full cover store is 200 MB; at 30 KB a cover that is about 6,600
  rows, so about 1.6 ms per stored cover, on a desktop CPU.
- **A page hit was linear too** (also #668): 21 µs with 100 pages and 62 µs with 1000. A hit marks the row
  as used with `(SELECT MAX(used) + 1 FROM <table>)`, and no index is on `used`, so every hit
  reads the table. It is still far below a frame, and a phone is several times slower. Both
  are #668.
- **The read-through helper** costs 2 to 5 µs over the statement it wraps.

### After #668

#668 gave each table of `gatuno-images` an index on `used` and a running total of its bytes,
made the eviction walk the recency index and stop at the first file it keeps, and compiles
each statement of the index once per connection. `cargo bench --locked -p gatuno-images
--bench eviction` (the images part of `just rust-bench`), same machine, three runs one after
the other. Load average (1 min) at the start and at the end of each run: 4.5 and 4.4 for
`main`, 3.7 and 3.7 for the first step, 3.9 and 3.9 for the branch. Another build had ended a
few minutes earlier, so the machine was not idle. Per iteration, fastest and median:

| Benchmark | N | `main` @ `ee26f402` | index and total, `cccf81f8` | with cached statements, `11a07de4` |
| --- | ---: | ---: | ---: | ---: |
| `cover_download_into_a_full_store` | 100 | 202.7 µs, 207.4 µs | 222.6 µs, 236.2 µs | 140.2 µs, 149.4 µs |
| | 1000 | 431.1 µs, 447.4 µs | 210.2 µs, 220.6 µs | 148.5 µs, 158.2 µs |
| `cover_eviction_pass_at_the_cap` | 100 | 27.69 µs, 28.87 µs | 4.947 µs, 5.008 µs | 1.445 µs, 1.482 µs |
| | 1000 | 221.5 µs, 231.4 µs | 4.938 µs, 4.982 µs | 1.464 µs, 1.496 µs |
| `page_download_into_a_full_cache` | 100 | 202.3 µs, 209.1 µs | 224 µs, 234.4 µs | 137.8 µs, 143.1 µs |
| | 1000 | 442.2 µs, 451.6 µs | 214.2 µs, 223.1 µs | 145.7 µs, 153.6 µs |
| `page_hit` | 100 | 21.4 µs, 21.94 µs | 20.27 µs, 20.96 µs | 7.389 µs, 7.586 µs |
| | 1000 | 59.64 µs, 61.04 µs | 19.97 µs, 20.26 µs | 7.568 µs, 7.802 µs |

- **Nothing grows with the number of files any more.** The hit and the eviction pass are the
  same at 100 and at 1000 files; the downloads differ by 6% to 7% between the two (149 µs
  and 158 µs for a cover, 143 µs and 154 µs for a page).
- **The index and the triggers alone made a download into a small store slower**: at 100
  files, 207 µs to 236 µs for a cover and 209 µs to 234 µs for a page, about 12% to 14%.
  Each write then maintains one more index and runs two triggers, and each statement was
  compiled on every call, trigger programs included.
- **Compiling each statement once took that back and more**: with `prepare_cached` a
  download into 100 files is 149 µs and 143 µs, about 30% below `main`, and a hit is 7.6 µs
  where it was 22 µs. The page cache also stopped reading pins, which it cannot have. The
  cache of a connection holds 16 statements (the default of rusqlite); a store runs 7 on a
  hit and a download, so the two stores fit unless the cover store is also summing its pins.
- The store is in memory in these benchmarks, so the extra index page a commit writes to
  flash is not in the numbers.

## 6. Dependency features (#666)

Measured with `just native-size` on `main` @ `09850d67` (it holds the crates and dependencies
added since §2: `rumqttc`, the progress and downloads domains, and more), each row after the
rows above it, same toolchain as the top of this document. Bytes of `libgatuno_ffi.so` in the
APK; "step" is the change from the row above.

| Step | arm64-v8a | step | x86_64 | step | APK |
| --- | ---: | ---: | ---: | ---: | ---: |
| `09850d67`, nothing changed | 5,020,240 | | 5,488,184 | | 39,908,070 |
| SQLite without FTS3, FTS5, R-Tree, `dbstat` and `soundex` | 4,717,048 | -303,192 (-6.0%) | 5,190,744 | -297,440 (-5.4%) | 39,301,862 |
| `ring` in place of aws-lc | 4,144,752 | -572,296 (-12.1%) | 4,441,480 | -749,264 (-14.4%) | 37,991,142 |
| `android_logger` without `regex` | 4,138,480 | -6,272 (-0.2%) | 4,434,952 | -6,528 (-0.1%) | 37,974,758 |
| `uniffi` without `cargo-metadata` | 4,137,584 | -896 | 4,436,232 | +1,280 | 37,974,758 |
| **Total** | | **-882,656 (-17.6%)** | | **-1,051,952 (-19.2%)** | **-1,933,312 (-4.8%)** |

The tree before this change was already over the ceiling of `just native-size` (5,020,240
against 4,650,000), which was set for the tree of §4 and not raised as the crates came in. It
is now 5,150,000 (arm64-v8a) and 5,480,000 (x86_64): 7% over the library of this change merged with
`main` at `a92549cd` (4,811,120 and 5,122,184; the +673,536 and +685,952 over the table are the
crates `main` gained meanwhile, the reader's HTML and Markdown parsers among them, not measured
separately), as the ceiling of §4 was 7% over its number. The APK did not shrink as much as the libraries, because the dex and the
resources are untouched (#665).

### SQLite: done

The store uses no full-text search, R-Tree, `dbstat` virtual table or `soundex()` (nothing in
`crates/` creates a virtual table), and the search of the app is the server's (the parity
checklists have no offline search row). `LIBSQLITE3_FLAGS` in `.cargo/config.toml` (`[env]`,
read by cargo from the workspace root, so by the Gradle task, `just`, the tests and CI alike)
takes the five off with `-U` flags that come after the `-D` ones of `libsqlite3-sys`.
Kept: JSON (compiled in by SQLite itself), `STAT4` and column metadata, because they change
the query planner and the statement API and nothing measured them as large. The compile
options are a test, `crates/capabilities/store/tests/compile_options.rs`: the options are off,
`CREATE VIRTUAL TABLE ... USING fts5` fails, and the two options the store relies on are on.
A feature that needs FTS5 takes `-USQLITE_ENABLE_FTS5` out of the file in its own change, and
adds a row here with what it costs (the 303 KB above are the five together; FTS5 alone was not
measured).

### TLS provider: done, with two limits

The release build has one provider, `ring`:

- `reqwest` is built with `rustls-no-provider` (it keeps `rustls-platform-verifier`, so every
  certificate is still checked by the platform verifier); `rumqttc` with
  `use-rustls-no-provider`; the workspace `rustls` has the `ring` feature.
- `gatuno-realtime` already handed its provider over by value (`ClientConfig::builder_with_provider`)
  and now passes `rustls::crypto::ring::default_provider()`. `gatuno-http` installs `ring` as the
  process default once (`install_provider` in `transport.rs`) before it builds a client, because
  reqwest takes the default and panics when there is none. An already installed provider is left
  alone. Only `gatuno-http` builds a reqwest client; `gatuno-testkit` does the same for the
  samples that call reqwest directly.
- The trust rules did not change: `clippy.toml` (`disallowed-methods`, `disallowed-types`) is
  untouched and `just rust-verifier-guard` passes (one `rustls-platform-verifier`, one `rustls`).
  The tests use `ring` as well (`tokio-rustls` of `gatuno-testkit`), so the tree has one provider
  and `aws-lc-sys` is no longer in `Cargo.lock`.
- `just rust-feature-guard` fails when aws-lc comes back: the `aws-lc-rs` and `aws_lc_rs` features of
  `rustls`, `tokio-rustls` and `hyper-rustls`, or the crates `aws-lc-sys`, `aws-lc-rs` and
  `aws-lc-fips-sys`, in the release build or in the build with every feature of `gatuno-ffi`
  (tried: with `aws-lc-rs` added to the `rustls` features it reports eight findings and exits 1).

What `ring` does not do, and what it costs: it offers no post-quantum hybrid key exchange
(`X25519MLKEM768`), so TLS 1.3 handshakes are classical, and it does not verify P-521
certificate signatures (P-256 and P-384 are fine). A server certificate is chosen by the person
who hosts it, so a self-hosted Gatuno server behind a P-521 certificate would be refused; none of
the usual issuers (Let's Encrypt and others) signs with it. That is the reason not to take this
lightly, and the reason the decision is written down: if it turns out to matter, the way back is
the `aws-lc-rs` features and the three crate bans of the guard, one commit. Two set-ups of TLS
are not kept: there is one provider, in both crates.

### `android_logger` and `uniffi`: done, small

- `android_logger` without its `regex` feature is 6,272 bytes smaller (arm64-v8a), not the 54 KB
  of §3: the LTO drops most of the filter parser that nothing calls. It still removes
  `regex-automata` from the Android build, and the app sets no logcat filter.
- `uniffi` without `cargo-metadata` (with `macro-scaffolding`, the other default feature) is
  no bytes, as expected, and takes `cargo_metadata` out of the build of every ABI. The
  bindings generator (`crates/uniffi-bindgen`, `uniffi` with `cli`) resolves its own features and
  builds as before.

### Debug info: decided, not changed

The release profile keeps no debug info, and no `debug` or `split-debuginfo` is set until a
crash reporter exists: there is nowhere to upload a symbol file to, and a native backtrace from
a device is addresses and exported names, as before and as `main` had it. When a reporter is
added, its issue does this: `debug = "line-tables-only"` and `split-debuginfo = "packed"` in
`[profile.release]` (the symbols stay out of the stripped library that the APK ships), and the
release workflow archives the symbol file per release beside the APK (#667). Both settings
leave the code unchanged, so the library in the APK stays the same size; the size of the symbol
file is measured then.

## 7. Follow-up issues

| Issue | Finding |
| --- | --- |
| #665 | Done, see the last rows of §4: R8 and resource shrinking, arm64-v8a only. Found: the release APK is not minified (23 MB of dex), ships x86_64 beside arm64-v8a (8.8 MB before this change, 4.9 MB after) and ships `libjnidispatch.so` for five ABIs the app does not build for (0.65 MB). |
| #666 | Done, see §6: the SQLite compile options, aws-lc against `ring`, the `regex` feature of `android_logger`, the `cargo-metadata` feature of `uniffi`, and the debug-info decision. `opt-level = 3` for SQLite alone was not measured: SQLite is a small share of the time of the app (the core waits on the disk and the network), and the C code takes the level of the profile through `cc`. |
| #667 | Size report and budget in the release workflow, after the cutover. |
| #668 | `gatuno-images`: an index on `used`, so that a hit and an eviction pass do not read the whole table. |
