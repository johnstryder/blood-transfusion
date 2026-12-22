"""Puts the two recordings side by side on one clock, with captions. Usage: cut.py PLAN.json OUT.mp4"""
import json, subprocess, sys
from PIL import Image, ImageDraw, ImageFont
plan = json.load(open(sys.argv[1])); FPS = 30; W, H = 1920, 1080
F = __import__("os").path.join(__import__("os").path.dirname(__import__("os").path.abspath(__file__)), "../app/fonts/")
anton = lambda n: ImageFont.truetype(F + "Anton-Regular.ttf", n)
mono = lambda n: ImageFont.truetype(F + "IBMPlexMono-Medium.ttf", n)
INK, WHITE, GREY, GROUND = (227, 37, 63), (245, 242, 238), (150, 146, 140), (0, 0, 0)
w, h = 880, 739; Y = 232; XS = (60, 980)

class Clip:
    def __init__(s, c):
        s.start = c["start"]; s.box = c.get("crop"); vf = f"fps={FPS}"
        if s.box: vf += ",crop={2}:{3}:{0}:{1}".format(*s.box)
        vf += f",scale={w}:{h}:flags=lanczos"
        s.p = subprocess.Popen(["ffmpeg", "-loglevel", "error", "-i", c["file"], "-vf", vf, "-f", "rawvideo", "-pix_fmt", "rgb24", "-"], stdout=subprocess.PIPE)
        s.i = -1; s.img = None
    def at(s, wall):
        want = max(0, int((wall - s.start) * FPS))
        while s.i < want:
            b = s.p.stdout.read(w * h * 3)
            if len(b) < w * h * 3: s.i = 10**9; break
            s.i += 1; s.last = b
        return Image.frombytes("RGB", (w, h), s.last)

def ease(x): x = max(0.0, min(1.0, x)); return x * x * (3 - 2 * x)
def faded(img, a): return Image.eval(img, lambda v: int(v * a)) if a < 1 else img
def drop(d, x, y, hh):
    import math
    ww = hh * .714; pts = []
    for i in range(120):
        t = i / 120 * 2 * math.pi
        pts.append((x + ww / 2 + math.sin(t) * abs(math.sin(t / 2)) ** 1.35 * 1.18 * ww / 2, y + hh * (1 - math.cos(t)) / 2))
    d.polygon(pts, fill=INK)

clips = [Clip(c) for c in plan["clips"]]
out = subprocess.Popen(["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{W}x{H}", "-r", str(FPS), "-i", "-",
    "-f", "lavfi", "-i", "anullsrc=r=44100:cl=stereo", "-shortest", "-c:v", "libx264", "-preset", "medium", "-crf", "15", "-pix_fmt", "yuv420p", "-profile:v", "high",
    "-color_primaries", "bt709", "-color_trc", "bt709", "-colorspace", "bt709", "-vf", "scale=out_color_matrix=bt709", "-c:a", "aac", "-b:a", "128k", "-movflags", "+faststart", sys.argv[2]], stdin=subprocess.PIPE)
now = 0.0
# Each piece shows wall-clock seconds a..b, `speed` times faster than life, under one caption.
for n, piece in enumerate(plan["pieces"]):
    a, b, speed = piece["from"], piece["to"], piece.get("speed", 1)
    frames = int((b - a) / speed * FPS)
    for k in range(frames):
        t = k / FPS; im = Image.new("RGB", (W, H), GROUND)
        for c, x, name in zip(clips, XS, plan["names"]):
            im.paste(c.at(a + t * speed), (x, Y))
        d = ImageDraw.Draw(im)
        for x, name in zip(XS, plan["names"]):
            d.rectangle((x - 1, Y - 1, x + w, Y + h), outline=(52, 50, 48))
            d.text((x, Y + h + 18), name, font=mono(28), fill=GREY)
        if speed > 1: d.text((XS[1] + w, Y + h + 18), f"{speed:g}x speed", font=mono(28), fill=GREY, anchor="ra")
        if piece.get("say"):
            layer = Image.new("RGB", (W, 150), GROUND)
            e = ease(t / .3) if piece.get("new", True) else 1
            ImageDraw.Draw(layer).text((60, 20 + int((1 - e) * 14)), piece["say"], font=anton(84), fill=WHITE)
            im.paste(faded(layer, e), (0, 50))
        if n == 0 and t < .4: im = faded(im, ease(t / .4))
        out.stdin.write(im.tobytes())
for k in range(int(plan["end"]["seconds"] * FPS)):
    t = k / FPS; im = Image.new("RGB", (W, H), GROUND); d = ImageDraw.Draw(im)
    f = anton(190); tw = d.textlength("BLOOD TRANSFUSION", font=f); x = (W - tw - 175) / 2
    drop(d, x, 330, 190); d.text((x + 175, 293), "BLOOD TRANSFUSION", font=f, fill=INK)
    for i, s in enumerate(plan["end"]["lines"]):
        d.text((W / 2, 640 + i * 62), s, font=mono(38), fill=WHITE if i == 0 else GREY, anchor="mm")
    out.stdin.write(faded(im, ease(t / .35)).tobytes())
out.stdin.close(); out.wait()
for c in clips: c.p.kill()
