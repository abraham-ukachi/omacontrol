#!/usr/bin/env sh
# Deploy the OmaControl Blood site to Vercel (production):
#   web/blood/dist  -> project omacontrol  (https://omacontrol.vercel.app)
#
# Needs VERCEL_TOKEN in the environment (Vercel account token).
set -eu

: "${VERCEL_TOKEN:?Set VERCEL_TOKEN (Vercel account token) first.}"
cd "$(dirname "$0")"

VERCEL="${VERCEL_BIN:-vercel}"

echo "== Deploying blood/dist -> omacontrol"
"$VERCEL" deploy blood/dist --prod --yes --create-if-missing \
  --project omacontrol --token "$VERCEL_TOKEN"
