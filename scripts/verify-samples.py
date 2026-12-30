"""Reads Photogon's sample files with other programs and checks them.

    PHOTOGON_SAMPLE_DIR=/some/dir cargo test -p photogon-core --test samples
    python -I scripts/verify-samples.py /some/dir

Uses Pillow (with LittleCMS), tifffile, OpenCV, OpenEXR (the reference
library) and psd-tools, none of which share code with Photogon.
Nothing here is Photoshop.
"""

import io
import os
import sys

os.environ["OPENCV_IO_ENABLE_OPENEXR"] = "1"
import cv2  # noqa: E402
import numpy as np  # noqa: E402
import tifffile  # noqa: E402
from PIL import Image, ImageCms  # noqa: E402

W, H = 64, 48
failures = []


def check(name, ok, detail=""):
    print(("ok   " if ok else "FAIL ") + name + (f"  {detail}" if detail and not ok else ""))
    if not ok:
        failures.append(name)


def gradient():
    x = np.arange(W) / 63.0
    y = np.arange(H) / 47.0
    return np.stack(
        [np.broadcast_to(x, (H, W)), np.broadcast_to(y[:, None], (H, W)), np.full((H, W), 0.5)],
        axis=-1,
    )


def srgb_to_linear(v):
    return np.where(v <= 0.04045, v / 12.92, ((v + 0.055) / 1.055) ** 2.4)


def close(a, b, tol):
    return float(np.max(np.abs(np.asarray(a, float) - np.asarray(b, float))))  <= tol


def maxdiff(a, b):
    return float(np.max(np.abs(np.asarray(a, float) - np.asarray(b, float))))


def png_checks(d):
    for name, bits in (("gradient8.png", 8), ("gradient16.png", 16)):
        path = os.path.join(d, name)
        im = Image.open(path)
        dpi = im.info.get("dpi", (0, 0))
        check(f"{name} dpi 300", abs(dpi[0] - 300) < 0.05 and abs(dpi[1] - 300) < 0.05, dpi)
        check(f"{name} has an ICC profile", bool(im.info.get("icc_profile")))
        check(f"{name} has XMP", b"Photogon" in str(im.info).encode())
        raw = cv2.imread(path, cv2.IMREAD_UNCHANGED)
        want_type = np.uint8 if bits == 8 else np.uint16
        check(f"{name} stores {bits} bits", raw.dtype == want_type, raw.dtype)
        rgb = raw[..., 2::-1] if raw.shape[2] >= 3 else raw
        want = np.rint(gradient() * (2**bits - 1))
        check(f"{name} pixels match", maxdiff(rgb, want) <= 1, maxdiff(rgb, want))


def jpeg_checks(d):
    im = Image.open(os.path.join(d, "gradient8.jpg"))
    dpi = im.info.get("dpi", (0, 0))
    check("jpg dpi 300", abs(dpi[0] - 300) < 0.05, dpi)
    check("jpg has an ICC profile", bool(im.info.get("icc_profile")))
    check("jpg EXIF make is Acme", im.getexif().get(0x010F) == "Acme", im.getexif().get(0x010F))
    check("jpg has XMP", b"Photogon" in im.info.get("xmp", b""))
    want = np.rint(gradient() * 255)
    check("jpg pixels within JPEG error", maxdiff(np.asarray(im.convert("RGB")), want) <= 8)


def tiff_checks(d):
    for name, dtype in (("gradient8.tif", np.uint8), ("gradient16.tif", np.uint16)):
        with tifffile.TiffFile(os.path.join(d, name)) as tf:
            page = tf.pages[0]
            tags = {t.name: t.value for t in page.tags.values()}
            arr = page.asarray()
        check(f"{name} dtype", arr.dtype == dtype, arr.dtype)
        xr = tags.get("XResolution")
        check(f"{name} 300 dpi", xr is not None and abs(xr[0] / xr[1] - 300) < 0.05 and tags.get("ResolutionUnit").name == "INCH", xr)
        check(f"{name} has ICC and XMP", "InterColorProfile" in tags and b"Photogon" in bytes(tags.get("XMP", b"")))
        bits = 8 * arr.dtype.itemsize
        check(f"{name} pixels", maxdiff(arr[..., :3], np.rint(gradient() * (2**bits - 1))) <= 1)
    with tifffile.TiffFile(os.path.join(d, "gradient32.tif")) as tf:
        page = tf.pages[0]
        arr = page.asarray()
        tags = {t.name: t.value for t in page.tags.values()}
    check("gradient32.tif is float32", arr.dtype == np.float32, arr.dtype)
    check("gradient32.tif linear values", maxdiff(arr[..., :3], srgb_to_linear(gradient())) <= 2e-3, maxdiff(arr[..., :3], srgb_to_linear(gradient())))
    xr = tags.get("XResolution")
    check("gradient32.tif 300 dpi", xr is not None and abs(xr[0] / xr[1] - 300) < 0.05)


def hdr_checks(d):
    want = srgb_to_linear(gradient())
    import OpenEXR

    exr = OpenEXR.File(os.path.join(d, "gradient32.exr")).channels()["RGBA"].pixels
    check("gradient32.exr opens in OpenEXR as float32", exr.dtype == np.float32 and exr.shape == (H, W, 4))
    check("gradient32.exr linear values", maxdiff(exr[..., :3], want) <= 2e-3, maxdiff(exr[..., :3], want))
    check("gradient32.exr is opaque", float(exr[..., 3].min()) == 1.0)
    raw = cv2.imread(os.path.join(d, "gradient32.hdr"), cv2.IMREAD_UNCHANGED)
    check("gradient32.hdr opens in OpenCV as float32", raw is not None and raw.dtype == np.float32)
    if raw is not None:
        # Radiance keeps about 1% precision: one shared exponent per pixel.
        err = maxdiff(raw[..., 2::-1], want)
        check("gradient32.hdr linear values", err <= 0.02, err)


def cmyk_checks(d):
    srgb = ImageCms.createProfile("sRGB")
    results = {}
    for name in ("cmyk8", "cmyk16"):
        with tifffile.TiffFile(os.path.join(d, name + ".tif")) as tf:
            page = tf.pages[0]
            arr = page.asarray()
            tags = {t.name: t.value for t in page.tags.values()}
        want_type = np.uint8 if name == "cmyk8" else np.uint16
        check(f"{name}.tif is separated CMYK", arr.shape == (H, W, 4) and arr.dtype == want_type and page.photometric.name == "SEPARATED", (arr.shape, arr.dtype, page.photometric))
        icc = tags.get("InterColorProfile")
        check(f"{name}.tif embeds a CMYK profile", bool(icc))
        xr = tags.get("XResolution")
        check(f"{name}.tif 300 dpi", xr is not None and abs(xr[0] / xr[1] - 300) < 0.05)
        results[name] = (arr, icc)
        if not icc:
            continue
        prof = ImageCms.ImageCmsProfile(io.BytesIO(bytes(icc)))
        check(f"{name}.tif profile colour space", prof.profile.xcolor_space.strip() == "CMYK", prof.profile.xcolor_space)
        ink8 = arr if name == "cmyk8" else np.rint(arr / 257.0).astype(np.uint8)
        back = ImageCms.applyTransform(Image.fromarray(np.ascontiguousarray(ink8), "CMYK"),
                                       ImageCms.buildTransform(prof, srgb, "CMYK", "RGB", renderingIntent=1))
        ref = np.asarray(Image.open(os.path.join(d, name + "-rgb.png")).convert("RGB"))
        diff = np.abs(np.asarray(back).astype(float) - ref.astype(float))
        # Two colour engines and an 8-bit round trip through the inks. The
        # biggest differences are saturated greens at the edge of the gamut.
        stats = f"mean {diff.mean():.2f}, p99 {np.percentile(diff, 99):.1f}, max {diff.max():.0f}"
        print(f"     {name}.tif versus LittleCMS (relative colorimetric): {stats}")
        check(f"{name}.tif through LittleCMS matches Photogon's own RGB view",
              diff.mean() <= 1.5 and np.percentile(diff, 99) <= 5 and diff.max() <= 12, stats)
    a8, a16 = results.get("cmyk8", (None,))[0], results.get("cmyk16", (None,))[0]
    if a8 is not None and a16 is not None:
        check("cmyk16 agrees with cmyk8", maxdiff(a16 / 257.0, a8) <= 2, maxdiff(a16 / 257.0, a8))


def psd_checks(d):
    im = Image.open(os.path.join(d, "gradient8.psd"))
    check("psd size and mode", im.size == (W, H) and im.mode in ("RGB", "RGBA"), (im.size, im.mode))
    check("psd pixels", maxdiff(np.asarray(im.convert("RGB")), np.rint(gradient() * 255)) <= 1)
    try:
        from psd_tools import PSDImage
    except ImportError:
        print("skip psd_tools is not installed (Pillow read the file instead)")
        return
    psd = PSDImage.open(os.path.join(d, "gradient8.psd"))
    res = psd.image_resources.get_data(1005)
    # Resolution is stored as 16.16 fixed point, in pixels per inch.
    check("psd resolution 300 ppi", res is not None and abs(res.horizontal / 65536 - 300) < 0.05 and res.horizontal_unit == 1, res.horizontal)
    check("psd keeps the ICC profile", psd.image_resources.get_data(1039) is not None)
    check("psd XMP kept", b"Photogon" in bytes(psd.image_resources.get_data(1060) or b""))
    check("psd composite matches", maxdiff(np.asarray(psd.composite(apply_icc=False).convert("RGB")), np.rint(gradient() * 255)) <= 1)


def gradient_map_checks(d):
    """A four-colour Gradient Map adjustment layer, read by psd-tools."""
    try:
        from psd_tools import PSDImage
        from psd_tools.constants import Tag
    except ImportError:
        print("skip psd_tools is not installed")
        return
    psd = PSDImage.open(os.path.join(d, "gradient-map.psd"))
    layers = [l for l in psd.descendants() if l.kind == "gradientmap"]
    check("gradient map layer found", len(layers) == 1, [l.kind for l in psd.descendants()])
    gm = layers[0].tagged_blocks.get_data(Tag.GRADIENT_MAP)
    stops = [(s.location / 4096, [round(c / 257) for c in s.color[:3]]) for s in gm.color_stops]
    want = [(0, [0, 0, 0]), (1 / 3, [200, 0, 0]), (2 / 3, [250, 200, 0]), (1, [255, 255, 255])]
    check("gradient map keeps all four stops", len(stops) == 4, stops)
    check(
        "gradient map stop positions and colours",
        all(abs(a[0] - b[0]) < 0.002 and a[1] == b[1] for a, b in zip(stops, want)),
        stops,
    )


def new_adjustment_checks(d):
    """Photo Filter, Channel Mixer, Selective Color, Color Lookup, ranged
    Hue/Saturation and six-slider Black & White, read by psd-tools."""
    try:
        from psd_tools import PSDImage
        from psd_tools.constants import Tag
    except ImportError:
        print("skip psd_tools is not installed")
        return
    path = os.path.join(d, "new-adjustments.psd")
    psd = PSDImage.open(path)
    by = {l.name: l for l in psd.descendants()}
    kinds = {n: by[n].kind for n in ("Photo", "Mixer", "Selective", "Lookup", "HueSat", "BW") if n in by}
    want = {
        "Photo": "photofilter", "Mixer": "channelmixer", "Selective": "selectivecolor",
        "Lookup": "colorlookup", "HueSat": "huesaturation", "BW": "blackandwhite",
    }
    check("new adjustment layers have the right kinds", kinds == want, kinds)
    if kinds != want:
        return
    get = lambda n, t: by[n].tagged_blocks.get_data(t)
    pf = get("Photo", Tag.PHOTO_FILTER)
    check(
        "photo filter colour and density",
        [round(c / 257) for c in pf.color_components[:3]] == [10, 120, 200] and pf.density == 3500 and pf.luminosity == 0,
        (pf.color_components, pf.density),
    )
    check("channel mixer red row", get("Mixer", Tag.CHANNEL_MIXER).data[:3] == [90, 5, 5])
    sc = get("Selective", Tag.SELECTIVE_COLOR)
    check("selective color reds row", sc.data[1] == (-20, 10, 30, -5) and sc.method == 1, sc.data[:2])
    hs = get("HueSat", Tag.HUE_SATURATION)
    check("hue/saturation master", tuple(hs.master) == (10, -5, 2), hs.master)
    raw = open(path, "rb").read()
    at = raw.find(b"hue2")
    block = raw[at + 8 : at + 8 + int.from_bytes(raw[at + 4 : at + 8], "big")]
    # Four bytes, colorize (6) and master (6), then six 14-byte range records
    # that end in hue, saturation and lightness shifts.
    ranges = [tuple(int.from_bytes(block[16 + 14 * i + 8 + 2 * k : 16 + 14 * i + 10 + 2 * k], "big", signed=True) for k in range(3)) for i in range(6)]
    check("hue/saturation range shifts (read from the raw block)", ranges[4] == (15, -30, 10) and ranges[0] == (0, 0, 0), ranges)
    bw = get("BW", Tag.BLACK_AND_WHITE)
    mixes = [bw[k] for k in (b"Rd  ", b"Yllw", b"Grn ", b"Cyn ", b"Bl  ", b"Mgnt")]
    tint = [round(bw[b"tintColor"][k]) for k in (b"Rd  ", b"Grn ", b"Bl  ")]
    check("black and white six sliders and tint", mixes == [40, 60, 30, 70, 20, 80] and bw[b"useTint"] and tint == [225, 211, 179], (mixes, tint))
    lut = get("Lookup", Tag.COLOR_LOOKUP)
    check("color lookup keeps its name", getattr(lut[b"Nm  "], "value", lut[b"Nm  "]).strip("\x00") == "id.cube", lut[b"Nm  "])


def slice_checks(d):
    """Two user slices in a PSD, read by psd-tools."""
    try:
        from psd_tools import PSDImage
    except ImportError:
        print("skip psd_tools is not installed")
        return
    psd = PSDImage.open(os.path.join(d, "slices.psd"))
    block = psd.image_resources.get_data(1050)
    check("psd slices resource found", block is not None)
    if block is None:
        return
    items = [(s.name, tuple(s.bbox)) for s in block.data.items]
    check(
        "psd slices carry their names and boxes",
        items == [("Header", (10, 10, 60, 40)), ("Slice 2", (70, 40, 110, 80))],
        items,
    )


def guide_checks(d):
    """Three guides in a PSD, read by psd-tools."""
    try:
        from psd_tools import PSDImage
        from psd_tools.constants import Resource
    except ImportError:
        print("skip psd_tools is not installed")
        return
    psd = PSDImage.open(os.path.join(d, "guides.psd"))
    block = psd.image_resources.get_data(Resource.GRID_AND_GUIDES_INFO)
    check("psd guides resource found", block is not None)
    if block is None:
        return
    # psd-tools lists (location in 32nds of a pixel, direction) pairs; 1 is horizontal.
    found = sorted((loc / 32, "horizontal" if direction else "vertical") for loc, direction in block.data)
    check(
        "psd guides carry their positions and directions",
        found == [(30.0, "vertical"), (45.0, "horizontal"), (95.5, "vertical")],
        found,
    )


def text_checks(d):
    """An editable text layer with mixed styles, read by psd-tools."""
    try:
        from psd_tools import PSDImage
    except ImportError:
        print("skip psd_tools is not installed")
        return
    psd = PSDImage.open(os.path.join(d, "rich-text.psd"))
    layers = [l for l in psd.descendants() if l.kind == "type"]
    check("text layer is a type layer", len(layers) == 1, [l.kind for l in psd.descendants()])
    if not layers:
        return
    layer = layers[0]
    check("text is kept", layer.text.replace("\r", "\n").strip() == "Hello big world\nSecond line here", layer.text)
    engine = layer.engine_dict
    fonts = [f["Name"].value if hasattr(f["Name"], "value") else str(f["Name"]) for f in layer.resource_dict["FontSet"]]
    check("both Outfit faces are named", "Outfit-Regular" in fonts and "Outfit-Bold" in fonts, fonts)
    lengths = [int(x) for x in engine["StyleRun"]["RunLengthArray"]]
    check("style runs cover the text", sum(lengths) >= len("Hello big world\nSecond line here"), lengths)
    check("style runs split where the styles change", len(lengths) >= 4, lengths)
    sizes = []
    for run in engine["StyleRun"]["RunArray"]:
        sheet = run["StyleSheet"]["StyleSheetData"]
        sizes.append(round(float(sheet.get("FontSize", 0))))
    check("a run has the larger size", 40 in sizes and 28 in sizes, sizes)
    paras = engine["ParagraphRun"]["RunArray"]
    check("two paragraphs are described", len(paras) == 2, len(paras))
    just = [int(p["ParagraphSheet"]["Properties"].get("Justification", 0)) for p in paras]
    check("second paragraph is right aligned", just == [0, 1], just)


if __name__ == "__main__":
    folder = sys.argv[1]
    for fn in (png_checks, jpeg_checks, tiff_checks, hdr_checks, cmyk_checks, psd_checks, gradient_map_checks, new_adjustment_checks, slice_checks, guide_checks, text_checks):
        try:
            fn(folder)
        except Exception as error:  # report every failure, not just the first
            check(fn.__name__, False, repr(error))
    print(f"\n{len(failures)} failed")
    sys.exit(1 if failures else 0)
