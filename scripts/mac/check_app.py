"""Checks Photogon.app the way a Mac does before it starts one.

For each processor in the program: which system it needs, that every library it
names is one that macOS has, that every page of it matches the signature, and
that the signature covers the description and the list of files beside it.

usage: check_app.py Photogon.app
"""
import base64
import hashlib
import pathlib
import plistlib
import struct
import sys

NAMES = {0x0100000C: "arm64", 0x01000007: "x86_64"}
app = pathlib.Path(sys.argv[1])
contents = app / "Contents"
info = plistlib.loads((contents / "Info.plist").read_bytes())
whole = (contents / "MacOS" / info["CFBundleExecutable"]).read_bytes()
bad = []


def check(what, ok):
    print(("  ok   " if ok else "  BAD  ") + what)
    if not ok:
        bad.append(what)


def commands(data):
    at = 32
    for _ in range(struct.unpack_from("<I", data, 16)[0]):
        kind, size = struct.unpack_from("<II", data, at)
        yield kind, data[at : at + size]
        at += size


def directory(data, blob, sealed):
    """The list of checksums of the pages, and those of the files around."""
    (_, _, version, flags, hashes, _, special, pages, limit, size, _, _, page) = struct.unpack_from(
        ">IIIIIIIIIBBBB", blob, 0
    )
    check(f"signed ad hoc (version {version:x}, {pages} pages)", bool(flags & 2) and size == 32)
    step = 1 << page
    code = data[:limit]
    wrong = 0
    for i in range(pages):
        at = hashes + i * size
        wrong += hashlib.sha256(code[i * step : (i + 1) * step]).digest() != blob[at : at + size]
    check("every page matches the signature", wrong == 0 and pages == -(-limit // step))
    for slot, content in sealed.items():
        at = hashes - slot * size
        right = slot <= special and hashlib.sha256(content).digest() == blob[at : at + size]
        check(f"the signature covers part {slot}", right)


def slice_of(name, data):
    print(name)
    signature = None
    for kind, c in commands(data):
        if kind == 0x32:
            system, least = struct.unpack_from("<II", c, 8)
            version = f"{least >> 16}.{least >> 8 & 255}"
            check(f"for macOS {version}", system == 1 and version == info["LSMinimumSystemVersion"])
        if kind in (0xC, 0x80000018, 0x8000001F):
            path = c[struct.unpack_from("<I", c, 8)[0] :].rstrip(b"\0").decode()
            check(path, path.startswith(("/usr/lib/", "/System/Library/Frameworks/")))
        if kind == 0x1D:
            signature = struct.unpack_from("<II", c, 8)
    if signature is None:
        return check("is signed", False)
    start, length = signature
    check("the signature is at the end", start + length == len(data))
    blob = data[start:]
    parts = {}
    for i in range(struct.unpack_from(">I", blob, 8)[0]):
        slot, at = struct.unpack_from(">II", blob, 12 + 8 * i)
        parts[slot] = blob[at : at + struct.unpack_from(">I", blob, at + 4)[0]]
    sealed = {
        1: (contents / "Info.plist").read_bytes(),
        3: (contents / "_CodeSignature" / "CodeResources").read_bytes(),
    }
    if 2 in parts:
        sealed[2] = parts[2]
    directory(data, parts[0], sealed)


magic = struct.unpack_from(">I", whole, 0)[0]
if magic == 0xCAFEBABE:
    for i in range(struct.unpack_from(">I", whole, 4)[0]):
        cpu, _, offset, size, align = struct.unpack_from(">IIIII", whole, 8 + 20 * i)
        check("starts on a page", offset % (1 << align) == 0 and align >= 12)
        slice_of(NAMES[cpu], whole[offset : offset + size])
else:
    slice_of(NAMES[struct.unpack_from("<I", whole, 4)[0]], whole)

print("files")
listed = plistlib.loads((contents / "_CodeSignature" / "CodeResources").read_bytes())["files2"]
for file in sorted(p for p in contents.rglob("*") if p.is_file()):
    name = str(file.relative_to(contents))
    if name in ("Info.plist", "PkgInfo", "_CodeSignature/CodeResources") or name.startswith("MacOS/"):
        continue
    entry = listed.get(name, {}).get("hash2")
    entry = base64.b64decode(entry) if isinstance(entry, str) else entry
    check(name, entry == hashlib.sha256(file.read_bytes()).digest())
sys.exit(f"{len(bad)} wrong" if bad else print("all right"))
