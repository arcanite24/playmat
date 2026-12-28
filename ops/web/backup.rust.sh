#!/bin/bash
# Pure-SQLite backup and restore for standalone Playmat (staged M5 replacement for ops/web/backup.sh).
# Zero H2 or JRE dependencies; verifies playmat-gateway (port 17180) is stopped before restore.
#
#   xmage-backup daemon          run once a day at $BACKUP_AT (default 03:30, container time zone $TZ)
#   xmage-backup once            take one backup now
#   xmage-backup list            list backups
#   xmage-backup restore NAME    restore backup NAME into the db volume (stop the server first)
#
# Each backup is a directory /backups/<UTC timestamp>/ holding compacted SQLite copies taken with the
# online backup API plus VACUUM INTO, and content-packs.tar.gz when custom content packs are present.
# Every run writes db/backup-status.json for /admin and staff alerts.
set -euo pipefail

DB_DIR=${XMAGE_DB_DIR:-/opt/xmage/db}
BACKUP_DIR=${BACKUP_DIR:-/backups}
BACKUP_AT=${BACKUP_AT:-03:30}
BACKUP_KEEP=${BACKUP_KEEP:-14}
BACKUP_COMPACT=${BACKUP_COMPACT:-true}
BACKUP_MIN_FREE_MB=${BACKUP_MIN_FREE_MB:-1024}
BACKUP_SERVER_PORT=${BACKUP_SERVER_PORT:-17180}
SQLITE_DBS=(
  authorized_user.db
  user_stats.db
  table_record.db
  web_decks.db
  web_reports.db
  career.db
  web_admin.db
  support.db
  solo.db
  web_presence.db
  ladder.db
  feedback.db
)
PACKS=content-packs
STATUS=$DB_DIR/backup-status.json

log() { echo "$(date -u +%FT%TZ) xmage-backup: $*"; }

write_status() {
  local ok=$1 name=$2 size=${3:-} now last_ok
  now=$(date -u +%s)
  last_ok=$(sed -n 's/.*"lastOkAt":\([0-9]*\).*/\1/p' "$STATUS" 2>/dev/null || true)
  [[ $ok == ok ]] && last_ok=$now
  printf '{"at":%s,"ok":%s,"name":"%s","size":"%s","lastOkAt":%s}\n' \
    "$now" "$([[ $ok == ok ]] && echo true || echo false)" "$name" "$size" "${last_ok:-0}" > "$STATUS.tmp" \
    && mv "$STATUS.tmp" "$STATUS" || log "cannot write $STATUS"
}

room_check() {
  local need=0 biggest=0 size free db
  for db in "${SQLITE_DBS[@]}"; do
    [[ -e $DB_DIR/$db ]] || continue
    size=$(stat -c %s "$DB_DIR/$db")
    need=$(( need + size ))
    (( size > biggest )) && biggest=$size
  done
  need=$(( need + biggest + BACKUP_MIN_FREE_MB * 1024 * 1024 ))
  if [[ -n ${BACKUP_FREE_BYTES:-} ]]; then
    free=$BACKUP_FREE_BYTES
  else
    free=$(df -P -B1 "$BACKUP_DIR" | awk 'NR == 2 { print $4 }')
  fi
  if [[ ! $free =~ ^[0-9]+$ ]] || (( free < need )); then
    log "not enough disk for a backup: $(( ${free:-0} / 1048576 )) MB free, $(( need / 1048576 )) MB needed" \
      "(lower BACKUP_KEEP or remove old backups)"
    return 1
  fi
}

backup_once() {
  local name tmp size db
  name=$(date -u +%Y%m%dT%H%M%SZ)
  tmp=$BACKUP_DIR/.partial-$name
  trap 'write_status failed "$name"' ERR
  find "$BACKUP_DIR" -maxdepth 1 -name '.partial-*' -mmin +120 -exec rm -rf {} +
  room_check
  mkdir -p "$tmp"
  for db in "${SQLITE_DBS[@]}"; do
    [[ -e $DB_DIR/$db ]] || continue
    sqlite3 -cmd ".timeout 30000" "$DB_DIR/$db" ".backup '$tmp/$db'"
    if [[ $BACKUP_COMPACT == true ]]; then
      sqlite3 "$tmp/$db" "VACUUM INTO '$tmp/$db.compact'"
      mv "$tmp/$db.compact" "$tmp/$db"
    fi
  done
  if [[ -d $DB_DIR/$PACKS ]]; then
    tar -czf "$tmp/$PACKS.tar.gz" -C "$DB_DIR" "$PACKS"
  fi
  mv "$tmp" "$BACKUP_DIR/$name"
  size=$(du -sh "$BACKUP_DIR/$name" | cut -f1)
  log "backup $name done ($size)"
  trap - ERR
  write_status ok "$name" "$size"
  prune
}

prune() {
  local old
  [[ $BACKUP_KEEP =~ ^[1-9][0-9]*$ ]] || { echo "xmage-backup: BACKUP_KEEP must be 1 or more" >&2; return 1; }
  mapfile -t old < <(list_names | head -n "-$BACKUP_KEEP")
  for name in "${old[@]}"; do
    rm -rf "${BACKUP_DIR:?}/$name"
    log "removed old backup $name"
  done
  find "$BACKUP_DIR" -maxdepth 1 -name '.partial-*' -mmin +120 -exec rm -rf {} +
}

list_names() {
  find "$BACKUP_DIR" -mindepth 1 -maxdepth 1 -type d -name '2*' -printf '%f\n' | sort
}

restore() {
  local name=${1:?usage: xmage-backup restore NAME}
  local src=$BACKUP_DIR/$name db
  [[ -d $src ]] || { echo "xmage-backup: no backup named $name (see: xmage-backup list)" >&2; exit 1; }
  local server_host=${BACKUP_SERVER_HOST:-xmage}
  if (exec 3<>"/dev/tcp/$server_host/$BACKUP_SERVER_PORT") 2>/dev/null; then
    echo "xmage-backup: the server is running on $server_host:$BACKUP_SERVER_PORT; stop it first" >&2
    exit 1
  fi
  for db in "${SQLITE_DBS[@]}"; do
    [[ -f $src/$db ]] || continue
    rm -f "$DB_DIR/$db" "$DB_DIR/$db-journal" "$DB_DIR/$db-wal" "$DB_DIR/$db-shm"
    cp "$src/$db" "$DB_DIR/$db"
    log "restored $db"
  done
  if [[ -f $src/$PACKS.tar.gz ]]; then
    rm -rf "${DB_DIR:?}/$PACKS"
    tar -xzf "$src/$PACKS.tar.gz" -C "$DB_DIR"
    log "restored $PACKS"
  fi
  log "restore of $name complete; start the server"
}

daemon() {
  [[ $BACKUP_AT =~ ^[0-2][0-9]:[0-5][0-9]$ ]] || { echo "xmage-backup: BACKUP_AT must be HH:MM" >&2; exit 1; }
  trap 'exit 0' TERM INT
  log "daily backups at $BACKUP_AT ($(date +%Z)), keeping $BACKUP_KEEP"
  while true; do
    local now next
    now=$(date +%s)
    next=$(date -d "today $BACKUP_AT" +%s)
    (( next > now )) || next=$(date -d "tomorrow $BACKUP_AT" +%s)
    sleep $(( next - now )) & wait $!
    "$0" once || log "backup failed; retrying tomorrow"
  done
}

case "${1:-daemon}" in
  daemon) daemon ;;
  once) backup_once ;;
  list) list_names ;;
  restore) restore "${2:-}" ;;
  *) sed -n '5,10p' "$0" >&2; exit 2 ;;
esac
