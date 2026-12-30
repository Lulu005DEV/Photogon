#!/usr/bin/env python3
"""Opens the files that `export_samples` wrote with programs other than Photogon.

    PHOTOGON_SAMPLE_DIR=/tmp/samples cargo test -p photogon-core --test export_samples
    python3 -I scripts/verify-exports.py /tmp/samples

Needs Pillow (with WebP and AVIF), pypdf, psd-tools, and the command line tools
qpdf, pdfinfo, pdftoppm and rsvg-convert. Exits 1 if any check fails.
"""
import subprocess
import sys
import tempfile
from pathlib import Path

from PIL import Image
from pypdf import PdfReader
from psd_tools import PSDImage

failures = []


def check(name, ok, detail=""):
    print(("ok    " if ok else "FAIL  ") + name + (f"  ({detail})" if detail and not ok else ""))
    if not ok:
        failures.append(name)


def near(a, b, tol):
    return all(abs(x - y) <= tol for x, y in zip(a, b))


def frames(path):
    """Every frame as RGBA, and the time each stays, and the file's loop info."""
    with Image.open(path) as im:
        out, times = [], []
        for i in range(getattr(im, "n_frames", 1)):
            im.seek(i)
            out.append(im.convert("RGBA"))
            times.append(im.info.get("duration"))
        return out, times, im.info.get("loop")


def run(*cmd):
    return subprocess.run(cmd, capture_output=True, text=True)


# The picture: gradient (green rises left to right, blue rises downwards) with a
# see-through hole at (10..40, 10..30) and a red ellipse centred at (110, 60).
RED = (255, 0, 0, 255)


def main(folder):
    d = Path(folder)

    # --- flat pictures ---
    for name in ("export.gif", "export.tga", "export.bmp", "export.tif"):
        path = d / name
        if not path.exists():
            check(f"{name} exists", False)
            continue
        with Image.open(path) as im:
            im = im.convert("RGBA")
            check(f"{name} is 160 x 100", im.size == (160, 100), im.size)
            check(f"{name} has the red ellipse", near(im.getpixel((110, 60)), RED, 6), im.getpixel((110, 60)))
            if name != "export.bmp":
                check(f"{name} keeps the see-through hole", im.getpixel((20, 20))[3] == 0, im.getpixel((20, 20)))

    with Image.open(d / "export.tif") as im:
        check("export.tif says 144 dpi", all(abs(v - 144) < 1 for v in im.info.get("dpi", (0, 0))), im.info.get("dpi"))
    with Image.open(d / "half.png") as im:
        check("half.png is 80 x 50", im.size == (80, 50), im.size)
        check("half.png says 144 dpi", all(abs(v - 144) < 1 for v in im.info.get("dpi", (0, 0))), im.info.get("dpi"))

    # --- AVIF ---
    with Image.open(d / "export.avif") as im:
        im = im.convert("RGBA")
        check("export.avif is 160 x 100", im.size == (160, 100), im.size)
        check("export.avif has the red ellipse", near(im.getpixel((110, 60)), RED, 40), im.getpixel((110, 60)))
        check("export.avif keeps the hole", im.getpixel((20, 20))[3] < 40, im.getpixel((20, 20)))

    # --- PDF ---
    pdf = d / "export.pdf"
    r = run("qpdf", "--check", str(pdf))
    check("qpdf --check passes", r.returncode == 0, r.stdout + r.stderr)
    reader = PdfReader(str(pdf))
    check("PDF has one page", len(reader.pages) == 1, len(reader.pages))
    box = reader.pages[0].mediabox
    check("PDF page is 80 x 50 points (160 x 100 px at 144 dpi)", abs(float(box.width) - 80) < 0.5 and abs(float(box.height) - 50) < 0.5, (box.width, box.height))
    with tempfile.TemporaryDirectory() as tmp:
        r = run("pdftoppm", "-r", "144", "-png", str(pdf), f"{tmp}/page")
        check("pdftoppm draws the page", r.returncode == 0, r.stderr)
        shot = next(Path(tmp).glob("page*.png"), None)
        if shot:
            with Image.open(shot) as im:
                im = im.convert("RGBA")
                check("PDF page draws as 160 x 100", im.size == (160, 100), im.size)
                check("PDF page has the red ellipse", near(im.getpixel((110, 60)), RED, 8), im.getpixel((110, 60)))

    # --- SVG ---
    for name, size in (("export.svg", (160, 100)), ("half.svg", (80, 50))):
        with tempfile.TemporaryDirectory() as tmp:
            out = Path(tmp) / "out.png"
            r = run("rsvg-convert", "-o", str(out), str(d / name))
            check(f"rsvg-convert reads {name}", r.returncode == 0, r.stderr)
            if out.exists():
                with Image.open(out) as im:
                    im = im.convert("RGBA")
                    check(f"{name} draws as {size[0]} x {size[1]}", im.size == size, im.size)
                    spot = (size[0] * 110 // 160, size[1] * 60 // 100)
                    check(f"{name} has the red ellipse", near(im.getpixel(spot), RED, 8), im.getpixel(spot))

    # --- PSB ---
    psb = PSDImage.open(d / "layers.psb")
    check("PSB is version 2", psb.version == 2, psb.version)
    check("PSB is 160 x 100", psb.size == (160, 100), psb.size)
    check("PSB has two layers", [l.name for l in psb] == ["Gradient", "Ellipse"], [l.name for l in psb])

    # --- animation ---
    for name in ("animated.gif", "animated-lossless.webp", "animated-lossy.webp"):
        shots, times, loop = frames(d / name)
        exact = not name.endswith("lossy.webp") and name != "animated.gif"
        tol = 6 if exact or name == "animated.gif" else 40
        check(f"{name} has 3 frames", len(shots) == 3, len(shots))
        check(f"{name} frame times are 100, 300, 500 ms", times == [100, 300, 500], times)
        # A GIF holds the repeats after the first play; a WebP holds the plays.
        want = 2 if name.endswith(".gif") else 3
        check(f"{name} repeats as it should ({want})", loop == want, loop)
        if len(shots) == 3:
            check(f"{name} frame 1 has no ellipse", not near(shots[0].getpixel((110, 60)), RED, 60), shots[0].getpixel((110, 60)))
            check(f"{name} frame 2 has the ellipse in the middle", near(shots[1].getpixel((110, 60)), RED, tol), shots[1].getpixel((110, 60)))
            check(f"{name} frame 3 has the ellipse moved", near(shots[2].getpixel((50, 30)), RED, tol), shots[2].getpixel((50, 30)))
            check(f"{name} frame 3 has nothing left in the old place", not near(shots[2].getpixel((110, 60)), RED, 60), shots[2].getpixel((110, 60)))

    print()
    print("ALL EXPORT CHECKS PASSED" if not failures else f"{len(failures)} CHECK(S) FAILED")
    return 1 if failures else 0


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    sys.exit(main(sys.argv[1]))
