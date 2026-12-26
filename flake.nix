{
  description = "Gatuno app development environment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixpkgs-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    jaoppb-tools = {
      url = "github:jaoppb/tools/v0.5.0";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.flake-utils.follows = "flake-utils";
    };
  };

  outputs =
    {
      self,
      nixpkgs,
      flake-utils,
      jaoppb-tools,
      rust-overlay,
      ...
    }:
    flake-utils.lib.eachSystem
      [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ]
      (
        system:
        let
          pkgs = import nixpkgs {
            inherit system;
            overlays = [ rust-overlay.overlays.default ];
            config = {
              allowUnfree = true;
              android_sdk.accept_license = true;
            };
          };

          # rust-toolchain.toml is the single version pin for the Rust toolchain.
          rustToolchain = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;

          # Gradle files in android/ target Java 17.
          jdk = pkgs.jdk17;

          # Gradle asks for the NDK in `flutter.ndkVersion`, which Flutter
          # hard-codes in this file. The Nix store is read-only, so Gradle cannot
          # install a missing NDK itself. Reading the version from the Flutter SDK
          # the shell ships (import-from-derivation) keeps the NDK in sync when
          # flake.lock bumps Flutter. If Flutter moves the constant, fail loudly
          # rather than ship an NDK that Gradle will reject.
          flutterNdkFile = "${pkgs.flutter.unwrapped}/packages/flutter_tools/gradle/src/main/kotlin/FlutterExtension.kt";
          flutterNdkPattern = ''[[:space:]]*val ndkVersion: String = "([0-9]+\.[0-9]+\.[0-9]+)".*'';
          flutterNdkMatches = builtins.filter (m: m != null) (
            map (builtins.match flutterNdkPattern) (
              pkgs.lib.splitString "\n" (builtins.readFile flutterNdkFile)
            )
          );
          flutterNdkVersion =
            if builtins.length flutterNdkMatches == 1 then
              builtins.head (builtins.head flutterNdkMatches)
            else
              throw ''
                flake.nix: expected exactly one line matching
                  ${flutterNdkPattern}
                in ${flutterNdkFile}, found ${toString (builtins.length flutterNdkMatches)}.
                Flutter moved its NDK version constant: update flutterNdkPattern, or
                set ndkVersions to the value of `flutter.ndkVersion` by hand.
              '';

          # Flutter's doctor checks every license (the native composition reuses the
          # list so both SDKs accept the same set) sdkmanager knows about.
          # List = repo.json licenses in nixpkgs androidenv minus the default
          # android-sdk-license; refresh it when `flutter doctor` reports
          # unaccepted licenses.
          androidLicenses = [
            "android-googletv-license"
            "android-googlexr-license"
            "android-sdk-arm-dbt-license"
            "android-sdk-preview-license"
            "google-gdk-license"
            "intel-android-extra-license"
            "intel-android-sysimage-license"
            "microxr-sysimage-license"
            "mips-android-sysimage-license"
          ];

          androidComposition = pkgs.androidenv.composeAndroidPackages {
            platformVersions = [
              "34"
              "35"
              "36"
            ];
            buildToolsVersions = [
              "34.0.0"
              "35.0.0"
              "36.0.0"
            ];
            extraLicenses = androidLicenses;
            includeNDK = true;
            ndkVersions = [ flutterNdkVersion ];
            # CMake for plugins with native code (e.g. jni). They leave the version
            # to the Android Gradle Plugin, whose default is 3.22.1 for the AGP in
            # android/settings.gradle.kts (8.11.1). Re-check when bumping AGP.
            includeCmake = true;
            cmakeVersions = [ "3.22.1" ];
            includeEmulator = false;
            includeSystemImages = false;
          };
          androidSdk = androidComposition.androidsdk;
          androidSdkRoot = "${androidSdk}/libexec/android-sdk";

          # SDK for the native (Rust + Compose) stack. Unlike androidComposition it
          # pins the NDK literally, so it does not depend on pkgs.flutter (and its
          # import-from-derivation) and the native stack picks its own NDK.
          # Bump it together with the native stack's Gradle `ndkVersion` (#345).
          nativeNdkVersion = "29.0.14206865";
          nativeAndroidArgs = {
            # Keep both in step with COMPILE_SDK and BUILD_TOOLS in
            # android-native/build-logic/src/main/kotlin/Sdk.kt: the store is read-only,
            # so AGP cannot download another version.
            platformVersions = [ "36" ];
            buildToolsVersions = [ "36.0.0" ];
            # The obsolete `tools` package (monitor, old sdkmanager) brings a JDK 8.
            toolsVersion = null;
            extraLicenses = androidLicenses;
            includeCmake = false;
            includeEmulator = false;
            includeSystemImages = false;
          };
          # nixpkgs gives the build-tools a 32-bit ncurses 5 that its binary cache lacks:
          # every CI job compiled it for a minute and no binary of version 36 links to it.
          # autoPatchelf fails the build if one ever does.
          nativeAndroidenv =
            (pkgs.extend (
              _: prev: {
                pkgsi686Linux = prev.pkgsi686Linux // {
                  ncurses5 = null;
                };
              }
            )).androidenv;
          nativeAndroidSdk = (nativeAndroidenv.composeAndroidPackages nativeAndroidArgs).androidsdk;
          nativeSdkRoot = "${nativeAndroidSdk}/libexec/android-sdk";

          # The NDK, outside the SDK: cargo-ndk finds it through ANDROID_NDK_HOME and
          # Gradle does not use it. The archive is the one nixpkgs pins. Its package is not
          # used because it took 2 to 3 minutes of each CI job: it writes the tree twice,
          # patches each binary up to three times and adds a JDK 21 for `ndk-build`.
          nixpkgsNdk =
            (pkgs.androidenv.composeAndroidPackages (
              nativeAndroidArgs
              // {
                includeNDK = true;
                ndkVersions = [ nativeNdkVersion ];
              }
            )).ndk-bundle;
          nativeNdkRoot = pkgs.stdenvNoCC.mkDerivation {
            pname = "android-ndk";
            version = nativeNdkVersion;
            inherit (nixpkgsNdk) src meta;
            nativeBuildInputs = [
              pkgs.unzip
            ]
            ++ pkgs.lib.optional pkgs.stdenv.hostPlatform.isLinux pkgs.autoPatchelfHook;
            buildInputs = pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux [
              pkgs.zlib
              (pkgs.lib.getLib pkgs.stdenv.cc.cc)
            ];
            autoPatchelfIgnoreMissingDeps = [ "*" ];
            dontUnpack = true;
            # Left out, 1 GB of the 2.5: tools for editors, debugging and profiling, which no
            # build runs. A build that needs one fails on the missing file: take it off the list.
            installPhase = ''
              mkdir $out
              unzip -q $src -d $out -x \
                '*/simpleperf/*' '*/shader-tools/*' '*/prebuilt/*/musl/*' '*/prebuilt/*/python3/*' \
                '*/bin/clangd' '*/bin/clang-check' '*/bin/clang-scan-deps' '*/bin/clang-tidy' \
                '*/bin/llvm-bolt' '*/bin/lldb*' '*/lib/liblldb*' '*/lib/libclang-cpp.*'
              mv $out/*/* $out/
              rmdir $out/android-ndk-*
            ''
            # The host tools only; the libraries for Android stay as they are.
            + pkgs.lib.optionalString pkgs.stdenv.hostPlatform.isLinux ''
              autoPatchelf --no-recurse $out/toolchains/llvm/prebuilt/linux-x86_64/{bin,lib}
            '';
            dontFixup = true;
          };

          # For the job that runs no Android build: the pinned toolchain without the
          # standard libraries of the Android targets.
          hostRustToolchain = rustToolchain.override { targets = [ ]; };

          # `tools` for CI. Its flake package compiles it, and runs its tests, in every
          # run (3.5 minutes); this is the binary of the same release, which
          # .github/workflows/tools.yml already uses. A bump of the input fails here
          # until the hash is updated. Other systems keep the flake package.
          flakeTools = jaoppb-tools.packages.${system}.tools;
          ciTools =
            if system != "x86_64-linux" then
              flakeTools
            else
              pkgs.stdenvNoCC.mkDerivation {
                pname = "tools-bin";
                inherit (flakeTools) version;
                src = pkgs.fetchurl {
                  url = "https://github.com/jaoppb/tools/releases/download/v${flakeTools.version}/tools-v${flakeTools.version}-x86_64-unknown-linux-gnu.tar.gz";
                  hash = "sha256-6inBhOXnoCqnQPwLAgzTFfX/Lw9zEvnrMcHayHcqw7Y=";
                };
                sourceRoot = ".";
                nativeBuildInputs = [ pkgs.autoPatchelfHook ];
                buildInputs = [ (pkgs.lib.getLib pkgs.stdenv.cc.cc) ];
                installPhase = "install -Dm755 tools $out/bin/tools";
              };

          # Emulator and one system image, kept apart from the build SDK above:
          # nixpkgs adds an image per platform version, so reusing that
          # composition would pull three. Only the `emulator` shell evaluates it.
          # The Android Gradle Plugin does not need it; `just avd` and
          # `just emulator` point the emulator tools at it.
          emulatorApi = "35";
          emulatorAbi = if pkgs.stdenv.hostPlatform.isAarch64 then "arm64-v8a" else "x86_64";
          emulatorComposition = pkgs.androidenv.composeAndroidPackages {
            platformVersions = [ emulatorApi ];
            # The build uses the other SDK: no build-tools, CMake or `tools` here
            # (nixpkgs adds the latest of each by default).
            buildToolsVersions = [ ];
            toolsVersion = null;
            includeCmake = false;
            includeEmulator = true;
            includeSystemImages = true;
            systemImageTypes = [ "google_apis" ];
            abiVersions = [ emulatorAbi ];
            extraLicenses = androidLicenses;
          };
          emulatorSdkRoot = "${emulatorComposition.androidsdk}/libexec/android-sdk";
        in
        {
          devShells.default = pkgs.mkShell {
            packages = [
              pkgs.flutter
              jdk
              androidSdk
              pkgs.just
              rustToolchain
              pkgs.cargo-ndk
              pkgs.lefthook
              pkgs.python3
              jaoppb-tools.packages.${system}.tools
            ];

            JAVA_HOME = jdk.home;
            ANDROID_HOME = androidSdkRoot;
            ANDROID_SDK_ROOT = androidSdkRoot;
            # cargo-ndk reads this: the NDK of the native stack. Flutter and Gradle keep
            # the SDK above with its own (`flutter build apk --debug` still builds with it set).
            ANDROID_NDK_HOME = nativeNdkRoot;
          };

          # Lean shell for CI analyze/test: Flutter only (Dart ships with it). Nix evaluates
          # `let` bindings lazily, so this does not touch androidSdk or the NDK
          # import-from-derivation above.
          devShells.ci = pkgs.mkShell {
            packages = [ pkgs.flutter ];
          };

          # Native stack shell: Rust toolchain, cargo-ndk, JDK 17 and its own Android
          # SDK/NDK. No Flutter. It runs all of `just native-check`; the CI jobs use the
          # `ci-native-*` shells below, each with what its recipes need, because a job
          # sets its shell up from nothing (docs/reports/ci-latency.md).
          devShells.ci-native = pkgs.mkShell {
            packages = [
              rustToolchain
              pkgs.cargo-ndk
              pkgs.just
              # `just design-tokens` runs `tools design check`
              jaoppb-tools.packages.${system}.tools
              # tool/check-no-android-process.sh
              pkgs.python3
              jdk
              nativeAndroidSdk
            ];

            JAVA_HOME = jdk.home;
            ANDROID_HOME = nativeSdkRoot;
            ANDROID_SDK_ROOT = nativeSdkRoot;
            ANDROID_NDK_HOME = nativeNdkRoot;
          };

          # `just rust-check-static design-tokens`: clippy for Android needs the NDK, not
          # the rest of the SDK.
          devShells.ci-native-rust-static = pkgs.mkShell {
            packages = [
              rustToolchain
              pkgs.cargo-ndk
              pkgs.just
              ciTools
              pkgs.python3
            ];

            ANDROID_NDK_HOME = nativeNdkRoot;
          };

          # `just rust-check-test`: host tests only.
          devShells.ci-native-rust-test = pkgs.mkShell {
            packages = [
              hostRustToolchain
              pkgs.just
              pkgs.python3
            ];
          };

          # `just kotlin-lint` and `just licences-check`: Gradle without the Rust core.
          devShells.ci-native-kotlin-lint = pkgs.mkShellNoCC {
            packages = [
              pkgs.just
              pkgs.python3
              jdk
              nativeAndroidSdk
            ];

            JAVA_HOME = jdk.home;
            ANDROID_HOME = nativeSdkRoot;
            ANDROID_SDK_ROOT = nativeSdkRoot;
          };

          # The Gradle builds that compile the Rust core: `ci-native` without `tools`.
          devShells.ci-native-android = pkgs.mkShell {
            packages = [
              rustToolchain
              pkgs.cargo-ndk
              pkgs.just
              pkgs.python3
              jdk
              nativeAndroidSdk
            ];

            JAVA_HOME = jdk.home;
            ANDROID_HOME = nativeSdkRoot;
            ANDROID_SDK_ROOT = nativeSdkRoot;
            ANDROID_NDK_HOME = nativeNdkRoot;
          };

          # `nix develop .#ci-native-emulator`: the `ci-native-android` packages and variables
          # plus the emulator variables, for `just avd`, `just emulator` and
          # `just native-instrumented`. No Flutter, so it avoids the
          # import-from-derivation the `emulator` shell inherits from the default
          # shell. #527 renames it with the other CI names.
          devShells.ci-native-emulator = pkgs.mkShell {
            inputsFrom = [ self.devShells.${system}.ci-native-android ];
            EMULATOR_SDK_ROOT = emulatorSdkRoot;
            EMULATOR_SYSTEM_IMAGE = "system-images;android-${emulatorApi};google_apis;${emulatorAbi}";
          };

          # `just avd`, `just emulator` and `just native-instrumented-apks`: the emulator and
          # its adb, with no build SDK, NDK or Rust. The tests come as APKs.
          devShells.ci-native-emulator-run = pkgs.mkShellNoCC {
            packages = [
              pkgs.just
              pkgs.python3
              jdk
              emulatorComposition.androidsdk
            ];

            JAVA_HOME = jdk.home;
            EMULATOR_SDK_ROOT = emulatorSdkRoot;
            EMULATOR_SYSTEM_IMAGE = "system-images;android-${emulatorApi};google_apis;${emulatorAbi}";
          };

          # `nix develop .#emulator`: the default shell plus a headless emulator,
          # for `just avd`, `just emulator` and `just screenshot`. Kept separate so
          # the default and CI shells do not download the emulator or the image.
          devShells.emulator = pkgs.mkShell {
            inputsFrom = [ self.devShells.${system}.default ];
            EMULATOR_SDK_ROOT = emulatorSdkRoot;
            EMULATOR_SYSTEM_IMAGE = "system-images;android-${emulatorApi};google_apis;${emulatorAbi}";
          };

          formatter = pkgs.nixfmt;
        }
      );
}
