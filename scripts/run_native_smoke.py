"""Run only this project's native debug app against isolated disposable data."""
import json
import os
from pathlib import Path
import subprocess
import sys
import time

root = Path(__file__).resolve().parent.parent
mode = sys.argv[1] if len(sys.argv) > 1 else "audio"
if mode not in {"audio", "regression", "beta"}:
    raise SystemExit("Choose audio, regression or beta")
data = root / ".runtime" / f"{mode}-smoke-{time.time_ns()}"
data.mkdir(parents=True)
env = os.environ.copy()
env.update(LUMEN_DATA_DIR=str(data), LUMEN_SMOKE_TEST="1", TMPDIR=str(root / ".runtime/tmp"))
env.pop("LUMEN_AUDIO_SMOKE", None)
env.pop("LUMEN_BETA_SMOKE", None)
if mode == "audio":
    env["LUMEN_AUDIO_SMOKE"] = "1"
if mode == "beta":
    env["LUMEN_BETA_SMOKE"] = "1"
report_path = data / "smoke-report.json"
print(f"Native {mode} smoke: {data}", flush=True)
with (data / "application.log").open("w") as log:
    process = subprocess.Popen([str(root / "target/debug/lumen-audio")], cwd=root, env=env, stdout=log, stderr=subprocess.STDOUT)
    try:
        deadline = time.monotonic() + 75
        while not report_path.exists():
            if process.poll() is not None:
                raise RuntimeError(f"App exited ({process.returncode}); see {data / 'application.log'}")
            if time.monotonic() > deadline:
                raise TimeoutError(f"No report; see {data / 'application.log'}")
            time.sleep(0.25)
        report = json.loads(report_path.read_text())
        if mode == "audio" and not report.get("error"):
            conversion = report["conversion"]
            destination = Path(conversion["destination"]).resolve()
            if destination != data / "converted":
                raise RuntimeError(f"Smoke output escaped its data directory: {destination}")
            for output in conversion["job"]["outputs"]:
                path = Path(output).resolve(strict=True)
                if not path.is_relative_to(destination):
                    raise RuntimeError(f"Smoke output escaped its destination: {path}")
        print(json.dumps({
            "report": str(report_path), "checks": len(report["checks"]),
            "passed": sum(bool(check.get("ok")) for check in report["checks"]),
            "error": report.get("error"), "errors": report.get("errors"),
            "status": report.get("status"),
        }, ensure_ascii=False, indent=2), flush=True)
    finally:
        process.terminate()
        try:
            process.wait(timeout=3)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
if report.get("error") or report.get("errors") or any(not check.get("ok") for check in report["checks"]):
    raise SystemExit(1)
