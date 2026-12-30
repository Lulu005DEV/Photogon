"""Puts Photogon.app together from the finished program.

usage: bundle.py PROGRAM VERSION FOLDER   (makes FOLDER/Photogon.app)
"""
import io
import pathlib
import plistlib
import shutil
import subprocess
import sys

from PIL import Image

root = pathlib.Path(__file__).resolve().parents[2]
program, version, folder = sys.argv[1:4]
app = pathlib.Path(folder) / "Photogon.app"
contents = app / "Contents"
(contents / "MacOS").mkdir(parents=True, exist_ok=True)
(contents / "Resources").mkdir(exist_ok=True)

target = contents / "MacOS" / "Photogon"
shutil.copyfile(program, target)
target.chmod(0o755)

# The same picture as on Windows, with the wider empty border Mac icons have.
drawn = subprocess.run(
    ["rsvg-convert", "-w", "880", "-h", "880", str(root / "assets" / "icon.svg")],
    check=True,
    capture_output=True,
).stdout
whole = Image.new("RGBA", (1024, 1024))
whole.alpha_composite(Image.open(io.BytesIO(drawn)).convert("RGBA"), (72, 72))
whole.save(contents / "Resources" / "Photogon.icns")

about = {
    "CFBundleDevelopmentRegion": "en",
    "CFBundleDisplayName": "Photogon",
    "CFBundleExecutable": "Photogon",
    "CFBundleIconFile": "Photogon",
    "CFBundleIdentifier": "org.photogon.editor",
    "CFBundleInfoDictionaryVersion": "6.0",
    "CFBundleName": "Photogon",
    "CFBundlePackageType": "APPL",
    "CFBundleShortVersionString": version,
    "CFBundleSupportedPlatforms": ["MacOSX"],
    "CFBundleVersion": version,
    "LSApplicationCategoryType": "public.app-category.graphics-design",
    "LSMinimumSystemVersion": "11.0",
    "NSHighResolutionCapable": True,
    "NSHumanReadableCopyright": "Copyright (C) 2026 Lulu005DEV. GNU GPL version 3, no warranty.",
    "NSPrincipalClass": "NSApplication",
    "NSSupportsAutomaticGraphicsSwitching": True,
}
with open(contents / "Info.plist", "wb") as f:
    plistlib.dump(about, f)
(contents / "PkgInfo").write_text("APPL????")
print(app)
