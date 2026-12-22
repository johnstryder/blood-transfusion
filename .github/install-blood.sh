#!/bin/sh
# Installs the Blood release this project is written for, from its own installer at a fixed commit.
set -eu
curl -fsSL --retry 3 -o "$RUNNER_TEMP/install-blood.sh" \
  https://raw.githubusercontent.com/anomalyco/blood/f8bd5f6fe8036e5e528efbf31e5be1df2e89c2f3/tools/install/install.sh
sh "$RUNNER_TEMP/install-blood.sh" --version 0.0.19
echo "$HOME/.blood/bin" >> "$GITHUB_PATH"
