#!/bin/sh
set -eu
cd "$(dirname "$0")"
umask 077
mkdir -p .local

scratch=$(mktemp .local/key.XXXXXX)
trap 'rm -f "$scratch"' EXIT
if [ ! -f .local/signing-secret ]; then
    openssl rand -hex 32 > "$scratch"
    # Keep the first signing secret if two launchers start together.
    ln "$scratch" .local/signing-secret || test -s .local/signing-secret
    rm -f "$scratch"
    scratch=$(mktemp .local/key.XXXXXX)
fi
ARCANUM_AUTH_SECRET=$(cat .local/signing-secret)
export ARCANUM_AUTH_SECRET
cargo run --locked --quiet -- issue-key > "$scratch"
mv "$scratch" .local/token
printf 'Starting Runbook Search on http://127.0.0.1:8080\n'
exec cargo run --locked --quiet
