#!/usr/bin/env bash
# Syncs the local workspace to the auto-stopping GCP Spot VM (playmat-verify) over IAP SSH
# and runs ops/ci/check.sh (or an explicit command) with warm sccache/mold/target/m2/node_modules caches.
#
# Usage:
#   ops/ci/gcp-verify.sh [check.sh flags...]        sync + run ops/ci/check.sh
#   ops/ci/gcp-verify.sh --full-sync [flags...]     force full rsync (default: fast delta sync when HEAD matches)
#   ops/ci/gcp-verify.sh --cmd "<shell command>"    sync + run arbitrary command in ~/playmat
#   ops/ci/gcp-verify.sh --no-sync --cmd "<cmd>"    run without syncing first
#   ops/ci/gcp-verify.sh --status                   show VM state and sccache stats
#   ops/ci/gcp-verify.sh --stop                     stop the VM now
#
# Environment overrides:
#   GCP_PROJECT (default: multivac-club)
#   GCP_ZONE    (default: us-central1-a)
#   GCP_VM      (default: playmat-verify)
set -euo pipefail

PROJECT="${GCP_PROJECT:-multivac-club}"
ZONE="${GCP_ZONE:-us-central1-a}"
VM="${GCP_VM:-playmat-verify}"

ROOT=$(git rev-parse --show-toplevel 2>/dev/null) || { echo "gcp-verify.sh: not inside a git checkout" >&2; exit 2; }
cd "$ROOT"

ACTION="run"
DO_SYNC=1
FULL_SYNC=0
REMOTE_CMD=""
CHECK_ARGS=()

while [ $# -gt 0 ]; do
  case "$1" in
    --status) ACTION="status"; shift ;;
    --stop) ACTION="stop"; shift ;;
    --no-sync) DO_SYNC=0; shift ;;
    --full-sync) FULL_SYNC=1; shift ;;
    --cmd)
      ACTION="cmd"
      REMOTE_CMD="${2:?--cmd needs a shell command string}"
      shift 2
      ;;
    -h|--help)
      sed -n '2,17p' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      CHECK_ARGS+=("$1")
      shift
      ;;
  esac
done

vm_status() {
  gcloud compute instances describe "$VM" --project="$PROJECT" --zone="$ZONE" --format="value(status)" 2>/dev/null || echo "MISSING"
}

ensure_running() {
  local st
  st=$(vm_status)
  if [ "$st" = "MISSING" ]; then
    echo "gcp-verify.sh: VM $VM not found in $PROJECT/$ZONE. Run ops/ci/gcp-setup-vm.sh first." >&2
    exit 1
  fi
  if [ "$st" != "RUNNING" ]; then
    echo "==> Starting Spot VM $VM ($st -> RUNNING)..."
    local t0
    t0=$(date +%s)
    gcloud compute instances start "$VM" --project="$PROJECT" --zone="$ZONE" --quiet
    local ready=0
    for _ in $(seq 1 40); do
      if gcloud compute ssh "$VM" --project="$PROJECT" --zone="$ZONE" --tunnel-through-iap --quiet --command="true" >/dev/null 2>&1; then
        ready=1
        break
      fi
      sleep 2
    done
    if [ "$ready" != 1 ]; then
      echo "gcp-verify.sh: timed out waiting for IAP SSH on $VM" >&2
      exit 1
    fi
    echo "==> VM ready in $(( $(date +%s) - t0 ))s"
  fi
}

if [ "$ACTION" = "stop" ]; then
  st=$(vm_status)
  if [ "$st" = "RUNNING" ]; then
    echo "==> Stopping $VM..."
    gcloud compute instances stop "$VM" --project="$PROJECT" --zone="$ZONE" --quiet
  else
    echo "==> $VM is already $st"
  fi
  exit 0
fi

if [ "$ACTION" = "status" ]; then
  gcloud compute instances describe "$VM" --project="$PROJECT" --zone="$ZONE" \
    --format="table(name,zone.basename(),machineType.basename(),status,scheduling.provisioningModel)" 2>&1 || true
  st=$(vm_status)
  if [ "$st" = "RUNNING" ]; then
    gcloud compute ssh "$VM" --project="$PROJECT" --zone="$ZONE" --tunnel-through-iap --quiet \
      --command="source /etc/profile.d/playmat-verify.sh; sccache --show-stats 2>/dev/null || true; echo '---disk---'; df -h /; echo '---timer---'; systemctl is-active playmat-idle-shutdown.timer 2>/dev/null || true"
  fi
  exit 0
fi

ensure_running

TMP_DIR=$(mktemp -d "${TMPDIR:-/tmp}/playmat-gcp-verify.XXXXXX")
trap 'rm -rf "$TMP_DIR"' EXIT

# Compute local changed file list so the remote VM can scope checks without needing .git synced.
CHANGED_FILE="$TMP_DIR/changed.txt"
BASE=""
for candidate in fork/master origin/master master; do
  if git rev-parse --verify -q "$candidate^{commit}" >/dev/null 2>&1; then BASE=$candidate; break; fi
done
MERGE_BASE=""
if [ -n "$BASE" ]; then
  MERGE_BASE=$(git merge-base "$BASE" HEAD 2>/dev/null || echo "")
fi
if [ -n "$MERGE_BASE" ]; then
  {
    git diff --name-only "$MERGE_BASE" HEAD
    git diff --name-only HEAD
    git ls-files --others --exclude-standard
  } | sed '/^$/d' | sort -u > "$CHANGED_FILE"
else
  {
    git diff --name-only HEAD
    git ls-files --others --exclude-standard
  } | sed '/^$/d' | sort -u > "$CHANGED_FILE"
fi

if [ "$DO_SYNC" = 1 ]; then
  echo "==> Syncing workspace delta to $VM:~/playmat..."
  t_sync=$(date +%s)

  SSH_WRAPPER="$TMP_DIR/iap-ssh.sh"
  cat > "$SSH_WRAPPER" <<EOF
#!/usr/bin/env bash
# Strip rsync's leading ssh options and host, pass the remote command to gcloud IAP ssh.
while [ \$# -gt 0 ]; do
  case "\$1" in
    -l|-p|-o|-i|-F|-c|-e|-S) shift 2 ;;
    -*) shift ;;
    *) shift; break ;;
  esac
done
exec gcloud compute ssh "$VM" \
  --project="$PROJECT" \
  --zone="$ZONE" \
  --tunnel-through-iap \
  --quiet \
  -- "\$@"
EOF
  chmod +x "$SSH_WRAPPER"

  LOCAL_HEAD=$(git rev-parse HEAD 2>/dev/null || echo "none")
  REMOTE_HEAD=$(gcloud compute ssh "$VM" --project="$PROJECT" --zone="$ZONE" --tunnel-through-iap --quiet \
    --command="git -C ~/playmat rev-parse HEAD 2>/dev/null || echo none" 2>/dev/null | tr -d '[:space:]')

  # Fast path: when remote repo matches local HEAD or merge base, only ship changed/untracked files + deletions via tar over IAP.
  if [ "$FULL_SYNC" = 0 ] && { [ "$LOCAL_HEAD" = "$REMOTE_HEAD" ] || { [ -n "$MERGE_BASE" ] && [ "$MERGE_BASE" = "$REMOTE_HEAD" ]; }; }; then
    PRESENT="$TMP_DIR/present.txt"
    DELETED="$TMP_DIR/deleted.txt"
    : > "$PRESENT"
    : > "$DELETED"
    while IFS= read -r f; do
      [ -z "$f" ] && continue
      if [ -e "$f" ]; then
        printf '%s\n' "$f" >> "$PRESENT"
      else
        printf '%s\n' "$f" >> "$DELETED"
      fi
    done < "$CHANGED_FILE"

    if [ -s "$PRESENT" ]; then
      COPYFILE_DISABLE=1 tar -czf "$TMP_DIR/delta.tgz" -T "$PRESENT"
      gcloud compute scp "$TMP_DIR/delta.tgz" "${VM}:/tmp/playmat-delta.tgz" \
        --project="$PROJECT" --zone="$ZONE" --tunnel-through-iap --quiet
      gcloud compute ssh "$VM" --project="$PROJECT" --zone="$ZONE" --tunnel-through-iap --quiet \
        --command="tar -xzf /tmp/playmat-delta.tgz -C ~/playmat && rm -f /tmp/playmat-delta.tgz"
    fi
    if [ -s "$DELETED" ]; then
      gcloud compute scp "$DELETED" "${VM}:/tmp/playmat-deleted.txt" \
        --project="$PROJECT" --zone="$ZONE" --tunnel-through-iap --quiet
      gcloud compute ssh "$VM" --project="$PROJECT" --zone="$ZONE" --tunnel-through-iap --quiet \
        --command="cd ~/playmat && xargs -r rm -f -- < /tmp/playmat-deleted.txt && rm -f /tmp/playmat-deleted.txt"
    fi
    echo "==> Fast delta sync ($(wc -l < "$PRESENT" | tr -d ' ') updated, $(wc -l < "$DELETED" | tr -d ' ') deleted) in $(( $(date +%s) - t_sync ))s"
  else
    # Reset remote tree cleanly to matching commit if available, otherwise fall back to full rsync.
    echo "==> Full rsync (remote HEAD=$REMOTE_HEAD, local HEAD=$LOCAL_HEAD)..."
    rsync -az --delete \
      -e "$SSH_WRAPPER" \
      --exclude='.git' \
      --exclude='.local' \
      --exclude='ops/perf' \
      --exclude='rust/target' \
      --exclude='Mage.Web.Client/node_modules' \
      --exclude='Mage.Web.Client/dist' \
      --exclude='**/target/' \
      --exclude='.eslintcache' \
      --exclude='playwright-report' \
      --exclude='test-results' \
      --exclude='*.log' \
      "$ROOT/" "${VM}:~/playmat/"
    echo "==> Full rsync finished in $(( $(date +%s) - t_sync ))s"
  fi
fi

# Upload changed file list for scoped check.sh runs.
gcloud compute scp "$CHANGED_FILE" "${VM}:/tmp/playmat-changed-files" \
  --project="$PROJECT" --zone="$ZONE" --tunnel-through-iap --quiet

# Build remote command string.
if [ "$ACTION" = "cmd" ]; then
  INNER_CMD="$REMOTE_CMD"
else
  QUOTED_ARGS=""
  for a in ${CHECK_ARGS[@]+"${CHECK_ARGS[@]}"}; do
    QUOTED_ARGS="${QUOTED_ARGS:+$QUOTED_ARGS }$(printf '%q' "$a")"
  done
  INNER_CMD="PLAYMAT_CHANGED_FILES=/tmp/playmat-changed-files bash ops/ci/check.sh $QUOTED_ARGS"
fi

REMOTE_RUNNER="$TMP_DIR/run-remote.sh"
cat > "$REMOTE_RUNNER" <<EOF
#!/usr/bin/env bash
set -uo pipefail
source /etc/profile.d/playmat-verify.sh
if [ -f "\$HOME/.cargo/env" ]; then source "\$HOME/.cargo/env"; fi
cd "\$HOME/playmat"
touch /tmp/playmat-verify.last_active
flock /tmp/playmat-verify.lock bash -lc $(printf '%q' "$INNER_CMD")
STATUS=\$?
touch /tmp/playmat-verify.last_active
exit \$STATUS
EOF
chmod +x "$REMOTE_RUNNER"

gcloud compute scp "$REMOTE_RUNNER" "${VM}:/tmp/playmat-run-remote.sh" \
  --project="$PROJECT" --zone="$ZONE" --tunnel-through-iap --quiet

echo "==> Running on $VM: $INNER_CMD"
set +e
gcloud compute ssh "$VM" --project="$PROJECT" --zone="$ZONE" --tunnel-through-iap --quiet \
  --command="bash /tmp/playmat-run-remote.sh"
STATUS=$?
set -e

if [ "$STATUS" -eq 255 ]; then
  echo "" >&2
  echo "gcp-verify.sh: SSH connection dropped (exit 255). The Spot VM may have been preempted; re-run the command to restart and resume with warm caches." >&2
fi
exit "$STATUS"
