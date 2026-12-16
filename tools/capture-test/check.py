"""Black-box tests. Pass an absolute or relative path to the aionios binary."""
import json
import os
from pathlib import Path
from shutil import copy, which
from subprocess import PIPE, Popen, run
import sys
from tempfile import TemporaryDirectory


cli = Path(sys.argv[1]).resolve()
example = Path(__file__).resolve().parent


def ask(*args, fault="", success=True, **env):
    output = run([cli, "capture", *args], cwd=project, env=dict(os.environ, TEST_FAULT=fault, **env),
                 timeout=40, stdout=PIPE, stderr=PIPE, text=True)
    assert (output.returncode == 0) == success, (args, fault, output.stdout, output.stderr)
    return json.loads(output.stdout)


with TemporaryDirectory(prefix="capture with spaces ") as folder:
    project = Path(folder)
    for name in ("adapter.py", "aionios.json"):
        copy(example / name, project)
    assert ask("list")["scenes"] == ["orbit", "silent"]
    assert ask("list")["color"]["adapterHdr"]
    # Legacy projects can only supply sRGB. Exercise their original sequence
    # and the fail-closed behavior of an explicit HDR requirement.
    config = json.loads((project / "aionios.json").read_text())
    del config["modules"]["capture"]["hdr"]
    (project / "aionios.json").write_text(json.dumps(config))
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
    assert original["output"]["signal"] == "srgb" and original["output"]["reason"]
    assert "HDR required" in ask(*basic, "--color", "hdr", success=False)["error"]
    config = json.loads((project / "aionios.json").read_text())
    config["modules"]["capture"]["hdr"] = True
    (project / "aionios.json").write_text(json.dumps(config))
    # Fail the actual encoder discovery, separately from an unsupported
    # adapter. All other commands use the real toolchain, including SDR.
    limited = project / "ffmpeg"
    limited.write_text("""#!/bin/sh
for item in "$@"; do
    if [ "$item" = "-encoders" ]; then echo "libx264 aac"; exit 0; fi
done
exec "$TEST_FFMPEG" "$@"
""")
    limited.chmod(0o755)
    env = dict(TEST_FFMPEG=which("ffmpeg"), PATH=str(project) + os.pathsep + os.environ["PATH"])
    fallback = ask(*basic, "--frames", "2", **env)
    assert fallback["output"]["signal"] == "srgb"
    assert fallback["output"]["reason"] == "no Main 10 encoder available"
    refused = ask(*basic, "--color", "hdr", success=False, **env)
    assert "no Main 10 encoder" in refused["error"]
    hdr = ask(*basic, fault="ramp")
    assert hdr["output"]["signal"] == "pq2020", hdr
    assert 960 <= hdr["maxCll"] <= 1040 and 315 <= hdr["maxFall"] <= 340
    assert Path(hdr["heatmap"]).is_file()
    stats = ask("verify", hdr["id"])["media"]["luminance"]
    assert stats == json.loads(Path(hdr["luminance"]).read_text())
    assert stats["aboveWhite"] > stats["pixels"] * 0.23
    assert sum(stats["histogramY"]) == stats["pixels"]
    cut = ask("review", hdr["id"], "--event", "Apex")
    info = run(["ffprobe", "-v", "error", "-show_streams", "-of", "json", cut["clip"]],
               check=True, text=True, stdout=PIPE)
    assert json.loads(info.stdout)["streams"][0]["color_transfer"] == "smpte2084"
    assert ask(*basic, "--color", "sdr")["output"]["signal"] == "srgb"
    assert ask(*basic, fault="unsupported")["output"]["reason"] == "float attachment unavailable"
    assert ask(*basic, "--color", "hdr", fault="unsupported", success=False)["state"] == "failed"
    assert ask(*basic, fault="signal", success=False)["state"] == "failed"
    assert "P010" in ask(*basic, fault="format", success=False)["error"]
    assert ask(*basic, "--color", "hdr", "--frames", "1")["output"]["signal"] == "pq2020"
    ask(*basic, "--color", "unsupported", success=False)
    assert ask(*basic, fault="missing", success=False)["state"] == "failed"
    Path(hdr["heatmap"]).write_bytes(b"corrupt")
    assert "heatmap.png" in ask("verify", hdr["id"], success=False)["error"]
    # The live encoder may warm up internally. Its first published picture
    # must still be the first observed sample, with the original timestamp.
    config = json.loads((project / "aionios.json").read_text())
    config["modules"]["capture"]["live"] = True
    (project / "aionios.json").write_text(json.dumps(config))
    live = [*basic, "--scene", "silent", "--color", "hdr", "--mode", "live"]
    movie = ask(*live, fault="live")
    assert movie["frames"] == 6
    ask("verify", movie["id"])
    raw = run(["ffmpeg", "-v", "error", "-i", movie["movie"], "-f", "rawvideo", "-pix_fmt",
               "yuv420p10le", "-fps_mode", "passthrough", "pipe:1"], stdout=PIPE, check=True).stdout
    stride = 192 * 108 * 3
    assert len(raw) == 6 * stride
    for i, code in enumerate([573, 509, 723, 425, 313, 620]):
        assert abs(int.from_bytes(raw[i*stride:i*stride+2], "little") - code) <= 4
    assert "timestamps disagree" in ask(*live, fault="bad-pts", success=False)["error"]
    print("Live HDR preserves all six source pictures, the first PTS and irregular intervals.")
    print("HDR ramp, heat map, fallbacks and strict signal verification passed.")
    print("Capture, audio, review, re-render, silent track, cancellation and negative controls passed.")
