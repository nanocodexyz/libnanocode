#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
repository=$(sed -n 's/.*"repository": "\(.*\)".*/\1/p' sdk-revision.json)
revision=$(sed -n 's/.*"revision": "\(.*\)".*/\1/p' sdk-revision.json)
if [[ ! -d ../nanocodex ]]; then git clone "$repository" ../nanocodex; fi
git -C ../nanocodex fetch --quiet origin "$revision"
git -C ../nanocodex checkout --quiet --detach "$revision"
echo "../nanocodex at $revision"
