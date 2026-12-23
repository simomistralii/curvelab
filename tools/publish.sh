#!/bin/bash
# Publish Curve Lab: create the repo, push, set the two Actions secrets, verify.
# The token is read from the environment and never written anywhere.
#   GITHUB_TOKEN=... ./tools/publish.sh
set -euo pipefail
: "${GITHUB_TOKEN:?set GITHUB_TOKEN to a token with repo and workflow scope}"
OWNER="${OWNER:-simomistralii}"
REPO="${REPO:-curvelab}"
cd "$(dirname "$0")/.."
export GH_TOKEN="$GITHUB_TOKEN"

KS_B64_FILE="${KS_B64_FILE:-/downloads/curvelab-keystore.b64}"
[ -s "$KS_B64_FILE" ] || { echo "missing base64 keystore at $KS_B64_FILE" >&2; exit 1; }
[ -s keystore.properties ] || { echo "missing keystore.properties (needed for the password)" >&2; exit 1; }
KS_PASS="$(grep '^storePassword=' keystore.properties | cut -d= -f2-)"

echo "== creating $OWNER/$REPO if needed =="
if gh repo view "$OWNER/$REPO" >/dev/null 2>&1; then
  echo "repo exists"
else
  gh repo create "$OWNER/$REPO" --public \
    --description "Curve Lab: secp256k1, addresses, toy attacks and timing, on Android" \
    --source=. --remote=origin
fi

echo "== pushing =="
# let gh supply the credential so no token is ever written into a remote URL
gh auth setup-git
git remote get-url origin >/dev/null 2>&1 || git remote add origin "https://github.com/$OWNER/$REPO.git"
git branch -M main
git push -u origin main

echo "== setting secrets =="
gh secret set KEYSTORE_B64 --repo "$OWNER/$REPO" --body "$(cat "$KS_B64_FILE")"
gh secret set KEYSTORE_PASSWORD --repo "$OWNER/$REPO" --body "$KS_PASS"

echo "== verifying (names only) =="
gh secret list --repo "$OWNER/$REPO"
