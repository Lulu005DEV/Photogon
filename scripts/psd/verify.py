"""Opens PSD files that Photogon wrote in five other programs and says what
each of them finds.

    PHOTOGON_SAMPLE_DIR=/some/dir cargo test -p photogon-core --test psd_for_others
    npm install --prefix /some/node ag-psd
    python -I scripts/psd/verify.py /some/dir /some/node

Needs psd-tools, Pillow, ImageMagick, node with ag-psd, GIMP and Krita (with
xvfb-run); a program that is missing is said to be. Beside each file lie its
picture (.png) and its layers (.tsv) as Photogon has them. None of the programs
shares code with Photogon, and none of them is Photoshop.
"""

import io
import logging
import os
import subprocess
import sys
import tempfile
import warnings
import zipfile
from xml.etree import ElementTree

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import numpy as np  # noqa: E402
from PIL import Image  # noqa: E402

from layout import Layout  # noqa: E402

logging.disable(logging.CRITICAL)
warnings.simplefilter("ignore")
TEMP = tempfile.mkdtemp()


def fresh(name):
    """A place for a program's output, without what an earlier one left."""
    path = os.path.join(TEMP, name)
    if os.path.exists(path):
        os.remove(path)
    return path


def run(*words):
    return subprocess.run(words, capture_output=True, text=True, timeout=240)


def rows(text):
    """Layers as Photogon lists them: depth, kind, visible, clipped, opacity,
    name, text."""
    return [(line.split("\t") + [""] * 7)[:9] for line in text.splitlines() if line]


def flat(picture):
    """Any picture as 8-bit RGB over white."""
    picture = picture.convert("RGBA")
    white = Image.new("RGBA", picture.size, "white")
    return np.asarray(Image.alpha_composite(white, picture).convert("RGB"), float)


def psd_tools(file):
    from psd_tools import PSDImage

    kinds = {"pixel": "pixels", "smartobject": "smart", "group": "group", "type": "type", "shape": "shape"}
    fills = ("solidcolorfill", "gradientfill", "patternfill")
    psd, out = PSDImage.open(file), []

    def go(group, deep):
        for layer in group:
            kind = "fill" if layer.kind in fills else kinds.get(layer.kind, "adjustment")
            text = layer.text.replace("\r", "\\n") if layer.kind == "type" else ""
            clipped = str(int(layer.clipping))
            seen = [str(deep), kind, str(int(layer.visible)), clipped, f"{layer.opacity / 255:.2f}", layer.name, text]
            out.append(seen + [""] * 2)
            if layer.is_group():
                go(layer, deep + 1)

    go(psd, 0)
    return out, psd.topil()


def ag_psd(file, node):
    raw = fresh("ag.raw")
    done = run("node", os.path.join(HERE, "read.js"), node, file, raw)
    if done.returncode:
        raise RuntimeError(done.stderr.strip().splitlines()[-1][:120] if done.stderr else "failed")
    size = Image.open(file[:-3] + "png").size
    data = open(raw, "rb").read() if os.path.exists(raw) else b""
    good = len(data) == size[0] * size[1] * 4
    return rows(done.stdout), Image.frombytes("RGBA", size, data) if good else None


def gimp(file):
    layers, picture = fresh("gimp.tsv"), fresh("gimp.png")
    script = open(os.path.join(HERE, "list.scm")).read()
    code = "\n".join(line for line in script.splitlines() if not line.startswith(";"))
    code = code.replace("FILE", file).replace("LIST", layers).replace("PICTURE", picture)
    run("gimp-console-2.10", "-i", "-d", "-f", "-b", code.replace("\n", " "), "-b", "(gimp-quit 1)")
    return rows(open(layers).read()), Image.open(picture)


def krita(file):
    kra = fresh("krita.kra")
    run("xvfb-run", "-a", "krita", "--export", "--export-filename", kra, file)
    archive, out = zipfile.ZipFile(kra), []
    tag = "{http://www.calligra.org/DTD/krita}"

    def go(node, deep):
        for layer in reversed(node.find(f"{tag}layers") if node.find(f"{tag}layers") is not None else []):
            a = layer.attrib
            kind = {"grouplayer": "group", "shapelayer": "shape", "adjustmentlayer": "adjustment"}
            seen = [str(deep), kind.get(a["nodetype"], "pixels"), a["visible"], "0", f"{int(a['opacity']) / 255:.2f}", a["name"], ""]
            out.append(seen + [""] * 2)
            go(layer, deep + 1)

    go(ElementTree.fromstring(archive.read("maindoc.xml")).find(f"{tag}IMAGE"), 0)
    return out, Image.open(io.BytesIO(archive.read("mergedimage.png")))


def magick(file):
    out = run("identify", "-format", "%s\t%[label]\n", file).stdout
    picture = fresh("magick.png")
    run("convert", file + "[0]", "-colorspace", "sRGB", "-depth", "8", picture)
    names = [line.split("\t")[1] for line in out.splitlines() if not line.startswith("0\t")]
    return [["", "", "", "", "", name, "", "", ""] for name in names], Image.open(picture)


def compare(mine, theirs, wanted):
    """What `theirs` lacks of the columns in `wanted`."""
    if len(mine) != len(theirs):
        return [f"{len(theirs)} layers for {len(mine)}"]
    out = []
    for a, b in zip(mine, theirs):
        for i, what in wanted.items():
            same = abs(float(a[i]) - float(b[i])) < 0.011 if what == "opacity" else a[i] == b[i]
            if not same:
                out.append(f"{a[5]}: {what} {b[i]!r} for {a[i]!r}")
    return out


def main(folder, node):
    tree = {0: "depth", 2: "visible", 4: "opacity", 5: "name"}
    programs = {
        "psd-tools": (psd_tools, {**tree, 1: "kind", 3: "clipped", 6: "text"}),
        "ag-psd": (lambda f: ag_psd(f, node), {**tree, 1: "kind", 3: "clipped", 6: "text"}),
        "GIMP": (gimp, tree),
        "Krita": (krita, tree),
        "ImageMagick": (magick, {5: "name"}),
    }
    print("| File | Layout | " + " | ".join(programs) + " |")
    told = []
    for name in sorted(f[:-4] for f in os.listdir(folder) if f.endswith(".psd")):
        file = os.path.join(folder, name + ".psd")
        mine = rows(open(file[:-3] + "tsv").read())
        picture = flat(Image.open(file[:-3] + "png"))
        wrong = Layout(open(file, "rb").read()).check()
        cells = ["ok" if not wrong else f"{len(wrong)} faults"]
        told += [f"{name}, layout: {w}" for w in wrong]
        for program, (read, wanted) in programs.items():
            try:
                layers, theirs = read(file)
                lacks = compare(mine, layers, wanted)
                told += [f"{name}, {program}: {x}" for x in lacks]
                cell = "layers ok" if not lacks else f"{len(lacks)} differ"
                if theirs is None:
                    cell += ", no picture"
                else:
                    d = np.abs(flat(theirs) - picture).max(axis=2)
                    cell += f", {d.mean():.1f} / {d.max():.0f}"
            except Exception as e:  # a program may fail in any way it likes
                cell = f"FAILED {type(e).__name__}"
                told.append(f"{name}, {program}: {e}")
            cells.append(cell)
        print(f"| {name} | " + " | ".join(cells) + " |", flush=True)
    print("\n" + "\n".join(told))


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
