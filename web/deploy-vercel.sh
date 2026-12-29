#!/usr/bin/env sh
# Deploy the three OmaControl sites to Vercel (production):
#   web/site        -> project omacontrol-site   (plain static site)
#   web/blood/dist  -> project omacontrol-blood  (Blood static site)
#   web/next        -> project omacontrol-next   (Next.js static export)
#
# Needs VERCEL_TOKEN in the environment (Vercel account token).
set -eu

: "${VERCEL_TOKEN:?Set VERCEL_TOKEN (Vercel account token) first.}"
cd "$(dirname "$0")"

VERCEL="${VERCEL_BIN:-vercel}"

deploy() { # <dir> <project>
  echo "== Deploying $1 -> $2"
  "$VERCEL" deploy "$1" --prod --yes --create-if-missing \
    --project "$2" --token "$VERCEL_TOKEN"
}

deploy site omacontrol-site
deploy blood/dist omacontrol-blood
deploy next omacontrol-next
