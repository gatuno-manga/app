#!/usr/bin/env bash
# Proves that adding a Kotlin feature module edits no shared file (#331 decision 2, #348).
#
# Copies the working tree (tracked and untracked files, without build output) to a temp
# directory, adds a throwaway module `features/zz-sample` made only of its own files, and
# checks that Gradle picks it up with no other edit: :app depends on it and the shared
# contract test passes in it (ServiceLoader finds its entry, id equals the directory).
#
# Rust is the one exception: Cargo cannot glob dependencies, so a new Rust feature crate
# also edits the workspace and crates/ffi (see CONTRIBUTING.md, "Adding a feature").
#
# usage: tool/check-feature-discovery.sh
set -euo pipefail

repo="$(git rev-parse --show-toplevel)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

git -C "$repo" ls-files -z --cached --others --exclude-standard \
    | tar -C "$repo" --null --ignore-failed-read -T - -cf - \
    | tar -C "$work" -xf -

sample="$work/android-native/features/zz-sample"
kotlin="$sample/src/main/kotlin/com/gatuno/features/zzsample"
mkdir -p "$kotlin" "$sample/src/main/res/values" "$sample/src/main/resources/META-INF/services"
cp "$repo/android-native/features/books/build.gradle.kts" "$sample/build.gradle.kts"
cp "$repo/android-native/features/books/src/main/AndroidManifest.xml" "$sample/src/main/AndroidManifest.xml"
cat > "$sample/src/main/res/values/strings.xml" <<'XML'
<?xml version="1.0" encoding="utf-8"?>
<resources>
    <string name="zz_sample_title">Sample</string>
</resources>
XML
cat > "$kotlin/ZzSampleFeature.kt" <<'KT'
package com.gatuno.features.zzsample

import com.gatuno.featureapi.FeatureEntry
import com.gatuno.featureapi.PlaceholderFeature

class ZzSampleFeature :
    FeatureEntry by PlaceholderFeature(
        id = "zz-sample",
        titleRes = R.string.zz_sample_title,
    )
KT
echo "com.gatuno.features.zzsample.ZzSampleFeature" \
    > "$sample/src/main/resources/META-INF/services/com.gatuno.featureapi.FeatureEntry"

cd "$work/android-native"
if ! ./gradlew --no-daemon -q :app:dependencies --configuration debugRuntimeClasspath \
    | grep -q ':features:zz-sample'; then
    echo ":app does not depend on :features:zz-sample: discovery is broken." >&2
    exit 1
fi
./gradlew --no-daemon -q :features:zz-sample:testDebugUnitTest
echo "ok: a new feature module needed no shared-file edit."
