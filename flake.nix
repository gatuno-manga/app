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
          nativeAndroidComposition = pkgs.androidenv.composeAndroidPackages {
            platformVersions = [
              "35"
              "36"
            ];
            # Keep in step with BUILD_TOOLS in android-native/build-logic/Sdk.kt: the
            # store is read-only, so AGP cannot download another version.
            buildToolsVersions = [
              "35.0.0"
              "36.0.0"
            ];
            extraLicenses = androidLicenses;
            includeNDK = true;
            ndkVersions = [ nativeNdkVersion ];
            includeCmake = false;
            includeEmulator = false;
            includeSystemImages = false;
          };
          nativeSdkRoot = "${nativeAndroidComposition.androidsdk}/libexec/android-sdk";
          nativeNdkRoot = "${nativeSdkRoot}/ndk/${nativeNdkVersion}";

          # Emulator and one system image, kept apart from the build SDK above:
          # nixpkgs adds an image per platform version, so reusing that
          # composition would pull three. Only the `emulator` shell evaluates it.
          # The Android Gradle Plugin does not need it; `just avd` and
          # `just emulator` point the emulator tools at it.
          emulatorApi = "35";
          emulatorAbi = if pkgs.stdenv.hostPlatform.isAarch64 then "arm64-v8a" else "x86_64";
          emulatorComposition = pkgs.androidenv.composeAndroidPackages {
            platformVersions = [ emulatorApi ];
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
            # cargo-ndk reads this. It points into the native SDK on purpose, so the
            # default shell holds two SDK roots; Flutter and Gradle keep the SDK
            # above (`flutter build apk --debug` still builds with it set).
            ANDROID_NDK_HOME = nativeNdkRoot;
          };

          # Lean shell for CI analyze/test: Flutter only (Dart ships with it). Nix evaluates
          # `let` bindings lazily, so this does not touch androidSdk or the NDK
          # import-from-derivation above.
          devShells.ci = pkgs.mkShell {
            packages = [ pkgs.flutter ];
          };

          # Native stack CI shell: Rust toolchain, cargo-ndk, JDK 17 and its own
          # Android SDK/NDK. No Flutter.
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
              nativeAndroidComposition.androidsdk
            ];

            JAVA_HOME = jdk.home;
            ANDROID_HOME = nativeSdkRoot;
            ANDROID_SDK_ROOT = nativeSdkRoot;
            ANDROID_NDK_HOME = nativeNdkRoot;
          };

          # `nix develop .#ci-native-emulator`: the `ci-native` packages and variables
          # plus the emulator variables, for `just avd`, `just emulator` and
          # `just native-instrumented` in CI. No Flutter, so it avoids the
          # import-from-derivation the `emulator` shell inherits from the default
          # shell. #527 renames it with the other CI names.
          devShells.ci-native-emulator = pkgs.mkShell {
            inputsFrom = [ self.devShells.${system}.ci-native ];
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
