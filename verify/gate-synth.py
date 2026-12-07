import math
import random
import struct
import sys
import wave
from pathlib import Path

out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
RATE = 16000


def save(name, samples):
    with wave.open(str(out / name), "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(
            b"".join(
                struct.pack("<h", max(-32768, min(32767, int(v * 32767)))) for v in samples
            )
        )


def silence(sec):
    return [0.0] * int(RATE * sec)


def white(sec, amp, seed):
    rnd = random.Random(seed)
    return [rnd.gauss(0, amp) for _ in range(int(RATE * sec))]


def clicks(sec, seed):
    rnd = random.Random(seed)
    a = [0.0] * int(RATE * sec)
    for start in range(0, len(a), RATE // 5):
        for i in range(min(int(RATE * 0.015), len(a) - start)):
            a[start + i] = rnd.gauss(0, 0.25) * math.exp(-i / (RATE * 0.003))
    return a


def hum(sec, amp, freq):
    return [
        amp * math.sin(2 * math.pi * freq * i / RATE) for i in range(int(RATE * sec))
    ]


for sec in (0.6, 1.2, 1.9, 4.2):
    save(f"silence-{sec}s.wav", silence(sec))
    save(f"white-{sec}s.wav", white(sec, 0.01, 7))
    save(f"clicks-{sec}s.wav", clicks(sec, 11))
save("hum-100hz-4s.wav", hum(4, 0.02, 100))
print(f"gate synth WAVs -> {out}")
