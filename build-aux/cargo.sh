#!/bin/sh

set -eu

# Meson would only read these during setup.
export CARGO_HOME="${CARGO_HOME:-$BUILD_ROOT/cargo-home}"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$BUILD_ROOT/cargo-target}"

output=$1
shift
cargo "$@"

if [ -n "$output" ]; then
    cp "$CARGO_TARGET_DIR/$PROFILE_DIR/netsleuth" "$output"
fi
