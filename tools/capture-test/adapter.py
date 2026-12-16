"""A tiny standalone CPU adapter for testing the protocol without a GPU."""
import hashlib
import json
import math
import os
from pathlib import Path
import struct
import sys
import time


def send(record):
    print(json.dumps(record), flush=True)


request = json.loads(input())
job = Path(request["directory"])
settings = request["settings"]
sound = settings["scene"] != "silent"
fault = os.getenv("TEST_FAULT")
hdr = settings["output"]["signal"] == "pq2020"
if hdr:
    if fault == "unsupported":
        send(dict(hdrUnavailable="float attachment unavailable"))
        sys.exit(0)
    send(dict(signal="pq2020", format="p010le"))
tape = b"orbit/1\n120\n"
if request["replay"]:
    assert Path(request["replay"]).read_bytes() == tape
(job / "replay.aion").write_bytes(tape)
if settings["mode"] == "live":
    # A fixture for the observed clock protocol, never a performance claim.
    # Distinct first and last frames expose pre-roll leaks and off-by-one cuts.
    assert hdr and not sound and fault in ("live", "bad-pts")
    w, h = settings["width"], settings["height"]
    frames = []
    for i, (pts, tick, code) in enumerate([(0, 1, 573), (16215, 2, 509), (33700, 5, 723),
                                           (66802, 8, 425), (83710, 10, 313), (100105, 13, 620)]):
        payload = struct.pack("<H", code << 6) * (w * h) + struct.pack("<H", 512 << 6) * (w * h // 2)
        send(dict(index=i, tick=tick, pts=pts, bytes=len(payload)))
        sys.stdout.buffer.write(payload)
        frames.append(dict(index=i, tick=tick, pts=pts, pending=False, interpolated=False))
    send(dict(schema=1, first=1, end=14, hz=120, audio=False, identity="fixture",
              observed=dict(frames=len(frames), durationUs=116973)))
    s = json.loads(input())
    assert s["frames"] == len(frames)
    send(dict(schema=1, through=13, digest="fixture", width=w, height=h, color="pq2020",
              events=[], quality=settings["quality"], presentation={"camera": "fixed"}, gameplay=True))
    if fault == "bad-pts":
        frames[1]["pts"] += 1
    send(frames)
    send(dict(through=13, digest="fixture", expectedSound=False, details={}))
    sys.exit(0)

send(dict(schema=1, first=1, end=121, hz=120, audio=sound, identity="orbit/1"))
s = json.loads(input())
w, h = settings["width"], settings["height"]
last = s["end"] - 1
digest = hashlib.sha256(tape + str(last).encode()).hexdigest()
events = [dict(tick=t, name=n) for t, n in [(1, "Bell"), (10, "Apex"), (89, "Apex"), (120, "Bell")] if t <= last]
send(dict(schema=1, through=last, digest=digest, width=w + int(fault == "size"),
          height=h, color="pq2020" if hdr and fault != "signal" else "srgb", events=events, quality=settings["quality"],
          presentation={"camera": "fixed"}, gameplay=fault != "outcome"))
for i in range(s["frames"]):
    if fault == "stall":
        time.sleep(60)
    if i == 2 and fault == "missing":
        sys.exit(1)
    t = s["first"] + s["stride"] * i
    a = 2 * math.pi * t / 120
    x, y = int(w * (.5 + .32 * math.cos(a))), int(h * (.5 + .32 * math.sin(a)))
    radius = max(1, min(w, h) // 20)
    if hdr:
        # P010 sample codes derived independently, neutral Rec.2020 at
        # ~8 and ~600 nits. Use a static reference ramp for codec tests.
        def word(code):
            return struct.pack("<H", code << 6)

        if fault == "ramp":
            # Black, 100 nits, 203 nits, 1000 nits.
            row = b"".join(word(v) * (w // 4) for v in (64, 509, 573, 723))
            pixels = bytearray(row * h)
        else:
            pixels = bytearray(word(313) * (w * h))
            for row in range(y - radius, y + radius + 1):
                r = int(math.sqrt(radius * radius - (row - y)**2))
                start = (row * w + x - r) * 2
                pixels[start:start + (2*r+1)*2] = word(674) * (2*r+1)
        pixels += word(512) * (w * h // 2)
        if fault == "format":
            pixels[0] |= 1
    else:
        pixels = bytearray(b"\x16\x25\x44\xff" * (w * h))
        for row in range(y - radius, y + radius + 1):
            r = int(math.sqrt(radius * radius - (row - y)**2))
            start = (row * w + x - r) * 4
            pixels[start:start + (2*r+1)*4] = b"\xff\xbe\x5d\xff" * (2*r+1)
    send(dict(index=0 if fault == "repeat" else i, tick=t + int(fault == "order"), bytes=len(pixels)))
    sys.stdout.buffer.write(pixels)
    sys.stdout.buffer.flush()
if sound:
    with (job / "audio.f32").open("wb") as audio:
        for i in range(s["samples"]):
            value = 0 if fault == "silent" else .15 * math.sin(2 * math.pi * 440 * i / 48000)
            audio.write(struct.pack("<f", value))
send(dict(through=last, digest="bad" if fault == "digest" else digest, expectedSound=sound, details={}))
if fault == "extra":
    send(dict(index=i+1, tick=t+s["stride"], bytes=0))
