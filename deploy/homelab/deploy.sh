#!/usr/bin/env bash
# Build the image on the homelab Docker host and (re)start the stack.
# Usage: deploy/homelab/deploy.sh [--seed | --fresh-seed]
set -euo pipefail

HOST=${ATHENEMY_HOST:-homelab}
REMOTE_DIR=${ATHENEMY_REMOTE_DIR:-apps/athenemy}
TAG=$(git rev-parse --short HEAD)
ROOT=$(git rev-parse --show-toplevel)
MODE=${1:-none}

case "$MODE" in
  none|--seed|--fresh-seed) ;;
  *)
    echo "Usage: $0 [--seed | --fresh-seed]" >&2
    exit 2
    ;;
esac

echo "Syncing source ($TAG) to $HOST:$REMOTE_DIR"
ssh "$HOST" "mkdir -p $REMOTE_DIR/src"
rsync -az --delete \
  --exclude target --exclude node_modules --exclude public/build --exclude public/hot \
  --exclude .env --exclude 'storage/app/*' --exclude 'storage/logs/*' --exclude .git \
  --exclude test-results --exclude 'deploy/homelab/.env' \
  "$ROOT/" "$HOST:$REMOTE_DIR/src/"
rsync -az "$ROOT/deploy/homelab/compose.yaml" "$HOST:$REMOTE_DIR/compose.yaml"

ssh "$HOST" bash -s -- "$REMOTE_DIR" "$TAG" "$MODE" <<'REMOTE'
set -euo pipefail
dir=$1; tag=$2; mode=$3
cd "$dir"
if [ ! -f .env ]; then
  echo "Missing $dir/.env — copy deploy/homelab/.env.example and fill in secrets first." >&2
  exit 1
fi

ATHENEMY_PORT=$(grep -E '^ATHENEMY_PORT=' .env | tail -n1 | cut -d= -f2- || true)
ATHENEMY_PORT=${ATHENEMY_PORT:-8460}
MAILPIT_PORT=$(grep -E '^MAILPIT_PORT=' .env | tail -n1 | cut -d= -f2- || true)
MAILPIT_PORT=${MAILPIT_PORT:-18460}

DOCKER_BUILDKIT=1 docker build -t "athenemy:$tag" -t athenemy:latest src

if [ "$mode" = "--fresh-seed" ]; then
  ATHENEMY_TAG=$tag docker compose up -d db mailpit
  ATHENEMY_TAG=$tag docker compose run --rm migrate athenemy migrate:fresh --seed --force
  curl -fsS -X DELETE "http://127.0.0.1:${MAILPIT_PORT}/api/v1/messages" >/dev/null || true
  ATHENEMY_TAG=$tag docker compose up -d --remove-orphans --force-recreate web worker scheduler
else
  ATHENEMY_TAG=$tag docker compose up -d --remove-orphans
  if [ "$mode" = "--seed" ]; then
    ATHENEMY_TAG=$tag docker compose run --rm migrate athenemy db:seed --force
  fi
fi

for attempt in $(seq 1 30); do
  if curl -fsS "http://127.0.0.1:${ATHENEMY_PORT}/up" >/dev/null 2>&1; then
    break
  fi
  if [ "$attempt" -eq 30 ]; then
    echo "Timed out waiting for http://127.0.0.1:${ATHENEMY_PORT}/up" >&2
    docker compose ps
    exit 1
  fi
  sleep 2
done

docker compose ps
REMOTE
