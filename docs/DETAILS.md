# Photogon in detail

What is simpler than its name says, what was never tried, which cameras are known, what there will
not be, and what lies where on your computer.

## What is basic or untested

- **CMYK, Lab, Grayscale and Multichannel** pictures keep their own numbers, at 8 and 16 bits.
  Painting, fills, masks, blend modes, Levels, Curves, the Channels panel and Info work on them.
  Simpler than in Photoshop:
  - The selection tools go by how colors look on the screen, not by the amounts of ink.
  - Healing, Content-Aware work and the filters that rearrange a picture (Liquify, Mosaic, Wave and
    their like) work on the RGB look of a picture and separate the result again.
  - In Lab, blend modes other than Normal are worked out in RGB. In CMYK, Hue/Saturation, Color
    Balance and other adjustments made for light leave the black as it is.
  - Trap goes by handbook values for how dark each ink is, and the dot gain of gray and spot colors
    is a formula with a middle value, not a measured curve.
  - The colors of text in a CMYK PSD are written as RGB.
  - Conversions were compared with another program's (littleCMS), not with Photoshop or a press proof.
    Photogon brings one press profile (FOGRA39L, coated paper) and uses the ones installed in Windows;
    Adobe's are not included.
- **32-bit pictures** hold amounts of light, as in Photoshop. The color picker cannot pick colors
  brighter than white, and tools that Photoshop refuses at 32 bits work here. 32-bit pictures from
  older Photogon versions keep their old blending until you choose Image > Mode > Blend in Linear Light.
- **What uses a trained model, and what does not.** Three models can be downloaded in
  Preferences > Image Processing. They run on your computer, work offline and send nothing.
  - *BiRefNet lite* (224 MB): Select Subject, Remove Background, Refine Hair in Select and Mask, and
    the Subject mask in Camera Raw. In the trial on 20 photos it was better than the way without a
    model on 14, the same on 4, and neither was good on 2.
  - *EfficientSAM* (41 MB): Object Selection, its object finder, Select Sky, the sky that Sky
    Replacement goes over, and the Sky mask in Camera Raw. In the same trial: better on 10, the same on 7, worse on 3. It does not know the word
    sky: on 24 photos it found all 13 skies, but also took two plain backdrops for one. A box round nearly all of
    the picture uses BiRefNet if it is there, because it says so little about what is meant.
  - *LaMa* (206 MB): the Remove tool, large spots of the Spot Healing Brush, Edit > Fill > Content-Aware, and the Content-Aware Fill window.
    Better on 8 of 20, the same on 7, neither good on 5. Holes that fill most of the picture come out dark or
    smeared.
  Nothing else in Photogon uses a model. None of them makes pictures from words.
- **BASIC without those models:** Object Selection, Select Subject, Select Sky, Remove Background and
  Remove; and always Quick Selection, Selection Brush, the edges of Select and Mask, and Focus
  Area. They go by color, edges and sharpness, and Select Sky takes any even part that hangs down from the
  top edge for a sky, a plain wall as well. So
  they miss on hair, glass, busy backgrounds and unusual skies. The Refine
  Edge Brush and Decontaminate Colors compare each pixel with the colors on both
  sides of the edge; hair the color of what is behind it is lost.
- **Updates: UNTESTED on a real Mac and a real Windows PC.** Looking for a new version, downloading and checking it were
  tried with a small server, and replacing itself with a real AppImage. What a download has to be is the size and the SHA-256
  fingerprint that GitHub gives for it. A Mac app has to be in Applications, or another folder that you may write to.
- **UNTESTED:** showing HDR on
  an HDR display; soft proofing and the gamut
  warning as judged on a calibrated monitor (the math is tested; the screen is
  assumed to be sRGB). Nothing here could check either.
- **PSD, PSB and layered TIFF files as Photoshop reads them: UNTESTED.** Since 0.3.3 Photogon
  writes nearly everything a PSD can hold, in the form that 852 public files made by Photoshop
  and other programs have. Every one of them was opened, saved and opened again, and what was
  written was read back by another program's reader (`psd-tools`; `psdtags` for TIFF). None was
  opened in Photoshop itself.
- **Still saved as pixels in a PSD, with a warning that names the layer:** text on a path
  (Photoshop keeps the path in a block nobody has described; opening it works), frames, and
  smart objects with a filter whose stored form is not known, a Puppet Warp or one of the
  named warps. A linked file is put inside. Color samplers, the ruler, variables, the timeline
  and the look part of a layer comp are not in a PSD. Indexed, Bitmap and Duotone pictures
  are saved as RGB or Grayscale.
- **PDF/X-4 and TIFF files with spot colors: UNTESTED at a printer.** They were read back with other
  programs (`qpdf`, `poppler`, `tifffile`, `Pillow`). Photoshop's own way of storing a spot channel in a
  TIFF could not be checked: if one looks inverted, use Image > Adjustments > Invert on that channel.
- **BASIC:** Artboards cannot be nested in groups, and have no guides of their own.
- **BASIC:** Tidy Layers. It names layers after their words, shape or main color; it does not
  know what is in a picture.
- **Photogon's own formulas:** Light, Color and Vibrance, Clarity and Dehaze, and Grain. They
  have the sliders of Photoshop's new adjustments, but the results were not compared with
  Photoshop, so the same numbers will look different.
- **Partly tested:** Photoshop brush files (`.abr`). Reading was checked on five files made in
  Photoshop (45 brushes, from two open projects). Files written by Photogon have the same records
  in the same order and another program reads them, but Photoshop itself has not opened one yet.
- **Photogon's own formulas:** bristles, wearing points, spray, the Height and Linear Height
  modes of a texture, how fast the Mixer Brush picks up, mixes and dries, the marks of the Art
  History styles, Find Edges, noise gradients (the same number gives other bands than in
  Photoshop), Impressionist, and the effect tools and Smudge. All that fades in one brush shares
  one number of steps.
- **BASIC:** Remove, Content-Aware Move and the crop's "Fill new areas". They
  use one classical patch-matching fill with no learned model, so they work on
  repeating textures, sky, grass and similar, and may repeat things in
  structured or large holes, and they do not understand shadows or
  reflections. Spot Healing uses the same fill with a small setting.
- **BASIC:** Match Color (matches the colors of another open picture in a
  luma and color-difference space, with no selection or layer options; with Source on None it
  changes the picture's own brightness, strength of color and cast);
  Replace Color; Equalize; Auto Tone, Auto Contrast and Auto Color; Clarity,
  Dehaze, HDR Toning and Grain (Photogon's own algorithms, so they will not look
  like Photoshop's). Replace Color, Equalize and Match
  Color have no Photoshop layer type, so a PSD export writes a neutral layer
  and warns.
- **BASIC:** the filters added in 0.2: Radial, Surface, Shape and Smart
  blur, Shear, Oil Paint (two controls), Extrude
  (blocks only), Tiles, Fibres, Flame, Tree, Picture Frame, Lens Flare,
  Max/Min with an octagon shape. Each one's tooltip says what it leaves out.
- **BASIC:** the 47 effects of the Filter Gallery (Photoshop's names, groups and sliders, Photogon's own
  formulas, not measured); Lens Correction (own
  formulas, no lens profiles); Adaptive Wide Angle (an equidistant fisheye turned rectilinear,
  nothing else).
- **Photogon's own formulas in the big windows:** Liquify (no face tools: they need AI),
  Vanishing Point, Content-Aware Fill, Blur Gallery, Lens Blur, Lighting Effects, Photomerge and
  Merge to HDR Pro. They have the tools and sliders of Photoshop's, but the same number gives a
  similar, not the same, result. Their previews are at most 1400 pixels wide. In a PSD the blurs,
  lights and Displace are saved as pixels, with a warning.
- **Camera Raw** (Filter > Camera Raw Filter, and every raw photo) has its own window with the
  panels, tools and masks of Photoshop's, except person masks, Denoise, Super Resolution and
  generative Remove, which need models Photogon does not have, and Adobe's lens and camera profiles.
  Subject and Sky masks appear once their model is downloaded. The
  sliders have the same names and ranges, but the formulas are Photogon's own or public ones and
  have not been measured against Photoshop: the same number gives a similar, not the same, look.
- **BASIC:** Upscale (the Image Size resampling plus an unsharp mask; it is
  not AI and invents no detail); Sky Replacement (Select Sky plus a color fill
  of thin gaps and of the gaps between leaves, then a drawn sky or an image of your own in a masked layer; the
  ground is not relit and the edge is only as good as Select Sky).
- **UNTESTED:** `.3dl` files from real grading tools (tried on
  files made by the tests).
- **Photoshop's preset files:** gradients (`.grd` from Photoshop 6 on), shapes (`.csh`) and swatches (`.ase`) were read from real
  files. Patterns (`.pat`), styles (`.asl`), swatches (`.aco`) and curves and levels (`.acv`, `.alv`) were only tried on files made after the
  published descriptions: **UNTESTED** with real ones. Actions (`.atn`) are not read.
- **Scratch disk:** the steps of the history and the pictures of tabs that are not in front move to disk. The picture you work on
  stays in memory, so one that is larger than the memory cannot be opened.
- **BASIC:** color samplers, the ruler, notes and counts. Samplers and the ruler
  are saved in `.photogon` projects only; saving a PSD says so. Slices reopen
  from a PSD as PNG.
- **UNTESTED:** everything a pen does: pressure (from touch events) and, on Windows, its lean,
  turn, wheel and eraser end (from Windows Ink). No tablet has been near this program; it was
  tried with made-up events only. If a pen misbehaves, switch off Preferences > Tools > Use
  Windows Ink for the Pen. The
  Eyedropper picking from outside the Photogon window, and the live color
  readout over the desktop (Windows screen capture through the `xcap` crate,
  never run on real Windows).
- **BASIC:** the type extras of 0.2: character and paragraph styles (copied onto text, not
  linked), Vertical Type and Vertical Type Mask (characters stacked upright;
  no true vertical shaping), and right-to-left text that wraps (laid out in
  logical order on each line).
- **BASIC:** Faux Bold and Faux Italic (outlines thickened and slanted, not
  Photoshop's own method); Optical kerning (the white between two outlines in 24
  bands). Spelling knows American
  English only.
- **UNTESTED:** color emoji (only Noto Color Emoji was tried, under Linux, not
  Windows' emoji font).
- **BASIC:** Curvature Pen (its handle rule is not Photoshop's). Merge Shape
  Components is left out.
- **BASIC:** Rotate View (the Crop box, Slice boxes, clone-source preview and the path tools'
  marquee boxes stay upright while the view is turned). Skew, Distort, Perspective,
  Warp and Puppet Warp turn text and shape layers into pixels (Free Transform does not);
  a smart object stays one, whatever is done to it. Blur, Sharpen and Smudge are on `N`;
  `R` is Rotate View.
- **A key that is not there:** Enter to go to the first field of the options bar.
- **Caps Lock** pressed while another program is in front is noticed on Windows and Linux with the next letter you type, not before.
- **BASIC:** the workspace. Smart Guides (edge and center lines while
  moving layers; no spacing readout); a second pane
  or a new window on a picture (zoom and pan only, no drawing, apart from a tab
  in its own window, which works like the main window); the Histogram (counted
  from a sample on pictures over two million pixels; of the pixels as stored,
  not of the proof or screen profile); the tool cursors Photogon draws (a ring
  at the brush size, or a crosshair with the tool's icon); options bar presets
  (the settings a tool's bar changes, nothing more); extra tool keys (the group
  letters keep working); hiding menu entries (the Filter menu's entries cannot
  be hidden, and two separators can end up side by side).
- **UNTESTED:** more than one monitor, high-DPI scaling, the operating system's
  own window behavior (snapping, minimizing, restoring a tab's window), real
  full-screen mode, the interface size on a high-DPI display, and the drawn tool
  cursors (all were run under Linux and Wine only).
- **BASIC:** Actions. Recording keeps adjustments, filters, Image Size, rotate and flip of
  the whole image, Flatten, scripts, selections, layers, layer styles, masks, text, shapes,
  fills, Free Transform, and strokes of the Brush, the Pencil and the Eraser. Pasting, gradients
  and the bucket, retouching, the Crop tool, paths and channels are not recorded, and stopping
  a recording says when something was left out. A selection is kept as the area it was, not
  worked out again on another picture. Actions are saved in Photogon's own `.json` format;
  Photoshop `.atn` files are not read.
- **BASIC:** opening SVG and PDF files. SVG is drawn once by
  `resvg` onto a transparent layer (it is not kept as vectors). A PDF page is
  drawn as a picture on white paper at the resolution you choose; text and
  shapes in it are not kept, and password-protected files are refused. For raw
  files see "Raw photos" below.
- **UNTESTED:** AVIF (read and written; Photogon has read only AVIF files its own
  encoder made, and the files it writes were opened by ffmpeg and Pillow) and PSB (Save As with `.psb`).
  Both are labelled in the Save dialog and the Export window.
- **BASIC, new in 0.3:** Auto-Align Layers (Auto, Collage and Reposition; no
  cylinder or sphere, no lens correction; pictures need to share about 40%),
  Auto-Blend Layers (seams and sharpness are found on a grid of at most 1200
  cells a side), Load Files into Stack (its smart object holds the finished
  picture, not the layers), Save for Web (no slices, color table editing, 4-Up or
  animation controls), Shake Reduction (one straight shake for the whole
  picture), Preserve Details in Image Size (not a trained enlarger) and Brush
  Pose.
- **BASIC:** other formats written by Export. GIF is one still picture of at
  most 256 colors with no partial transparency; Save for Web can dither it. PDF holds the
  flattened picture as an image, not text or shapes. SVG keeps plain shape layers
  as vectors only when SVG can hold them exactly as drawn; everything else
  (text, gradients, effects, masks) goes in as one embedded picture. Resize on
  export, several sizes at once and the file-size preview work for every type
  (SVG scales, it is not resampled). Quick Export writes one file next to the
  saved picture with the type chosen in Preferences, and replaces an older file
  of that name.
- **UNTESTED:** Droplets. File ▸ Automate ▸ Batch… ▸ Create Droplet writes a
  `.cmd` and a job file; dropping files on it runs the job with no window. The
  command line was run natively and under Wine, but nobody dropped a file on one
  on a real Windows desktop.
- **BASIC:** Run Script (Rhai) and Variables. A script cannot read files or reach
  the network, runs at most 120 seconds, and from the window it cannot be
  stopped (the window waits). Variables replace text or show and hide a layer
  from a CSV file; replacing a picture is not built. Variables are not kept in
  PSD files.
- **BASIC:** the Timeline (frame animation). A frame is a saved state of the
  layers (shown, opacity, position); you press Update Frame to keep a change in
  the frame, nothing is recorded as you paint. Play is a small preview in the
  panel, not on the canvas. Tween changes opacity and position only, so
  in-between frames of a picture whose layers are whole pictures (an opened GIF
  has no background layer to stay solid) let the transparency show through; keep
  a background layer shown in every frame. A GIF or animated WebP opens as one
  layer and one frame for each picture in it; a GIF that plays once opens as
  repeating for ever. Animated GIF and WebP are written from the frames (GIF has
  256 colors in each frame). The timeline is kept in Photogon projects and not
  in PSD files.
- **Barely tested:** the Mac version. It is built on Linux, for Apple silicon and
  Intel (see "On a Mac" below). 0.4.0 to 0.4.3 have been used on one Mac, where they
  opened, drew, selected and moved; nothing else is known. The eyedropper cannot sample outside the window there, a pen's
  pressure is not known to work, and droplets are `.sh` files.
- **Not built:** a browser version. It would have needed a second file model and
  a rewrite of the threads, and that was judged too risky for the Windows
  program.
- **The Linux version** is made on Ubuntu 24.04, where all of its tests run too, on a screen that
  exists in memory only. The `.deb` was installed and removed there, and the programs in the `.rpm` and
  the AppImage started. Not tried: Fedora, openSUSE and Arch themselves, a real screen with a graphics
  card, a pen, and Wayland. The
  eyedropper cannot sample outside the window, and droplets are `.sh` files.
- **UNTESTED:** everything on a real Windows PC. It was run under Wine only,
  and never beside Adobe Photoshop.

[SPEC.md](SPEC.md) describes the design.

## Raw photos

The sensor's values are read by the `rawler` library (LGPL-2.1; it is a Cargo feature, `raw`, on by
default in `photogon-core`, and can be left out of a build). Everything after that is Photogon's own.

Tried with 84 public sample files; 73 of them open:

- **Canon:** EOS R3, R8 and M50 (CR3), 7D, 70D, 600D, 350D, 400D, 40D (sRAW), 5D Mark II (CR2),
  10D (CRW, not turned the right way up).
- **Nikon:** D3S, D4, D70, D90, D200, D300, D800E, D810, D5100.
- **Sony:** A7 III, A7 IV, A5000, A100, A500, NEX-5N, NEX-7.
- **Fujifilm:** X-E1 and X-E2 (X-Trans), S5500. **Panasonic and Leica:** GF1, GF3, GF7, LX7, D-Lux,
  V-Lux, T, X Vario.
- **Olympus and OM System:** OM-1, TG-4, TG-6, TG-7, E-M5, E-M10, E-P3, E-PL1, E-PL7, E-PM1, E-30,
  E-410, E-600, C-5050, C-8080, SP-350, SP-500, XZ-1.
- **Pentax and Ricoh:** K-1 Mark II, K-x, Q-S1, GR. **Samsung:** NX1, NX20, NX500, NX3000.
  **Others:** DJI Phantom 4, LG Nexus 5X (DNG).

Not opened: Sigma's X3F files, Canon PowerShot Pro70, Samsung Galaxy NX, Panasonic LX3, Fujifilm S5000
(its sensor is turned by 45 degrees), and damaged files. Other cameras that `rawler` knows should
open but were not tried. Each result was compared by eye with what LibRaw makes of the same file, not
with Adobe's or the camera maker's; the colors differ from those.

## iPhone photos

HEIC photos open on a Mac, which has a reader for them: Photogon asks its program `sips` for an ordinary picture, and
opens that. On Linux it asks the tool of libheif (`heif-dec` or `heif-convert`); the package is called `libheif-examples` on
Ubuntu and Debian, `libheif-tools` on Fedora and `libheif` on Arch. On Windows Photogon says what to do instead.

- The photo is copied to the system's folder for temporary files for that moment, and removed again. Nothing is sent anywhere.
- It opens the right way up and keeps its color profile and what the camera noted (File > File Info). The extra brightness for HDR displays and the moving part of a Live Photo
  are left out.
- A HEIC photo that is called `.jpg` by mistake opens as well.
- It is not written: Save asks for another kind of file.
- **UNTESTED on a real Mac.** Tried on Linux with the real tool, and with a stand-in for the one of the Mac.

## Not planned

These are not in Photogon, and there are no buttons, menus or stubs for them.
Each could not be done from where Photogon was built:

- **Generative Fill, Generative Expand and image generation; Prompt to Edit,
  Generative Restyle, Relight and Harmonize; Neural Filters; an AI assistant or
  AI-assisted editor; Generative Recompose; removing a subject's shadows and
  reflections.** They need generative or trained models of the kind Adobe hosts.
  No such model could be trained or hosted here. Photogon can use three smaller,
  open models that find and fill (see above); they do not make pictures from words.
- **Match Font.** It needs a font-recognition model and Adobe Fonts' catalogue.
- **Adobe Fonts, Adobe Stock and Libraries.** They are Adobe's own services and
  licensed content. Photogon uses the fonts installed on the computer.
- **Color Libraries in the Color Picker.** The books behind that button
  (PANTONE, HKS, TOYO and others) are licensed by their owners and may not be
  copied. Type the RGB, Lab or CMYK numbers from a printed book instead.
- **Cloud documents, sharing for review and comments.** They need an account
  system and a server.
- **Version History.** Photoshop keeps old versions of cloud documents on
  Adobe's servers. Photogon has the History panel, snapshots, Revert and
  recovery files on your own computer.
- **Photoshop plug-ins (`.8bf`), Photoshop scripts (JSX and UXP), `.atn` actions,
  the Plugins menu and a marketplace.** They need Adobe's licensed SDK, loading
  other programs' native code (which would break Photogon's no-`unsafe` rule) and
  Photoshop's own scripting engine. Photogon has its own Actions and Rhai scripts.
- **A HEIC reader of its own, and so iPhone photos on Windows.** HEVC, which HEIC photos are packed
  with, carries patent licences. On a Mac and on Linux Photogon asks the system (see "iPhone photos").
- **Opening Illustrator (`.ai`) and EPS files.** AI files hold Adobe-private data
  and EPS needs a PostScript interpreter.
- **Printing.** It needs Win32 print calls (unsafe code) and a real printer to
  test. Ctrl+P says what to do: export to PDF and print the PDF.
- **Video layers and video export.** They need video decoders and encoders, with
  no pure-Rust option. Animated GIF and WebP are as far as Photogon goes.
- **An iPad version.** It needs Apple's toolchain and hardware.
- **Pixel-identical Photoshop results.** Adobe's algorithms are not public.
  Photogon's were worked out from public pictures, formulas and documents and measured on
  953 PSD files with Photoshop's own picture inside: 865 match, 67 are close and 21 differ. A
  match means an average color difference under 1 (CIEDE2000) with at most 1% of the pixels off by 2 or
  more, not that every pixel is the same. What no file could show has Photogon's own formulas and will look different.

## On Windows

Run `photogon_0.4.52_x64-setup.exe`. It installs for the current user only
(`%LOCALAPPDATA%\Photogon`, no administrator rights), adds a Start menu and a
desktop shortcut and opens `.photogon` and `.lamina` files. The installer is not
code-signed, so Windows SmartScreen will warn before it runs.

Installing over 0.1.0 (when the program was called Lamina) or over an earlier
Photogon replaces it in place and keeps your settings (see the next section).

Uninstall from Windows Settings > Apps. It removes the program, its shortcuts,
its file associations and its registry entries. Your settings, brushes, styles
and unsaved-work recovery files stay unless you tick **Delete the application
data** on the first page of the uninstaller; ticked, it also removes
`%APPDATA%\Photogon`, the downloaded models (up to 471 MB in
`%LOCALAPPDATA%\Photogon\models`; Preferences > Image Processing removes them too)
and the `%APPDATA%\Lamina` copy left by 0.1.0. Your
pictures and projects are never touched. (Checked under Wine, not on real
Windows.)

## On a Mac

`photogon_0.4.52_macos.zip` holds `Photogon.app` for macOS 11 and later, on Apple
silicon and Intel. Unpack it and drag it into the Applications folder.

Apple has not checked it, so the first start takes a detour: open it once, close
the message, then go to System Settings > Privacy & Security, scroll down and
choose **Open Anyway**.

- Cmd takes the place of Ctrl and Option that of Alt, in the shortcuts and in the
  hints. Ctrl+Tab goes to the next document.
- Photogon's menus are in its window. The menu at the top of the screen has only
  Services and Quit.
- Quit asks about unsaved work, in the Dock's menu as well.
- Double-clicking a `.photogon` file in the Finder opens it. Pictures, PSD files and camera raw photos keep the program they
  have: right-click one and choose **Open With > Photogon**, or drop it on Photogon in the Dock. To have all files of a kind open in
  Photogon, select one, press Cmd+I, choose Photogon under "Open with" and press **Change All**.
  **UNTESTED:** this was built without a Mac.
- Settings are in `~/Library/Application Support/Photogon`. To remove
  Photogon, put the app and that folder in the Trash.

## On Linux

The `.deb`, the `.rpm` and the AppImage hold the same program. It needs a 64-bit Intel or AMD
processor, glibc 2.28 (2018) or later and a graphics driver for Vulkan or OpenGL. Windows for
opening and saving files come from `xdg-desktop-portal`, which nearly every desktop has.

- Settings are in `~/.config/photogon`, and the downloaded models in the folder `models` in it.
  Removing the program leaves them there; delete the folder if you do not want them any more.
- The AppImage puts nothing into the menu. If it says that FUSE is missing, start it with
  `--appimage-extract-and-run` behind its name.

## If it does not start

Photogon shows an error box if it cannot open its window. Choose a graphics
backend by hand with the `WGPU_BACKEND` environment variable (`dx12`, `vulkan`
or `gl`), for example in PowerShell:

```powershell
$env:WGPU_BACKEND = "vulkan"; & "$env:LOCALAPPDATA\Photogon\photogon.exe"
```

## Files from version 0.1.0 (the program was called Lamina)

Photogon was called Lamina in version 0.1.0. Nothing from that version is lost:

- **Project files.** `.lamina` files still open (the format is the same), and
  Save writes back to the same file. Save As offers `.photogon`.
- **Settings.** The first time Photogon starts with no settings folder of its
  own, it copies the old one (`%APPDATA%\Lamina`) to `%APPDATA%\Photogon`. The
  old folder is left where it is as a backup. If the copy fails you are told,
  nothing half-copied is left, and it is tried again next start. Recent files, brushes, styles,
  patterns, swatches and unsaved-work recovery files come across with it.
- **Installer.** Installing Photogon removes an installed Lamina first (the
  program, its shortcuts and its file association; never your settings or
  projects), then installs Photogon. Both `.photogon` and `.lamina` open with it.
  This was checked under Wine with the real 0.1.0 installer.
- The environment variables are now `PHOTOGON_CONFIG_DIR` (was
  `LAMINA_CONFIG_DIR`) and the other `PHOTOGON_*` ones for testing.
