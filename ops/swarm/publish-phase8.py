"""Mac mini relay. Execute the audited, aggregate-only collector over LAN SSH and atomically replace one JSON file."""
import json
from pathlib import Path
import re
import subprocess
import time


def ssh(alias, command, data):
    return subprocess.run(
        ["/usr/bin/ssh", "-4", "-o", "BatchMode=yes", "-o", "ConnectTimeout=8", alias, command],
        input=data, capture_output=True, timeout=35, check=True).stdout


def validate(data):
    if isinstance(data, dict):
        for k, v in data.items():
            if not re.fullmatch(r"[A-Za-z0-9_-]{1,40}", k):
                raise ValueError("Invalid field")
            validate(v)
    elif isinstance(data, list):
        for item in data:
            validate(item)
    elif isinstance(data, str):
        if not re.fullmatch(
            r"r\d+(_soup)?|wait_eval|train|publish_eval|publish_selfplay|wait_selfplay|review|confirm|retain-champion|"
            r"screen|waiting|running|complete|blocked|recent-[35]|lr-half|muon-half|ema-995|no-parent-blend|holdout|"
            r"constructed-(2|ood-1)-(balanced-control|balanced-g61|control-g61)|confirm-balanced-g61", data):
            raise ValueError("Unrecognized training label")
    elif data is not None and type(data) not in (int, float):
        raise ValueError("Unexpected telemetry value")


if __name__ == "__main__":
    collector = Path(__file__).with_name("phase8_public.py")
    if not collector.exists():
        collector = Path(__file__).resolve().parents[2] / "rust/rl/phase8_public.py"
    raw = ssh("multivac", "python -", collector.read_bytes())
    report = json.loads(raw)
    validate(report)
    if report.get("version") != 1 or len(raw) > 32768 or abs(time.time() - report["updated"]) > 120:
        raise ValueError("Invalid or stale snapshot")
    ssh("hetzner", """sudo -n docker exec -i xmage-web-1 sh -ec '
        tmp=$(mktemp /srv/.training.XXXXXX)
        cat > "$tmp"
        chmod 644 "$tmp"
        mv "$tmp" /srv/mana-training.json'""", json.dumps(report, allow_nan=False).encode())
