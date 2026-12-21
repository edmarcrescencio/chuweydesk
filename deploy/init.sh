#!/usr/bin/env sh
# Creates deploy/.env with fresh random secrets.
#   ./init.sh <domain> <public-ip> <email-for-lets-encrypt>
set -eu
cd "$(dirname "$0")"

if [ $# -ne 3 ]; then
  echo "usage: $0 <domain> <public-ip> <email>" >&2
  exit 1
fi
if [ -e .env ]; then
  echo ".env already exists; refusing to overwrite it (it holds your secrets)." >&2
  exit 1
fi

DOMAIN=$1
IP=$2
EMAIL=$3

case "$DOMAIN" in
  *://*|*/*)
    echo "error: domain must be a hostname only (e.g. desk.example.com), not a URL: $DOMAIN" >&2
    exit 1
    ;;
esac

if ! command -v openssl >/dev/null 2>&1; then
  echo "error: openssl is required to generate secrets (sudo apt-get install -y openssl)" >&2
  exit 1
fi

rand() { openssl rand -hex "$1"; }

sed \
  -e "s|^SERVER_NAME=.*|SERVER_NAME=$DOMAIN|" \
  -e "s|^PUBLIC_IP=.*|PUBLIC_IP=$IP|" \
  -e "s|^ACME_EMAIL=.*|ACME_EMAIL=$EMAIL|" \
  -e "s|^APP_URL=.*|APP_URL=https://$DOMAIN|" \
  -e "s|^APP_KEY=.*|APP_KEY=base64:$(openssl rand -base64 32)|" \
  -e "s|^DB_PASSWORD=.*|DB_PASSWORD=$(rand 24)|" \
  -e "s|^MYSQL_ROOT_PASSWORD=.*|MYSQL_ROOT_PASSWORD=$(rand 24)|" \
  -e "s|^REDIS_PASSWORD=.*|REDIS_PASSWORD=$(rand 24)|" \
  -e "s|^REVERB_APP_ID=.*|REVERB_APP_ID=$(od -An -N4 -tu4 /dev/urandom | tr -d ' ')|" \
  -e "s|^REVERB_APP_KEY=.*|REVERB_APP_KEY=$(rand 16)|" \
  -e "s|^REVERB_APP_SECRET=.*|REVERB_APP_SECRET=$(rand 32)|" \
  -e "s|^REVERB_HOST=.*|REVERB_HOST=$DOMAIN|" \
  -e "s|^CHUWEYDESK_STUN_URLS=.*|CHUWEYDESK_STUN_URLS=stun:$DOMAIN:3478|" \
  -e "s|^CHUWEYDESK_TURN_URLS=.*|CHUWEYDESK_TURN_URLS=turn:$DOMAIN:3478?transport=udp,turn:$DOMAIN:3478?transport=tcp|" \
  -e "s|^CHUWEYDESK_TURN_SECRET=.*|CHUWEYDESK_TURN_SECRET=$(rand 32)|" \
  .env.example > .env
chmod 600 .env
echo "Created deploy/.env for https://$DOMAIN (secrets generated; keep this file private)."
