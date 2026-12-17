#!/usr/bin/env bash
# Verify the same signed subject list both after building and before publishing.
set -euo pipefail
cd packages
shopt -s nullglob
files=(*.exe *.dmg *.deb *.rpm)
[[ ${#files[@]} == 13 ]] || { echo 'Expected 13 installers'; exit 1; }
test -s BitRaster-provenance.jsonl
for installer in "${files[@]}"; do
    gh attestation verify "$installer" --bundle BitRaster-provenance.jsonl \
        --repo "$GITHUB_REPOSITORY" --source-digest "$GITHUB_SHA" \
        --signer-workflow "$GITHUB_REPOSITORY/.github/workflows/desktop.yml"
done
