"""A renderer-free negative control for the profiler command contract."""

import json
import os
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory


def adapter(case):
    path = Path(os.environ["AIONIOS_PROFILE_DIR"])
    assert Path.cwd() == path.parents[2]
    assert os.environ["AIONIOS_PROFILE_FPS"] == "60"
    print("Adapter stdout must not interfere with CLI JSON.")
    if case == "reject":
        sys.exit(1)
    sample = {
        "schema": 1, "target": os.environ["AIONIOS_PROFILE_TARGET"],
        "backend": "fixture", "device": "fixture", "deviceKind": "hardware",
        "timer": "timestamp", "scope": "frame", "details": {"synthetic": True},
        "sections": [
            {"name": "start", "draws": 100, "gpuNs": [8_000_000] * 100},
            {"name": "end", "draws": 100, "gpuNs": [12_000_000] * 100},
        ],
    }
    if case == "unavailable":
        sample.update(timer="none", scope="none")
        for section in sample["sections"]:
            section["gpuNs"] = []
    elif case == "partial":
        sample["scope"] = "partial"
    elif case == "unknown":
        sample["deviceKind"] = "unknown"
    elif case == "software":
        sample["deviceKind"] = "software"
    elif case == "missing":
        sample["sections"][1]["gpuNs"][0:6] = [None] * 6
    elif case == "wrong":
        sample["target"] = "other"
    elif case == "slow":
        sample["sections"][1]["gpuNs"][0:6] = [18_000_000] * 6
    (path / "measurement.json").write_text(json.dumps(sample))


def check(cli, root):
    def run(*args, code=0):
        job = subprocess.run(
            [cli, "profile", *args], cwd=root / "subdir", capture_output=True, text=True
        )
        assert job.returncode == code, (args, job.returncode, job.stdout, job.stderr)
        return json.loads(job.stdout)

    (root / "subdir").mkdir()
    project = root / "aionios.json"
    game = {"schema": 1, "project": "Sample", "modules": {}}
    project.write_text(json.dumps(game))
    assert "disabled" in run("list", code=2)["error"]
    game["modules"]["profile"] = {
        "defaultTarget": "test",
        "targets": {
            "test": {
                "adapter": [sys.executable, str(Path(__file__).resolve()), "adapter"],
                "description": "Synthetic fixture",
            }
        },
    }
    project.write_text(json.dumps(game))
    assert run("list")["defaultTarget"] == "test"
    run("gpu", "--target", "absent", code=2)
    run("gpu", "--fps", "0", code=2)
    run("gpu", "--", "wrong", code=2)
    run("gpu", "--", "reject", code=2)
    run("inspect", "../bad", code=2)
    for case, verdict in (
        ("missing", "insufficient"),
        ("unavailable", "unavailable"),
        ("software", "software"),
        ("unknown", "unidentified-device"),
    ):
        result = run("gpu", "--require-gpu", "--", case, code=3)
        assert not result["ok"] and result["verdict"] == verdict
        if case == "unavailable":
            assert result["sections"][0]["gpuMs"]["p95"] is None
    assert run("gpu", "--require-gpu", "--", "partial")["verdict"] == "partial"
    run("gpu", "--require-budget", "--", "partial", code=3)
    assert run("gpu", "--require-budget", "--", "slow", code=3)["verdict"] == "over-budget"
    good = run("gpu", "--require-budget", "--", "valid")
    assert good["ok"] and good["verdict"] == "within-budget"
    profile = Path(good["artifacts"])
    before = (profile / "summary.json").read_bytes()
    game["modules"] = {}
    project.write_text(json.dumps(game))
    # No adapter or rendering code required for subsequent analysis.
    result = run("inspect", good["id"], "--fps", "120", "--require-budget", code=3)
    assert result["verdict"] == "over-budget" and result["sections"][1]["samplesOverBudget"] == 100
    assert (profile / "summary.json").read_bytes() == before
    with (profile / "measurement.json").open("a") as f:
        f.write(" ")
    assert "changed" in run("inspect", good["id"], code=2)["error"]
    game["toolchain"] = {"revision": "../other"}
    project.write_text(json.dumps(game))
    assert "revision" in run("list", code=2)["error"]
    print("GPU profile CLI contract passed")


if __name__ == "__main__":
    if sys.argv[1] == "adapter":
        adapter(sys.argv[2])
    else:
        with TemporaryDirectory(prefix="profile test ") as tmp:
            check(Path(sys.argv[1]).resolve(), Path(tmp))
