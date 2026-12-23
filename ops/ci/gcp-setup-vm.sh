#!/usr/bin/env bash
# Idempotently provisions and bootstraps an auto-stopping GCP Spot verification VM (playmat-verify).
# Defaults target multivac-club / us-central1-a / c3-highcpu-22 Spot with a 100 GB pd-balanced disk.
#
# Environment overrides:
#   GCP_PROJECT      (default: multivac-club)
#   GCP_ZONE         (default: us-central1-a)
#   GCP_VM           (default: playmat-verify)
#   GCP_MACHINE      (default: c3-highcpu-22)
#   GCP_DISK_GB      (default: 100)
#   GCP_DISK_TYPE    (default: pd-balanced)
#   GCP_IDLE_MINUTES (default: 15)
#   GCP_SA_NAME      (default: playmat-verify)
#   GCP_REPO_URL     (default: https://github.com/arcanite24/playmat.git)
set -euo pipefail

PROJECT="${GCP_PROJECT:-multivac-club}"
ZONE="${GCP_ZONE:-us-central1-a}"
VM="${GCP_VM:-playmat-verify}"
MACHINE="${GCP_MACHINE:-c3-highcpu-22}"
DISK_GB="${GCP_DISK_GB:-100}"
DISK_TYPE="${GCP_DISK_TYPE:-pd-balanced}"
IDLE_MINUTES="${GCP_IDLE_MINUTES:-15}"
SA_NAME="${GCP_SA_NAME:-playmat-verify}"
SA_EMAIL="${SA_NAME}@${PROJECT}.iam.gserviceaccount.com"
REPO_URL="${GCP_REPO_URL:-https://github.com/arcanite24/playmat.git}"

echo "==> Configuring GCP project=$PROJECT zone=$ZONE vm=$VM machine=$MACHINE disk=${DISK_GB}GB ${DISK_TYPE}"

# 1. Enable IAP API if not already enabled.
if ! gcloud services list --enabled --project="$PROJECT" --format="value(config.name)" | grep -qx "iap.googleapis.com"; then
  echo "==> Enabling iap.googleapis.com..."
  gcloud services enable iap.googleapis.com --project="$PROJECT"
else
  echo "==> iap.googleapis.com already enabled"
fi

# 2. Least-privilege service account (logging + monitoring write only).
if ! gcloud iam service-accounts describe "$SA_EMAIL" --project="$PROJECT" >/dev/null 2>&1; then
  echo "==> Creating service account $SA_EMAIL..."
  gcloud iam service-accounts create "$SA_NAME" \
    --project="$PROJECT" \
    --display-name="Playmat verification Spot VM"
fi
for role in roles/logging.logWriter roles/monitoring.metricWriter; do
  gcloud projects add-iam-policy-binding "$PROJECT" \
    --member="serviceAccount:${SA_EMAIL}" \
    --role="$role" \
    --quiet >/dev/null
done

# 3. Restrict SSH on tag playmat-verify strictly to Google IAP (35.235.240.0/20).
if ! gcloud compute firewall-rules describe playmat-verify-allow-iap-ssh --project="$PROJECT" >/dev/null 2>&1; then
  echo "==> Creating firewall rule playmat-verify-allow-iap-ssh..."
  gcloud compute firewall-rules create playmat-verify-allow-iap-ssh \
    --project="$PROJECT" \
    --network=default \
    --direction=INGRESS \
    --priority=900 \
    --action=ALLOW \
    --rules=tcp:22 \
    --source-ranges=35.235.240.0/20 \
    --target-tags=playmat-verify
fi
if ! gcloud compute firewall-rules describe playmat-verify-deny-public-ssh --project="$PROJECT" >/dev/null 2>&1; then
  echo "==> Creating firewall rule playmat-verify-deny-public-ssh..."
  gcloud compute firewall-rules create playmat-verify-deny-public-ssh \
    --project="$PROJECT" \
    --network=default \
    --direction=INGRESS \
    --priority=950 \
    --action=DENY \
    --rules=tcp:22 \
    --source-ranges=0.0.0.0/0 \
    --target-tags=playmat-verify
fi

# 4. Create or start Spot VM.
if ! gcloud compute instances describe "$VM" --project="$PROJECT" --zone="$ZONE" >/dev/null 2>&1; then
  echo "==> Creating Spot VM $VM ($MACHINE) in $ZONE..."
  gcloud compute instances create "$VM" \
    --project="$PROJECT" \
    --zone="$ZONE" \
    --machine-type="$MACHINE" \
    --provisioning-model=SPOT \
    --instance-termination-action=STOP \
    --image-family=ubuntu-2404-lts-amd64 \
    --image-project=ubuntu-os-cloud \
    --boot-disk-size="${DISK_GB}GB" \
    --boot-disk-type="$DISK_TYPE" \
    --tags=playmat-verify \
    --service-account="$SA_EMAIL" \
    --scopes="https://www.googleapis.com/auth/logging.write,https://www.googleapis.com/auth/monitoring.write"
else
  STATUS=$(gcloud compute instances describe "$VM" --project="$PROJECT" --zone="$ZONE" --format="value(status)")
  echo "==> VM $VM already exists (status=$STATUS)"
  if [ "$STATUS" != "RUNNING" ]; then
    echo "==> Starting $VM..."
    gcloud compute instances start "$VM" --project="$PROJECT" --zone="$ZONE"
  fi
fi

# 5. Wait for IAP SSH readiness.
echo "==> Waiting for IAP SSH on $VM..."
READY=0
for i in $(seq 1 40); do
  if gcloud compute ssh "$VM" --project="$PROJECT" --zone="$ZONE" --tunnel-through-iap --quiet --command="true" >/dev/null 2>&1; then
    READY=1
    break
  fi
  sleep 3
done
if [ "$READY" != 1 ]; then
  echo "ERROR: timed out waiting for IAP SSH on $VM" >&2
  exit 1
fi

# 6. Upload and run idempotent bootstrap script.
echo "==> Bootstrapping toolchain, sccache, mold, repo seed, and ${IDLE_MINUTES}m idle shutdown..."
BOOTSTRAP=$(mktemp "${TMPDIR:-/tmp}/playmat-bootstrap.XXXXXX")
trap 'rm -f "$BOOTSTRAP"' EXIT

cat > "$BOOTSTRAP" <<EOF
#!/usr/bin/env bash
set -euo pipefail

export DEBIAN_FRONTEND=noninteractive
IDLE_MINUTES="${IDLE_MINUTES}"
REPO_URL="${REPO_URL}"
TARGET_USER="\${SUDO_USER:-\$USER}"
TARGET_HOME=\$(getent passwd "\$TARGET_USER" | cut -d: -f6)

echo "--- Installing base packages ---"
sudo apt-get update -qq
sudo apt-get install -y -qq \
  build-essential pkg-config libssl-dev clang mold rsync zstd git curl \
  ca-certificates gnupg unzip maven openjdk-21-jdk jq

if ! command -v node >/dev/null 2>&1 || [ "\$(node -v | sed 's/^v//' | cut -d. -f1)" -lt 24 ]; then
  echo "--- Installing Node.js 24.x ---"
  curl -fsSL https://deb.nodesource.com/setup_24.x | sudo -E bash - >/dev/null
  sudo apt-get install -y -qq nodejs
fi
echo "node: \$(node -v), npm: \$(npm -v), java: \$(java -version 2>&1 | head -n 1), mvn: \$(mvn -v | head -n 1)"

echo "--- Installing Rust stable (rustfmt, clippy) ---"
if [ ! -x "\$TARGET_HOME/.cargo/bin/rustup" ]; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --component rustfmt,clippy
else
  "\$TARGET_HOME/.cargo/bin/rustup" component add rustfmt clippy
fi
export PATH="\$TARGET_HOME/.cargo/bin:\$PATH"

if ! command -v cargo-nextest >/dev/null 2>&1; then
  echo "--- Installing cargo-nextest prebuilt binary ---"
  curl -LsSf https://get.nexte.st/latest/linux | tar zxf - -C "\$TARGET_HOME/.cargo/bin"
fi

if ! command -v sccache >/dev/null 2>&1; then
  echo "--- Installing sccache prebuilt binary ---"
  SCCACHE_TAG=\$(curl -fsSL https://api.github.com/repos/mozilla/sccache/releases/latest | jq -r '.tag_name')
  TMP_SC=\$(mktemp -d)
  curl -fsSL "https://github.com/mozilla/sccache/releases/download/\${SCCACHE_TAG}/sccache-\${SCCACHE_TAG}-x86_64-unknown-linux-musl.tar.gz" | tar -xzf - -C "\$TMP_SC"
  install -m 0755 "\$TMP_SC/sccache-\${SCCACHE_TAG}-x86_64-unknown-linux-musl/sccache" "\$TARGET_HOME/.cargo/bin/sccache"
  rm -rf "\$TMP_SC"
fi

if ! command -v actionlint >/dev/null 2>&1; then
  echo "--- Installing actionlint prebuilt binary ---"
  AL_TAG=\$(curl -fsSL https://api.github.com/repos/rhysd/actionlint/releases/latest | jq -r '.tag_name')
  AL_VER="\${AL_TAG#v}"
  TMP_AL=\$(mktemp -d)
  curl -fsSL "https://github.com/rhysd/actionlint/releases/download/\${AL_TAG}/actionlint_\${AL_VER}_linux_amd64.tar.gz" | tar -xzf - -C "\$TMP_AL"
  sudo install -m 0755 "\$TMP_AL/actionlint" /usr/local/bin/actionlint
  rm -rf "\$TMP_AL"
fi

echo "--- Configuring VM-only ~/.cargo/config.toml (sccache + clang/mold) ---"
mkdir -p "\$TARGET_HOME/.cargo"
cat > "\$TARGET_HOME/.cargo/config.toml" <<'CARGOEOF'
[build]
rustc-wrapper = "sccache"

[target.x86_64-unknown-linux-gnu]
linker = "clang"
rustflags = ["-C", "link-arg=-fuse-ld=mold"]
CARGOEOF

sudo mkdir -p /var/cache/sccache
sudo chown "\$TARGET_USER:\$TARGET_USER" /var/cache/sccache

sudo tee /etc/profile.d/playmat-verify.sh >/dev/null <<'PROFEOF'
export SCCACHE_DIR=/var/cache/sccache
export SCCACHE_CACHE_SIZE=20G
export CARGO_TERM_COLOR=always
export PATH="\$HOME/.cargo/bin:\$PATH"
PROFEOF

if [ ! -d "\$TARGET_HOME/playmat" ]; then
  echo "--- Seeding shallow clone of \$REPO_URL ---"
  git clone --depth 1 "\$REPO_URL" "\$TARGET_HOME/playmat"
fi

echo "--- Configuring auto-idle shutdown timer (\${IDLE_MINUTES}m) ---"
sudo tee /usr/local/sbin/playmat-idle-shutdown.sh >/dev/null <<'IDLEEOF'
#!/usr/bin/env bash
set -euo pipefail
IDLE_SECS=\$(( __IDLE_MINUTES__ * 60 ))
LOCK_FILE="/tmp/playmat-verify.lock"
ACTIVE_FILE="/tmp/playmat-verify.last_active"

# Skip if uptime is below the idle window.
UPTIME_SECS=\$(awk '{print int(\$1)}' /proc/uptime)
if [ "\$UPTIME_SECS" -lt "\$IDLE_SECS" ]; then
  exit 0
fi

# Skip if a verification run currently holds the lock.
if [ -e "\$LOCK_FILE" ] && ! flock -n "\$LOCK_FILE" true; then
  exit 0
fi

# Skip if an interactive user session is logged in.
if [ -n "\$(who 2>/dev/null || true)" ]; then
  exit 0
fi

# Skip if activity happened within the idle window.
NOW=\$(date +%s)
if [ -f "\$ACTIVE_FILE" ]; then
  LAST=\$(stat -c %Y "\$ACTIVE_FILE" 2>/dev/null || echo 0)
  if [ \$(( NOW - LAST )) -lt "\$IDLE_SECS" ]; then
    exit 0
  fi
fi

logger -t playmat-idle-shutdown "Idle for >= __IDLE_MINUTES__m; powering off."
/sbin/poweroff
IDLEEOF
sudo sed -i "s/__IDLE_MINUTES__/\${IDLE_MINUTES}/g" /usr/local/sbin/playmat-idle-shutdown.sh
sudo chmod 0755 /usr/local/sbin/playmat-idle-shutdown.sh

sudo tee /etc/systemd/system/playmat-idle-shutdown.service >/dev/null <<'SVCEOF'
[Unit]
Description=Stop playmat-verify VM after idle timeout

[Service]
Type=oneshot
ExecStart=/usr/local/sbin/playmat-idle-shutdown.sh
SVCEOF

sudo tee /etc/systemd/system/playmat-idle-shutdown.timer >/dev/null <<'TMREOF'
[Unit]
Description=Check playmat-verify idle status every 5 minutes

[Timer]
OnBootSec=5min
OnUnitActiveSec=5min
Unit=playmat-idle-shutdown.service

[Install]
WantedBy=timers.target
TMREOF

sudo systemctl daemon-reload
sudo systemctl enable --now playmat-idle-shutdown.timer
touch /tmp/playmat-verify.last_active

echo "rustc: \$(rustc --version)"
echo "nextest: \$(cargo nextest --version | head -n 1)"
echo "sccache: \$(sccache --version)"
echo "mold: \$(mold --version)"
echo "actionlint: \$(actionlint --version | head -n 1)"
echo "timer: \$(systemctl is-active playmat-idle-shutdown.timer)"
echo "--- Bootstrap complete ---"
EOF

chmod +x "$BOOTSTRAP"
gcloud compute scp "$BOOTSTRAP" "${VM}:/tmp/playmat-bootstrap.sh" --project="$PROJECT" --zone="$ZONE" --tunnel-through-iap --quiet
gcloud compute ssh "$VM" --project="$PROJECT" --zone="$ZONE" --tunnel-through-iap --quiet --command="bash /tmp/playmat-bootstrap.sh && rm -f /tmp/playmat-bootstrap.sh"

echo "==> Done. Run checks remotely with: ops/ci/gcp-verify.sh --all --web-build"
