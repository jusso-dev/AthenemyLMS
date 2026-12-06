#!/usr/bin/env bash
# Build the image on the homelab Docker host and (re)start the stack.
# Usage: deploy/homelab/deploy.sh [--seed]
set -euo pipefail

HOST=${ATHENEMY_HOST:-homelab}
REMOTE_DIR=${ATHENEMY_REMOTE_DIR:-apps/athenemy}
TAG=$(git rev-parse --short HEAD)
ROOT=$(git rev-parse --show-toplevel)

echo "Syncing source to $HOST:$REMOTE_DIR"
ssh "$HOST" "mkdir -p $REMOTE_DIR/src"
rsync -az --delete \
  --exclude target --exclude node_modules --exclude public/build --exclude public/hot \
  --exclude .env --exclude 'storage/app/*' --exclude 'storage/logs/*' --exclude .git \
  --exclude test-results --exclude 'deploy/homelab/.env' \
  "$ROOT/" "$HOST:$REMOTE_DIR/src/"
rsync -az "$ROOT/deploy/homelab/compose.yaml" "$HOST:$REMOTE_DIR/compose.yaml"

ssh "$HOST" bash -s -- "$REMOTE_DIR" "$TAG" "${1:-none}" <<'REMOTE'
set -euo pipefail
dir=$1; tag=$2; seed=$3
cd "$dir"
if [ ! -f .env ]; then
  echo "Missing $dir/.env — copy deploy/homelab/.env.example and fill in secrets first." >&2
  exit 1
fi
DOCKER_BUILDKIT=1 docker build -t "athenemy:$tag" -t athenemy:latest src
ATHENEMY_TAG=$tag docker compose up -d --remove-orphans
if [ "$seed" = "--seed" ]; then
  ATHENEMY_TAG=$tag docker compose run --rm migrate athenemy db:seed --force
fi
docker compose ps
REMOTE
