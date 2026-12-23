#!/bin/bash
# Run only after tools/publish.sh has verified both secrets exist on the repo.
set -euo pipefail
cd "$(dirname "$0")/.."
rm -f .signing/keystore.password
rm -f /downloads/curvelab-keystore.b64
echo "removed the plaintext password file and the base64 copy"
echo "kept: .signing/curvelab-release.jks (needed to build locally)"
echo "note: keystore.properties still holds the password for local release builds;"
echo "      delete it too once CI signing is the only path you want."
