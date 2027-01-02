"""Run only this project's native debug app against isolated disposable data."""
import json
import os
from pathlib import Path
import subprocess
import signal
import sys
import time

root = Path(__file__).resolve().parent.parent
mode = sys.argv[1] if len(sys.argv) > 1 else "audio"
if mode not in {"audio", "regression", "beta", "services", "polish", "visual"}:
    raise SystemExit("Choose audio, regression, beta, services, polish or visual")
scratch = Path(os.environ.get("LUMEN_SMOKE_ROOT", root / ".runtime")).resolve()
data = scratch / f"{mode}-smoke-{time.time_ns()}"
data.mkdir(parents=True)
if buffer := os.environ.get("LUMEN_SMOKE_BUFFER"):
    (data / "preferences.json").write_text(json.dumps({"output": {"buffer_frames": int(buffer)}}))
env = os.environ.copy()
env.update(LUMEN_DATA_DIR=str(data), LUMEN_SMOKE_TEST="1", TMPDIR=str(scratch))
env.pop("LUMEN_AUDIO_SMOKE", None)
env.pop("LUMEN_BETA_SMOKE", None)
env.pop("LUMEN_SERVICES_SMOKE", None)
env.pop("LUMEN_POLISH_SMOKE", None)
env.pop("LUMEN_VISUAL_SMOKE", None)
if mode == "audio":
    env["LUMEN_AUDIO_SMOKE"] = "1"
if mode == "beta":
    env["LUMEN_BETA_SMOKE"] = "1"
if mode == "services":
    env["LUMEN_SERVICES_SMOKE"] = "1"
if mode == "polish":
    env["LUMEN_POLISH_SMOKE"] = "1"
if mode == "visual":
    env["LUMEN_VISUAL_SMOKE"] = "1"
report_path = data / "smoke-report.json"
print(f"Native {mode} smoke: {data}", flush=True)
with (data / "application.log").open("w") as log:
    process = subprocess.Popen([str(root / "target/debug/lumen-audio")], cwd=root, env=env, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
    def terminate(_signal, _frame):
        raise TimeoutError("Smoke interrupted by its hard deadline")
    signal.signal(signal.SIGTERM, terminate)
    try:
        deadline = time.monotonic() + 39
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
        signal.signal(signal.SIGTERM, signal.SIG_IGN)
        try:
            os.killpg(process.pid, signal.SIGTERM)
        except ProcessLookupError:
            pass
        try:
            process.wait(timeout=2)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGKILL)
            process.wait(timeout=2)
        finally:
            try:
                os.killpg(process.pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
if report.get("error") or report.get("errors") or any(not check.get("ok") for check in report["checks"]):
    raise SystemExit(1)
