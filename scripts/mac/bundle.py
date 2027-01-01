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

PROJECT = "org.photogon.project"
LARGE = "com.adobe.photoshop-large-image"


def kind(name, role, rank, *types):
    """Files that the Finder may open with Photogon. An "Owner" opens them on a
    double click; an "Alternate" is offered under Open With."""
    return {
        "CFBundleTypeName": name,
        "CFBundleTypeRole": role,
        "LSHandlerRank": rank,
        "LSItemContentTypes": list(types),
    }


about = {
    "CFBundleDevelopmentRegion": "en",
    "CFBundleDisplayName": "Photogon",
    "CFBundleDocumentTypes": [
        kind("Photogon project", "Editor", "Owner", PROJECT),
        kind("Photoshop picture", "Editor", "Alternate", "com.adobe.photoshop-image", LARGE),
        kind(
            "Picture",
            "Editor",
            "Alternate",
            "public.png",
            "public.jpeg",
            "public.tiff",
            "com.compuserve.gif",
            "com.microsoft.bmp",
            "org.webmproject.webp",
            "com.truevision.tga-image",
            "com.ilm.openexr-image",
            "public.radiance",
            "public.avif",
        ),
        kind("iPhone photo", "Viewer", "Alternate", "public.heic", "public.heif"),
        kind("Camera raw photo", "Viewer", "Alternate", "public.camera-raw-image"),
        kind("Drawing", "Viewer", "Alternate", "public.svg-image", "com.adobe.pdf"),
    ],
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
    # What a Mac does not know by itself: Photogon's own files, and, before
    # some version, large Photoshop ones.
    "UTExportedTypeDeclarations": [
        {
            "UTTypeIdentifier": PROJECT,
            "UTTypeDescription": "Photogon project",
            "UTTypeConformsTo": ["public.data", "public.content"],
            # The second ending is from version 0.1.0.
            "UTTypeTagSpecification": {"public.filename-extension": ["photogon", "lamina"]},
        }
    ],
    "UTImportedTypeDeclarations": [
        {
            "UTTypeIdentifier": LARGE,
            "UTTypeDescription": "Large Photoshop picture",
            "UTTypeConformsTo": ["public.image"],
            "UTTypeTagSpecification": {"public.filename-extension": ["psb"]},
        }
    ],
}
with open(contents / "Info.plist", "wb") as f:
    plistlib.dump(about, f)
(contents / "PkgInfo").write_text("APPL????")
print(app)
