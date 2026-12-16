"""Black-box tests. Pass an absolute or relative path to the aionios binary."""
import json
import os
from pathlib import Path
from shutil import copy
from subprocess import PIPE, Popen, run
import sys
from tempfile import TemporaryDirectory


cli = Path(sys.argv[1]).resolve()
example = Path(__file__).resolve().parent


def ask(*args, fault="", success=True):
    output = run([cli, "capture", *args], cwd=project, env=dict(os.environ, TEST_FAULT=fault),
                 timeout=40, stdout=PIPE, stderr=PIPE, text=True)
    assert (output.returncode == 0) == success, (args, fault, output.stdout, output.stderr)
    return json.loads(output.stdout)


with TemporaryDirectory(prefix="capture with spaces ") as folder:
    project = Path(folder)
    for name in ("adapter.py", "aionios.json"):
        copy(example / name, project)
    assert ask("list")["scenes"] == ["orbit", "silent"]
    basic = ["--size", "192x108"]
    original = ask(*basic)
    assert original["frames"] == 60
    parent = original["id"]
    assert ask("verify", parent)["media"]["audio"]["samples"] == 48000
    review = ask("review", parent, "--event", "Apex")
    assert review["match"] == "bracketed"
    assert len(review["stills"]) == 2 and all(Path(p).is_file() for p in review["stills"])
    assert json.loads(Path(review["review"]).read_text())["source"] == parent
    lo, hi = review["sourceFrames"]
    clip = run(["ffprobe", "-v", "error", "-count_frames", "-show_streams", "-of", "json", review["clip"]],
               check=True, text=True, stdout=PIPE)
    video, audio = json.loads(clip.stdout)["streams"]
    assert int(video["nb_read_frames"]) == hi - lo
    assert audio["duration_ts"] == (hi - lo) * 800
    assert ask("review", parent, "--event", "Bell", "--occurrence", "2")["match"] == "unavailable"
    child = ask("render", parent, "--fps", "30", "--from-tick", "41")
    assert child["id"] != parent and child["frames"] == 20
    assert ask("review", child["id"], "--event", "Apex")["frame"]["index"] == 12
    assert json.loads(Path(child["manifest"]).read_text())["parent"] == parent
    assert ask(*basic, "--scene", "silent", "--frames", "1")["frames"] == 1
    for fault in ("repeat", "missing", "extra", "size", "digest", "order", "silent"):
        r = ask(*basic, fault=fault, success=False)
        assert r["state"] == "failed"
        assert not (Path(r["directory"]) / "movie.mp4").exists()
    r = ask(*basic, fault="outcome", success=False)
    assert r["state"] == "complete" and not r["verified"]["gameplay"]
    with Popen([cli, "capture", *basic], cwd=project, env=dict(os.environ, TEST_FAULT="stall"),
               stdout=PIPE, stderr=PIPE, text=True) as job:
        ident = job.stderr.readline().split()[1]
        assert ask("cancel", ident)["state"] == "cancelling"
        assert json.loads(job.communicate(timeout=10)[0])["state"] == "cancelled"
        assert ask("wait", ident, success=False)["state"] == "cancelled"
    manifest = Path(original["manifest"])
    good = manifest.read_bytes()
    bad = json.loads(good)
    bad["checks"]["digest"] = "wrong"
    manifest.write_text(json.dumps(bad))
    assert "parent end" in ask("render", parent, success=False)["error"]
    manifest.write_bytes(good)
    Path(original["movie"]).write_bytes(b"corrupt")
    assert "changed" in ask("verify", parent, success=False)["error"]
    ask("--fps", "59", success=False)
    ask("--size", "191x108", success=False)
    ask("review", "../escape", "--event", "Apex", success=False)
    print("Capture, audio, review, re-render, silent track, cancellation and negative controls passed.")
