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
