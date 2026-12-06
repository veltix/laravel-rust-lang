#!/usr/bin/env bash
# Checks that laravel-rust-lang compiles for each way an application can enable database support,
# with and without its default `fmt` feature.
set -euo pipefail
cd "$(dirname "$0")"
for features in "" "lang-fmt" "app-database" "lang-database" "app-database,lang-database" \
    "app-driver-lang-database" "app-driver-lang-database,lang-fmt"; do
    echo "== compat: features [${features:-none}]"
    cargo check --quiet --features "$features"
done
