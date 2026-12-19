#!/usr/bin/env bash
# Android build tools for CI (rust.yml, offline.yml). Source scripts/env.sh first.
# Installs SDK packages into $ANDROID_HOME and Gradle into .tmp; runs nothing else.
set -euo pipefail
rustup toolchain install
rustup target add aarch64-linux-android x86_64-linux-android
"$ANDROID_HOME/cmdline-tools/latest/bin/sdkmanager" \
  "ndk;28.2.13676358" "platforms;android-36" "build-tools;36.0.0"
curl -fsSL --retry 3 https://services.gradle.org/distributions/gradle-9.1.0-bin.zip -o .tmp/gradle.zip
echo "a17ddd85a26b6a7f5ddb71ff8b05fc5104c0202c6e64782429790c933686c806  .tmp/gradle.zip" | sha256sum -c -
unzip -q .tmp/gradle.zip -d .tmp
