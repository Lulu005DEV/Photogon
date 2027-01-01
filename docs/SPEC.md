# Photogon: specification

This was written while Photogon was made, phase by phase, and newer sections change what older ones
say. `PROGRESS.md`, which it names here and there, was the working diary and is not published.

Photogon is a layered raster image editor for Windows, macOS and Linux, written in Rust. The name,
icon, tool icons and visual style are original ("graphite and ember": neutral
dark greys with a warm amber accent). Nothing is copied from Adobe.

## 1. Rules (binding)

- Latest stable Rust, 2024 edition. No Electron, Tauri or web views.
- Many small modules; no source file over 250 lines.
- Most files stay at about 150 lines.
- Check crate APIs against the docs for the version in use, not from memory
  (the locked sources in `~/.cargo/registry` are those docs).
- No `unsafe`. No `unwrap`, `expect`, `todo!`, `unimplemented!` outside tests
  (enforced by workspace lints).
- After each feature: `cargo fmt`, `cargo clippy` (warnings are errors) and
  `cargo test` pass, and the app launches cleanly (`scripts/check.sh`).
- Unit test the core crate; test the UI with `egui_kittest`.
- Test PSD round trips early. Anything unsupported is recorded in
  `PROGRESS.md` and the user is warned; data is never silently dropped.
- No fake buttons: anything not built is greyed out.
- Update `PROGRESS.md` after each feature.
- Stop after each phase and test it, including a release build.

## 2. Technology

| Concern | Crate |
|---|---|
| UI and window | `egui` / `eframe`, wgpu backend |
| Parallel compositing | `rayon` |
| PSD | `ag-psd` |
| PNG / JPEG | `image` |
| OpenEXR, Radiance HDR (read and write) | `image` (`exr`, `hdr` features) |
| TIFF 8/16/32-bit, CMYK, resolution, XMP, IPTC, ICC tags | `tiff` |
| ICC colour management | `moxcms` |
| WebP lossy and lossless | `webp` |
| Shapes and paths | `tiny-skia`, `kurbo` |
| Text | `cosmic-text` |
| File dialogs | `rfd` |
| Project format | `serde`, `serde_json`, `zip` |
| Installer | `cargo-packager` (NSIS) |

## 3. Architecture

Cargo workspace with two crates.

- `crates/core` (`photogon-core`): document, layers, tiles, compositing, tools,
  selections, filters, file formats. No UI dependencies.
- `crates/app` (`photogon`): egui interface, GPU texture cache, background jobs.

### 3.1 Tiled storage
`Plane<P>` is a sparse map of 256×256 tiles held in `Arc`s, with a default
value for missing tiles. RGBA layers use `Plane<[u8; 4]>` (straight alpha);
masks and selections use `Plane<u8>`. Writes are copy-on-write
(`Arc::make_mut`), so cloning a document copies pointers, not pixels.

### 3.2 Document model
`Document` holds canvas size, a flat `id -> Layer` map, the root order, the
active layer, the selection and saved paths. Groups list child ids. A layer
has properties (name, visibility, opacity, blend mode, clipping, effects,
kind), a pixel plane, an integer offset and an optional mask. Kinds: raster,
group, adjustment, text, shape. Text and shape layers keep their editable
source and a rasterised cache.

### 3.3 Compositor
One CPU compositor renders any tile or rectangle from a document. The screen
and every export call it, so they cannot disagree. Tiles render in parallel
with rayon. Edits report a dirty rectangle; only those tiles are redrawn and
re-uploaded to their GPU textures.

### 3.4 Undo
An operation clones the document (cheap), mutates it, then `History` records
the difference: only tiles whose `Arc` changed, plus changed layer properties,
added or removed layers and ordering. Undo never stores whole-document pixels.

### 3.5 Threads
The UI thread never does slow work. A compositor thread renders dirty tiles
from document snapshots. A job thread runs filters, open, save and export,
and reports progress back through channels.

### 3.6 Commands
Menus, shortcuts and buttons all dispatch a `Command`. `Command::enabled`
decides whether it is greyed out.

## 4. File layout

```
Cargo.toml                workspace, shared lints
rust-toolchain.toml       stable channel
scripts/                  check.sh, build-windows.ps1, cross-windows.sh, make-icon.py
assets/                   app icon: deep orange tile with a light orange "Pg" (SVG source,
                          PNG, ICO); drawn by scripts/make-icon.py (see 17)
crates/core/src/
  geom.rs color.rs tile/  rectangles, colour maths, tiled planes
  doc/                    document, layer, tree operations
  history/                tile-delta undo and redo
  blend/ composite/       blend modes, compositor, layer effects
  select/                 shapes, wand, combine, feather, outline
  paint/                  brush engine, eraser, clone, heal, fill, gradient
  transform/              free transform, flips, rotate, resize, crop
  adjust/ filter/         adjustments and filters
  vector/ text/           shapes, paths, text rendering
  io/                     project, PSD, PNG/JPEG/WebP
crates/core/tests/        core behaviour and file round trips
crates/app/src/
  app.rs session.rs       app state and document tabs
  commands/ files/        menu commands; background open, save and edits
  canvas/                 view transform, tile textures, overlays
  tools/ transforming/    per-tool pointer handling and options
  shell/ panels/ dialogs/ window layout and interface
  menus.rs jobs.rs        menu bar, background threads
  theme/ icons/           visual style
crates/app/tests/         egui_kittest UI tests
```

## 5. Layout of the window
Menu bar; tool options bar, with search and the workspace switcher at its right
end; tool strip on the left; on the right a column of tab groups (Color,
Properties, Layers and their neighbours) with a column of icons beside it;
document tabs above the canvas; status bar with zoom at the bottom. Dark theme.
The dock is described in 19.5.

## 6. Features by phase

1. **Shell**: workspace, window, menus, panels, new/open/save, zoom and pan.
2. **Layers**: add, delete, duplicate, reorder, rename, opacity, visibility,
   blend modes, merge down, flatten; undo/redo; history panel.
3. **Basic tools**: move, brush, eraser, fill, gradient, eyedropper, crop.
4. **Selections**: rectangle, ellipse, lasso, magic wand; replace, add,
   subtract, intersect; feather; select all, deselect, invert.
5. **Objects**: free transform, text, shapes.
6. **Adjustments and filters**: brightness/contrast, levels, curves,
   hue/saturation, invert, desaturate; blur, sharpen, noise.
7. **Compositing**: layer masks, adjustment layers, groups, clipping masks,
   drop shadow, stroke, outer glow.
8. **Retouch and vector**: clone stamp, healing brush, pen tool and paths.
9. **Files and delivery**: project format, PSD import/export, PNG/JPEG/WebP
   export, Windows installer.

## 7. Shortcuts

V move, M marquee, L lasso, W wand, C crop, I eyedropper, B brush, E eraser,
G fill/gradient, S clone, J heal, T text, U shape, P pen, H hand, Z zoom,
`[` `]` brush size, Shift+`[` `]` hardness, D default colours, X swap colours,
Space pans, Shift+letter cycles the tools that share a key, number keys set
opacity (Shift sets flow), Alt+scroll zooms.

Ctrl+N/O/S, Ctrl+Shift+S, Ctrl+Alt+S (Save a Copy), Ctrl+Z, Ctrl+Shift+Z /
Ctrl+Y, Ctrl+T, Ctrl+J, Ctrl+Shift+J (Layer via Cut), Ctrl+Shift+N (New Layer
dialog), Ctrl+Alt+Shift+N (New Layer at once), Ctrl+E (merge down),
Ctrl+Shift+E (Merge Visible), Ctrl+Alt+E (stamp selected), Ctrl+Alt+Shift+E
(Stamp Visible), Ctrl+Alt+Shift+W (Export), Ctrl+A, Ctrl+D, Ctrl+Shift+D
(Reselect), Ctrl+Shift+I, Ctrl+G, Ctrl+I, Ctrl+L, Ctrl+M, Ctrl+U, Ctrl+F
(command search), Ctrl+Alt+F (last filter), Ctrl+K (Preferences), Ctrl+0,
Ctrl+1, Ctrl+plus/minus. Every shortcut matches its modifiers exactly, so
Ctrl+Shift+D never triggers Ctrl+D. They can all be changed in Preferences.

## 8. Known scope limits
No smart objects or plug-ins. Colour modes other than RGB and Grayscale are
BASIC (section 10.7). PSD limits are listed in `PROGRESS.md`.

## 9. Photogon 0.2 foundations (phase 1)

### 9.1 Selecting several layers
`Tab::chosen` holds the layers picked with Ctrl or Shift. It only counts while
the active layer is in it, so clicking a layer anywhere resets it without
extra bookkeeping. `Tab::targets()` is what a layer command acts on (the
picked layers, bottom first, or just the active one) and `linked_targets()`
adds layers linked to them. Links are a non-zero number on `LayerProps`;
layers sharing it move together.

### 9.2 Protection
`Locks { transparency, pixels, position }` live on the layer. Painting goes
through one gate, `paint::can_paint`, and writes through
`Layer::write_painted`, which keeps alpha when the transparency lock is on.
Moving, aligning and distributing skip position-locked layers. Colour labels
and locks are written to PSD (`io/psd/marks.rs`); links are not, and saving
says so.

### 9.3 Settings and shortcuts
`settings/` holds `Config` (where the folder is: `PHOTOGON_CONFIG_DIR`, else
`%APPDATA%\Photogon`, else `$XDG_CONFIG_HOME/photogon`), `Settings` (JSON, every
field optional, values clamped when read, a damaged file is renamed
`settings.json.bad` and reported) and `Keymap` (the default table plus the
user's changes, stored by command name). Shortcuts are matched by
`commands::exact` with `Modifiers::matches_exact`. The app copies live values
(tool options, colours, shortcuts) into the settings once a second and writes
the file only when the text changed; it also writes on exit. Tests pass no
`Config`, so they never touch a real settings folder.

### 9.4 Recovery
Every `autosave_minutes` each modified tab is written as a project file to
`recovery/` in the settings folder (off the UI thread), with a small `.json`
note holding its name. Saving or closing a tab deletes its copy. At launch any
file left in the folder is offered for recovery. Two Photogon windows open at
once would each offer the other's files; this is not detected.

### 9.5 Project format versions
`manifest.version` is 3 from Photogon 0.2 phase 2 (2 added locks, links and
labels; 3 adds bit depth, print resolution, photo metadata, the colour profile,
the colour mode and channels). Version 1
files open unchanged because every new field has a serde default; a file with
a newer version than the program knows is refused with a clear message.
`crates/core/tests/fixtures/project-0.1.0.lamina` was written by the real 0.1.0
program and a test keeps opening it.

### 9.6 New modules
`commands/arrange.rs stack.rs extra.rs exact.rs` (commands), `settings/`,
`recovery/`, `dialogs/{palette,new_layer,preferences,shortcuts,recover}.rs`,
`menus/{context,file}.rs`, `shell/{tabs,status}.rs`, `files/extra.rs`
(Revert, Save a Copy, Place, drag and drop), `panels/layers/*` (search,
filter, locks, labels). No new crates were added.

## 10. Photogon 0.2 colour depth, modes and metadata (phase 2)

### 10.1 Pixels at three depths
A layer's colour is `tile::Pixels`: an enum of `Plane<[u8;4]>`, `Plane<[u16;4]>`
and `Plane<[f32;4]>` (8, 16 and 32 bits per channel). Everything that edits
pixels reads and writes `Px = [f32; 4]` blocks (straight alpha, nominally
0..1) through `Layer::read_canvas` and `write_canvas`; the storage rounds to
its own depth on write. 8-bit values survive the trip through `f32` exactly,
so 8-bit documents behave as before. Only 32-bit documents keep values above
1.0 or below 0.0. Masks, the selection and saved colours stay 8-bit at every
depth. `Document::depth` is the depth new pixels get; `Document::set_depth`
converts every layer and `match_depth` brings stray layers (text and shape
renders are 8-bit) to it. The app calls `match_depth` after each edit.

### 10.2 What 32-bit means here (until 0.3.3; since 0.3.4 see 25.3)
A 32-bit document holds sRGB-encoded floating point values, not linear light,
so blending, blur and adjustments behave as at the other depths. OpenEXR and
Radiance files are linear: they are converted to encoded values on open and
back to linear on export (`color::srgb_to_linear`, `linear_to_srgb`, which
extend past 1.0 and below 0.0). Display clamps to 0..1; an exposure preview
for the screen is separate from the data. Showing HDR on an HDR display is
not done.

### 10.3 Undo and files
`history::PixelsDelta` stores changed tiles for each depth, or both whole
versions when the depth itself changes. The project format (version 3) stores
each layer's colour planes at their own depth, little-endian, and the document
depth. PSD (ag-psd 0.3.0) reads 16 and 32-bit files only as 8-bit and writes
8-bit, so deeper documents are reduced on PSD export with a warning.

### 10.4 Adjustments
Level, curve and brightness tables hold 4097 floats read with interpolation,
so 16-bit pictures are not squeezed through 256 levels. Exposure, invert,
posterize and the colour adjustments are functions on floats and do not clamp
(Exposure can push a 32-bit picture past white).

### 10.5 Print resolution and metadata
`DocInfo` holds `dpi`, `meta` (EXIF, XMP and IPTC as raw blocks), `icc` and
`mode`. Resolution is written to PNG (pHYs), JPEG (JFIF), TIFF (tags 282, 283,
296), PSD (resolution resource) and the project file; `io::snap_dpi` rounds
values such as 299.9994 that other programs write. EXIF, XMP and IPTC are kept
by PNG (EXIF, XMP), JPEG (all three), TIFF (XMP and IPTC), PSD (all three) and
the project file. WebP, EXR and HDR keep none, and the export says so. EXIF
orientation is applied on open and the tag reset. PNG chunks are written by
`io/embed.rs`; JPEG segments and PSD resource blocks are injected after the
encoder has run.

### 10.6 Colour management
Library: `moxcms` 0.8.1 (see 10.11). `cms::Profile` wraps a parsed profile and
its bytes; `Transform` converts blocks of `Px` (clipping, or extended range for
32-bit). `doc.info.icc` of `None` means sRGB. Assign changes the tag only;
Convert transforms the pixels, text, shape and effect colours (adjustment-layer
colours are not converted). Imported profiles are vetted (`io/icc.rs`): one that
cannot be read, or that is neither RGB nor gray, is dropped with a warning.
Profiles Photogon generates are padded to a multiple of four bytes and carry the
exact D50 illuminant, because libpng silently discards profiles that do not.
`cms::ViewTransform` is the screen path (document profile to sRGB; soft proof
through the proof profile; gamut warning marks colours whose round trip differs
by more than 0.02). It applies to the screen only: export never goes through
it. The screen is assumed to be sRGB; no monitor profile is looked up. The
shipped press profile is FOGRA39L coated (`assets/icc/README.md`).

### 10.7 Colour modes (until 0.3.3; since 0.3.4 see 25.2)
Pixels stay RGB-shaped at every depth. `ColorMode` lives in `DocInfo` and is
undoable (it goes through the info delta). The mode is applied destructively at
conversion and by `ColorMode::finish` at display and export, not re-enforced
after each edit; painting colours are conformed once a frame
(`conform_colours`). Grayscale is luma. Indexed is a palette (median cut,
uniform or web; Floyd-Steinberg dither; alpha thresholded; flattens; 8-bit).
Bitmap is threshold, 8×8 Bayer pattern or error diffusion on white; stored as
8-bit. Duotone is one to four inks with five-point curves in a multiplicative
ink model; the stored picture stays gray. Lab is a tag with derived L, a, b
views (D50), stored as sRGB. CMYK clips pixels to the press gamut and separates
on export to TIFF only. Multichannel flattens and shows derived plates.
Restricted modes (Indexed, Bitmap) grey out filters and adjustments, Apply
Image included; one-channel modes grey out the colour controls.

### 10.8 Channels
`Document::channels` holds alpha and spot channels (`doc/channels.rs`): an id,
a name, a kind and an 8-bit `Plane<u8>`. They are listed in history deltas as
whole lists (tiles are `Arc`-shared, so nothing is copied) and stored in the
project file. Visible channels draw on screen only. Painting directly on a
channel is not offered: make one by Save Selection, Calculations or New Alpha
Channel, and change it with Load Selection or Apply Image. `calc` implements
Apply Image (blend a source into the active pixel layer, inside the selection,
RGB or one colour channel) and Calculations (two sources blended to a gray
plane, kept as a channel, a selection or a new document).

### 10.9 Files that do not keep the new data (until 0.3.3; since 0.3.4 see 25.6)
PSD (`ag-psd` 0.3.0) keeps resolution, XMP, EXIF, IPTC and the profile, but
not alpha or spot channels, modes (saved as RGB) or depth beyond 8 bits; each
is warned about on export. PNG, JPEG, WebP, EXR and HDR export RGB for the
non-RGB modes, with a note. Only TIFF writes separated CMYK (8 or 16 bits, with
the press profile embedded).

### 10.10 Checked against other programs
`scripts/verify-samples.py` reads files written by `tests/samples.rs` with
Pillow (LittleCMS), tifffile, OpenCV, the OpenEXR library and psd-tools. It
found two real faults in generated ICC profiles (see 10.6). None of this is
Photoshop.

### 10.11 New crates, with the three checks
- `tiff` 0.11.3: docs read for the pinned version; MIT; pure Rust.
- `moxcms` 0.8.1 (`extended_range`): docs and source read in the registry copy;
  BSD-3-Clause OR Apache-2.0; pure Rust (its optional SIMD paths hold unsafe
  code inside the crate, which does not affect `#![forbid(unsafe_code)]` here).
- `exr` 1.74 (through `image`'s `exr` feature; BSD-3-Clause) and Radiance HDR
  (`image`'s `hdr` feature; `image` is MIT OR Apache-2.0): pure Rust.
No crate with a C library was added.

## 11. Photogon 0.2 selections and masks (phase 3)

### 11.1 Automatic selection (`core/src/segment`)
No trained model is used here; since 0.3.4 the program can use one in its place (25.1).
Everything works on `segment::Image` (straight RGB in
0..1, made from the visible picture; transparent areas are mid grey) and
returns a mask the size of that image, so it is testable without a window.
- `image`/`magnetic`: gradient edge strength, then a live-wire (Dijkstra over an
  edge-cost map) for the Magnetic Lasso, with automatic fastening points.
- `region`: Quick Selection and Selection Brush. Colour learned under the
  stroke, spread by flood fill with a tolerance and an edge limit.
- `grabcut`, `maxflow`, `cutout`: Object Selection. A GrabCut-style cut (colour
  models and a graph cut) on a copy of at most 192 px, enlarged and given its exact edge
  (30, Exact edges). `subject` seeds the same cut from border colours.
- `sky`: colour, smoothness and connection to the top edge.
- `colour_range`: distance in L*a*b* to sampled colours, hue bands or tonal
  ranges, with a fuzziness range. `focus`: local sharpness.
- `guided`, `refine`: a guided filter fits the mask's edge band to the picture, then
  smooth, contrast, shift and feather. Used by Quick Selection's Enhance Edge.
- `matte` (0.3 Phase 6): Select and Mask. `fit` does the same as `refine` and also
  returns the band; Smart Radius narrows it where the change in the window sits in few
  pixels (`(sum c)^2 / (n * sum c^2)` of the gradient). Where the Refine Edge Brush went,
  alpha is where the pixel's color lies between the colors carried over from the sure
  background and the sure subject (weighted box means at growing radii), trusted only
  where those two differ. `decontaminate` mixes half-selected pixels towards the
  carried subject color.

### 11.1a The Select and Mask workspace (0.3 Phase 6, `app/src/refining`)
`PhotogonApp.refining` holds a `Session` made on a job thread (the picture as an
`Image`, the start mask, the layers below). While it is there `shell` draws
`refining::show` and nothing else, and the ordinary shortcuts are off. A preview of the
document with only the active layer shown locks the document. The masks (`Moment`: the
selection before fitting, and where the Refine Edge Brush went) are canvas-sized; strokes
change them and push the old ones on an undo list of 30. `work::pump` runs `fit` on a job
thread at most 2048 pixels a side; `veil::weave` turns the result into one texture that
covers what is not selected. OK runs `fit` again at full size inside one `edit_job`.

### 11.2 Selections
`select/refine.rs` (Smooth, Border, Grow, Similar), `select/transform.rs`
(Transform Selection by an affine map about the selection's centre) and
`select/quick_mask.rs` (`tidy` on leaving Quick Mask). Quick Mask is a view
flag (`ViewAids::quick_mask`, per window) plus painting with
`StrokeMode::Selection`, which writes straight into `Document.selection`; the
selection's tile deltas are the undo data. No selection counts as "all
selected" while Quick Mask is on: the first stroke starts from
`select::everything(canvas)`, a plane that reads 0 off the canvas.

Rule since 0.3: **a selection plane always reads 0 where nothing was written.**
Bounds, the marching ants and Delete look only at stored tiles, so a plane whose
untouched tiles read 255 has no edge and only the touched tiles count (the 0.2
Quick Mask bug on pictures over 256 px). `select::bounded` cuts such a plane to
the canvas; project files run every saved selection through it on load.

### 11.2a Moving selected pixels (0.3)
`select::Floating` holds what the Move tool lifted: the layer without the
pixels (`under`), the pixels and the selection where they came from, and how far
they have moved. `placed(base, by)` rebuilds the layer from `under` and drops
the pixels at the new place, so moving them again brings back what they
covered. In the app, `tools/floating.rs` files each float under the history
state its move made (`Tab::floats`, at most 8). A drag or an arrow key with a
selection carries on from the float filed under the current state and layer;
any other edit makes a new state, so the next move lifts afresh from the
pixels as they are. That is "putting the float down": the document always holds
the composed result, so nothing has to be written when the float ends. Each
move is its own undo step ("Move", "Nudge"), as in Photoshop, and undoing a
move finds the float before it. Alt always lifts a new copy. Arrow keys with
the Move tool move the selected pixels when there is a selection, the layers
when there is none.

### 11.2c Background layer (0.3)
`LayerProps::background` marks Photoshop's Background: the bottom top-level
pixel layer, opaque over the canvas. `Layer::locks()` (not `props.locks`) is
what every check uses: a Background is always locked for transparency and
position. Rules live in the core so every command obeys them:
`move_layer` refuses to move it and never puts anything below it, `insert_at`
puts new layers above it, `group_layer` refuses it, `duplicate` makes an
ordinary copy, `add_mask` first turns it into "Layer 0", `merge_down` onto it
and Merge Visible with it give a Background, `flatten_image` gives one with
transparency turned white. `pixels::clear` (Delete, Cut, moved and
transformed pixels) leaves `Document::paper` on it: the app copies its
background colour into every open document each frame, and the field is not
saved. `crop` (Canvas Size too) and `rotate_image` fill new canvas on it with
the paper colour. Flat files (`io::open_with` for images, AVIF and RAW) go
through `name_opened`: one opaque layer becomes the Background, one with
transparency "Layer 0". New documents made with a colour call
`make_bottom_background`. PSD: on load the bottom layer becomes the
Background if it is an opaque, unmasked, Normal, 100% pixel layer named
"Background" (or transparency-locked); on save `no_background` is set unless
there is one, so only a real Background is written without a transparency
channel. App side: the Eraser paints the background colour on it; the
Background and Magic Erasers turn it into "Layer 0" inside their undo step;
`commands/background.rs` greys out what it cannot take (move up or down,
group, style, locks); the Layers panel shows it in italics with a lock that
converts it; the New Layer dialog's `from_background` mode is Layer from
Background. `Document::can_transform` lets Free Transform work on its
selected pixels.

### 11.2d Fill, Stroke, Fade, Toggle Last State, Transform Again (0.3)
`select::fill_with`: `fill` and `stroke` paint a colour, a pattern tile or
another state's layer (`Paint`) through `Style` (blend mode, opacity,
preserve transparency), with coverage from the selection or, for Stroke, a
band along the selection's 50% edge found with the Euclidean distance
transform (`filter::distance`). A History fill in Normal mode restores the
state, transparency included. Content-Aware fill is `paint::inpaint` with the
Remove settings, run as a job. `fade(before, after, rect, opacity, mode)`
mixes two versions of a layer. `History::last_pixel_layer` says when the last
step changed only one layer's pixels; Fade (`dialogs/fade.rs`) needs that,
no redo waiting and a last step that is not a Fade, steps the history back
once to read the layer as it was, previews on the canvas and commits "Fade
<step>". Toggle Last State redoes if there is something to redo, else undoes.
`Tab::last_transform` keeps the last applied Free Transform (and whether it
moved only the selection's outline); Transform Again applies it to the picked
layers, and the duplicate variant transforms copies of the layers, or of the
selected pixels (`transform_selected_copy`).

### 11.2b Clipboard (0.3)
`select::paste` has `copy_merged` (the composite of the visible layers under
the selection), `centred` and `paste_masked` (Paste Into and Paste Outside: a
new layer whose unlinked mask is the selection or its inverse). Edit > Paste
centres the pixels on the selection, or else on the part of the canvas on
screen (`commands/paste.rs::visible`); Paste in Place uses the copied
rectangle. A picture copied in another program counts as copied from the
middle of the canvas. Ctrl+V gets the system clipboard's picture from egui
(`Event::PasteImage`); the Edit menu reads it with `arboard`
(`PhotogonApp::clipboard_reader`, swapped out in tests). Photogon's own copy
is recognised by its pixels and keeps its rectangle.

### 11.3 Masks
`LayerProps` gained `mask_density`, `mask_feather` and `mask_unlinked`
(serde defaults, so `.lamina` files from 0.1.0 and earlier 0.2 builds open
unchanged). `Layer::mask_values` shapes a mask (feather, then density) and is
what the compositor, `apply_mask` and the thumbnails use. An unlinked mask
keeps its canvas position when the layer's offset changes. `doc/mask_move.rs`
has `set_mask` (a ready-made mask from canvas coverage) and `move_mask`.
`paint/mask_effect.rs::through_mask` runs any adjustment or filter on a mask by
showing it to the effect as a grey layer on a scratch document that shares the
selection.

### 11.4 View aids
`cms::ViewAids {quick_mask, quick_look, mask_overlay, mask_alone}` (`mask_alone`
draws nothing but one layer's mask, in greys; `quick_look` is Quick
Mask Options: which area the colour marks, the colour and its opacity) sit in each tab's `ViewSettings`. The
canvas cache asks `dirty_parts_for(old, new, aids)` which tiles to redraw and the
renderer calls `render_parts`, so the red tints never reach `flatten` or
any export.

### 11.5 PSD
- Vector masks (`vmsk`): `ag-psd` 0.3.0 cannot read them (an alias points at a
  block with no reader). `io/psd/patch.rs::vector_mask_keys` renames the block
  in the bytes first. A path whose parts are only combined becomes an editable
  vector mask (0.3); one with subtracted, intersected or inverted parts is
  rasterised (`io/psd/vector_mask.rs`) into the ordinary mask and a warning is
  raised. Vector masks are written as `vmsk` paths.
- Mask density and feather are written and read (`user_mask_density`,
  `user_mask_feather`). Unlinking has no PSD field here: the export warns.
- The Adjustment Brush makes ordinary adjustment layers with masks, which PSD
  already keeps.

### 11.6 Splits recorded
Transform Selection is a numeric dialog. Select Subject and Remove Background
have no model. Select and Mask has no decontamination.

### 11.7 New crates
None. Checked: no new crate was needed for any item in this phase.

## 12. Photogon 0.2 layers and layer styles (phase 4)

### 12.1 Data
- `LayerProps` gains, all with serde defaults: `fill_opacity`, Blend If ranges,
  `knockout`, channel switches (R, G, B) and `artboard: Option<Artboard>`.
- `LayerEffects` holds lists for drop shadow, inner shadow, colour overlay,
  gradient overlay and stroke, and single optional values for outer glow,
  inner glow, satin, bevel and pattern overlay. Each effect has an `enabled`
  flag, a blend mode, an opacity and (where it applies) contour, spread or
  choke, and noise. The lists read the 0.1.0 forms (one object or `null`).
- `LayerKind` gains `Fill(Box<Fill>)` (colour, gradient or pattern, no pixels)
  and `Smart(Box<SmartSpec>)` (source id, transform, smart-filter list).
- `Extras` gains `patterns`, `sources` (smart-object originals), the shared
  `light` and the layer comps.
- Project format version 4. A 0.1.0 file (version 1) still opens: every new
  field has a default, `tests/project_versions.rs` opens the 0.1.0 fixture, and
  `tests/effects_golden.rs` checks its styles draw as before. Only sources that
  a smart layer uses are saved; they are stored under their own key range.

### 12.2 Style engine (`composite/style/`)
Pass one draws what sits behind the layer, each effect blended on its own:
drop shadows, outer glow, outer strokes and the outside of a bevel. Pass two
recolours the layer's own pixels: overlays, satin, inner glow, inner shadows
and the inside of a bevel. Pass three draws inside and centre strokes on top.
Shadows use Gaussian blurs of the layer shape, glows, strokes and bevels use a distance transform; contours are 256-entry
tables. Bevel and Emboss builds a height field from the layer shape and lights
it from the shared angle and altitude: **Photogon's own model, not Photoshop's.**
A group is rendered to a buffer and then styled like any layer.

### 12.3 Fill layers
Virtual: `content()` in `composite/content.rs` draws the fill over the canvas
rectangle when asked, so a fill layer costs no tiles. Rasterise makes pixels.
Gradient and pattern fills share the ramp and pattern types with overlays.

### 12.4 Smart objects (BASIC, own format only)
The original sits in `Extras.sources`. `refresh_smart` resamples the original
through the transform (final quality), then applies each enabled smart filter
on a scratch document, blends it with the filter's opacity and mode, and stores
the result as the layer's pixels. Every tool and export reads those pixels.
Moving the layer folds the offset into the transform. Filters ignore the
selection. Not built: edit and replace contents, smart-filter masks, PSD
smart-object blocks (a smart object is rasterised on PSD export, with a
warning).

### 12.5 Artboards (BASIC)
A group with `artboard` set: its box and optional background are drawn first,
its contents are cut outside the box, and it never passes through. The canvas
is enlarged (right and down) to hold the artboards. `artboard_document`
isolates one for per-artboard PNG export.

### 12.6 PSD
Effects, the shared light, group styles and the advanced blending fields are
written and read. Photogon patches the class ID of effect blocks after writing
(`io/psd/patch.rs`) and a second patch handles list items (several copies of
one effect), which is a heuristic and UNTESTED in Photoshop. Artboards use the
per-layer `artb` block only. Fill layers and smart objects are written as
pixels. Each loss warns (see PROGRESS.md for the list).

### 12.7 Splits recorded
Smart-object edit and replace contents, PSD smart-object blocks, smart-filter
masks, the Frame tool and the Artboard tool were not built. Layer comps have
no PSD form.

### 12.8 New crates
None. Checked: nothing in this phase needed a new dependency.

### 12.9 Layers panel behaviour (0.3 Phase 5)
Core:
- `doc/order.rs`: `move_layers` (several at once, keeping their order),
  `to_end`, `reverse_layers`, `show_only` and `restore_visibility`, and
  `toggle_clip` (releasing also releases the clipped layers above). `raise`
  steps out of a group at its end.
- `doc/vector_mask.rs`: `LayerProps.vector_mask: Option<Box<VectorMask>>`, a path
  in the layer's own coordinates, so it moves with the layer. `mask_on`
  multiplies it with the pixel mask. Affine transforms map the path; a mesh bakes
  it into the pixel mask first (`bake_vector_mask`). Even-odd fill.
- `doc/matting.rs`: `defringe` finds each pixel's distance from the edge and
  carries the colours further in outwards; `remove_matte` un-mixes black or
  white from half-transparent pixels.
- `LayerEffects.hidden` is the switch for all effects (PSD `masterFXSwitch`).
- `doc/clip_refs.rs`: patterns and smart object originals go along with copied
  layers and are renumbered in the document they are pasted into.

App, `panels/layers/`:
- `row.rs` allocates the whole row first and lays the eye, cells, name and marks
  over it. The blank part is labelled "Row of <name>", the name "<name>".
- `clicks.rs` says what each click does, `eyes.rs` holds the drag down the eyes
  (`Sweep`) and solo (`Tab::solo`), `drag.rs`/`drop.rs` the payloads (`LayerDrag`,
  `MaskDrag`, `StyleDrag`) and where they land, `clip_line.rs` the Alt+click
  line, `effects.rs` the list of effects (`Tab::fx` says which are open).
- `Tab::vector_target()` is the layer whose vector mask the path tools change.
  They reach it through `tools/path_place.rs`: `PenState::open` gives a copy of
  the path that is written back when dropped.
- Layer Style opens on a `Page`: `Blending`, or an effect, which is added if the
  layer lacks it.
- `commands/exact.rs` treats "{", "}" and "+" typed with Shift as the keys under
  them.

## 13. Photogon 0.2 painting and brushes (phase 5)

### 13.1 Brush settings (`core/src/paint/brush.rs`, `parts.rs`)
`BrushSettings` is `Copy` and numbers only: size, hardness, opacity, flow,
spacing, angle, roundness, tip kind, aliased (Pencil), blend mode, smoothing,
airbrush build-up, `Scatter`, `Texture`, `Dual`, `Dynamics`, `ColourDynamics`,
`Symmetry`, a symmetry centre and a seed. Pictures live in
`BrushImages { tip, texture, dual }` (`Option<Arc<Mask>>`, `mask_image.rs`).
Every field has a serde default, so a settings file from 0.1.0 loads.

### 13.2 Strokes (`stroke.rs`, `stroke_place.rs`, `stroke_dab.rs`, `stroke_compose.rs`)
`Stroke::begin_with(doc, layer, mode, brush, kit, point)` then `line_to` and
`finish`. The path is smoothed, cut into dab positions by spacing, and each dab
gets size, angle, roundness, flow, scatter and colour from `Dynamics`,
`ColourDynamics` and a seeded `Rng`. Symmetry repeats each dab around the
centre. Dabs add coverage to a scratch plane; `stroke_compose` combines that
with texture and the dual tip once and then writes, so a stroke edits only the
tiles it touched. Modes:
- `Paint` (colour, blend mode), `Erase`, `Mask`, `Selection`
- `Clone(source)`: a layer or pattern source; the History Brush and Pattern
  Stamp are clone strokes
- `Effect(Blur | Sharpen | Dodge | Burn | Sponge)`: `effect.rs` computes the
  changed pixel from the layer before the stroke, mixed by coverage
- `StrokeKit.similar` multiplies coverage by `similar.rs::likeness` of the
  pixel under the dab to the sampled colour. Erase gives the Background Eraser,
  Paint in Color blend gives Color Replacement.

### 13.3 Smear and art strokes
`smear.rs`: `Carry { pickup, refill, deposit }` is a premultiplied buffer moved
along the path; `Smear::begin/line_to/touched`. Smudge uses `Carry::smudge`,
the Mixer Brush `Carry::mixer(wet, load, flow)` with one loaded colour.
`art_history.rs`: `ArtStroke` lays daubs (short Paint strokes in the source
colour, size a quarter of the brush, leaning along the heading) from a seeded
generator. `magic_erase.rs` flood-fills with `FloodSettings` and clears the
area, softening the edge inward only.

### 13.4 Presets and `.abr` (`preset.rs`, `abr_reader.rs`, `abr.rs`, `mask_png.rs`)
A preset is `name.json` (settings) plus `name.png` files for tip, texture and
dual tip. The app reads and writes them in `<settings>/brushes/`. The `.abr`
reader follows the published description of versions 1, 2 and 6: sampled tips
with RLE or raw rows at 8 or 16 bits; everything else is skipped and
reported. It is BASIC and was tested on files built in the tests only.

### 13.5 Gradients and patterns (`fill/`, `paint/gradient.rs`)
`ColorRamp` is a sorted list of stops with RGBA colour; `fill/library.rs` has
the built-in gradients and saves user ones in `gradients/`. `gradient::apply`
draws a `Gradient { shape, ramp, reverse, dither, blend, opacity }` between two
points (dither adds a fixed repeating 16-step pattern, 8-bit only). Patterns are
`fill/pattern.rs` tiles, with built-ins drawn in code and user ones in
`patterns/`; `Extras::use_pattern` stores a pattern in the document once.
Gradient Map keeps `dark` and `light` and gains an optional `ramp`. With no
ramp it is written to PSD exactly as in 0.1.0; with one, every stop is written.

### 13.6 Colour spaces and swatches (`color_spaces.rs`, `fill/swatches.rs`)
HSB and Lab conversions (Lab uses the D50 white shared with `mode::lab_of`);
`lab_to_rgb` reports whether the colour was inside sRGB. `swatches.json` holds
named swatches; thirty built-in ones come from code.

### 13.7 Screen sampling (`app/src/screen.rs`, `tools/screen_sample.rs`)
The Eyedropper samples the desktop when the pointer is dragged outside the
canvas, converting the pointer to desktop pixels with the window's inner
rectangle. `xcap` captures one pixel on Windows; elsewhere the function returns
nothing. The sampler is a plain function pointer on the app, so tests inject
one. UNTESTED on real Windows.

### 13.8 App wiring
Tools are in `tools/kinds.rs` (one macro row each), handled in
`tools/dispatch.rs` and drawn in `tools/bar.rs`. The Gradient tool keeps a
`Session` (ends and stops draggable) until applied when Classic Gradient is
chosen (see 13.8a for its usual way of working); every other painting tool
uses `Tab::begin_gesture` and `finish_gesture`. History sources
(`history_source.rs`) rebuild a step with `history.jump` there and back. The
tool strip has two columns.

### 13.8a Brushes, retouching and the Color Picker (0.3 Phase 4)
Core, `core/src/paint/`:
- `Dynamics` has `opacity` beside `flow` (Transfer) and `flip_x/flip_y`. A dab
  carries its own `opacity`, a ceiling: `paint_dab` fills up to it and never
  removes paint. `BrushSettings` adds `flip_x/flip_y`, `pose: Pose` (`pose.rs`;
  tilt flattens and turns the tip, `Pose::pressure` stands in for a pen),
  `noise` (grain fixed to the place, so overlapping dabs keep it), `wet_edges`
  (a curve over coverage in `stroke_compose`), `protect_texture`,
  `pressure_size` and `pressure_opacity`. `TipKind::Square` is the Block eraser.
- A tip that follows the stroke waits for the first movement before its first
  dab; `Stroke::finish` paints it for a click. Mirrored copies mirror the tip.
- `StrokeMode::Restore(source)` mixes premultiplied, so it brings back clear
  pixels (History Brush, Erase to History). Clone and Effect use `brush.blend`.
  `StrokeKit.seen` is a picture for Blur and Sharpen to work from (Sample All
  Layers) and `gentle` is Protect Detail, Protect Tones and Vibrance.
- `scope.rs`: `Scope { from: Current | Below | All, no_adjustments }`; `picture`
  gives a copy of the document with the unwanted layers hidden (pixels are
  shared, so it is cheap). Used by the Eyedropper, Clone Stamp and Healing Brush.
- `onto.rs`: `Onto { mode: HealMode, opacity, seen }` says how healed pixels are
  laid down; `heal_onto`, `inpaint_onto`, `spot_heal` and `patch_with` take it.
  `spot.rs`: Proximity Match compares the rim of the spot with rims nearby and
  heals from the best; Create Texture heals a grey plane that has the grain of
  the surroundings. Content-Aware Patch heals, then inpaints a 4 px seam.
- `library/`: 33 brushes from code, drawn once (`library()`), on a 192 px
  `Sheet` of dots, blades, formulas and noise. `cargo run -p photogon-core
  --release --example brush_sheet` draws them all on one picture.
- `cms/print.rs`: `PrintColors` converts single colours to inks and back with
  black point compensation, so black counts as printable.

App:
- `color_picker/`: the open picker is one value in egui's memory. A color box
  (`color_box`, `solid_box`, `rgb_box`, `unit_box`) opens it with its own id and
  is given each change by `deliver`, so any box in any panel or dialog works.
  While it is open `shell` does not finish the gesture, so one OK is one undo
  step; Cancel cancels the gesture. If its box leaves the screen it closes.
  `Shade` keeps the colour in RGB, HSB and Lab at once. `popup` is a menu that
  stays open while the picker is open for something in it.
- `tools/held.rs`: `sync_brush` swaps `tools.images` and the chosen brush's name
  when another painting tool is chosen. The names are saved in
  `settings.tool_brushes`, and with a tool preset.
- `tools/gradient_link.rs`: while a gradient fill layer is active with the
  Gradient tool, `sync` copies its gradient into the options and writes changed
  options back; `GradientFill::along` and `line` turn a line on the canvas into
  angle, scale and offset and back. `gradient_fill.rs` handles the pointer.
- `tools/brush_picker.rs`, `brush_drag.rs`, `sample_ring.rs`,
  `panels/brush_grid.rs`, `brush_parts.rs`, `brush_pages.rs`,
  `shell/strip_foot.rs`, `dialogs/quick_mask.rs`.
- `settings/upgrade.rs` reads older settings: the 0.2 tick boxes for all layers
  become a `Scope`.

### 13.9 New crates
`xcap` 0.10.0, Windows only (`[target.'cfg(windows)'.dependencies]`).
1. **Docs for the pinned version:** read for 0.10.0 (`Monitor::from_point`,
   `capture_region`); the Windows path uses GDI.
2. **Licence:** Apache-2.0.
3. **C library:** none; it calls Windows through the Rust `windows` 0.62
   crate. Its Linux and macOS dependencies are not built here.
It is pure Rust, but any `unsafe` it contains is inside the crate (Photogon still
forbids `unsafe` in its own code). It was compiled for `x86_64-pc-windows-gnu`
and has never run.

### 13.10 Splits recorded
Tilt, Pattern Stamp Impressionist, `.abr` computed tips and `desc` presets,
dual-brush combine modes, Art History styles, Mixer bristles and drying,
Background Eraser edge finding, gradient transparency stops in a Gradient Map.

## 14. Photogon 0.2 retouch, crop and measure (phase 6)

### 14.1 Inpainting (`core/src/paint/inpaint/`)
`inpaint(doc, layer, area, &Inpaint, opacity)` fills the hole `area` (a
`Plane<u8>` of weights) from the rest of the layer. `grid.rs` is a float RGBA
grid with a hole mask that can be halved to build a pyramid; `matcher.rs` is
PatchMatch (Barnes et al., 2009): for each patch that touches the hole it
finds the most similar patch made only of known pixels, and a vote of the
overlapping patches gives each hole pixel its colour (`KEEP_GRAIN` = 0.9 takes
nine tenths of each pixel's own best patch in the last pass, so grain is not
averaged away; it was 0.5 until a crop corner came out flat); `mod.rs` runs the passes coarse to fine; `layer.rs` reads the window
around the hole (at most `MAX_SIDE` = 720 px a side), writes only the changed
tiles and honours the selection and `can_paint`. `Inpaint::SPOT` and
`Inpaint::REMOVE` are the two settings used. No learned model; it does not
understand shadows, reflections or perspective.

### 14.2 Patch, Content-Aware Move, Red Eye (`paint/patch.rs`, `red_eye.rs`)
`patch(doc, id, area, by, mode, opacity)` heals the area from the pixels `by`
away (Source) or heals the shifted area from the original (Destination), using
the same `heal` as the Healing Brush. `content_move(doc, id, area, by, extend)`
snapshots the area, fills the old place with `inpaint` unless `extend`, then
heals the copy into the new place. `red_eye(doc, id, centre, radius, darken)`
scores pixels by redness, seeds at the reddest near the centre, flood fills,
fades two pixels and moves the colour to a dark grey. All three respect the
selection weights.

### 14.3 Clone Source (`paint/clone_warp.rs`, app `tools/sources.rs`)
`Warp { anchor, scale, angle, flip }` maps a brush position to a source
position; `sample` is alpha-weighted bilinear. `CloneSource::warped` wraps a
source in a warp; the Clone Stamp and Healing Brush read through it. The app
keeps five `Slot`s and an overlay texture.

### 14.4 Crop (`transform/crop_turned.rs`, `crop_fill.rs`, `perspective.rs`)
`TurnedCrop { centre, size, angle }` maps the canvas to the result with one
affine transform applied to every layer (`transform_all`), then `crop`.
`new_area` is the plane of result pixels that show nothing of the picture;
`fill_new_area` fills it on the lowest pixel layer in 384-px blocks, best
known first. `perspective_crop(doc, &Quad)` flattens the visible layers, solves
the homography from the result rectangle to the four corners (`straight_size`
estimates the result size from the edge lengths), resamples with supersampling
that adapts to the scale, and clears the selection, paths and marks.

Since 0.3 Phase 6 the box keeps its place on the screen (`tools/crop_view_move.rs`):
dragging inside changes the box and the view's centre by the same amount, and turning
sets the view's angle to the box's, the other way. `View.crop_from` keeps the view to go
back to. Classic Mode (`CropOptions.classic`) leaves the view alone.

### 14.5 Marks (`doc/marks.rs`, `io/slices.rs`, `io/psd/slices.rs`)
`Marks { slices, samplers (max 4), ruler, notes, counts }` is `Extras.marks`.
`Marks::map` and `clip` move and trim marks with the picture; `crop`,
`transform_all`, `turn_image`, `resize_image` and `crop_turned` call them.
`export_slices(doc, folder, stem)` writes `stem_name.ext` per slice (JPEG
quality 90, duplicate names get the slice id). The project manifest is version
5; the `.photogon` extras entry carries `marks`. PSD: slices go to the slices
image resource (user-generated, ids, names, bounds) and counts to a count
information group; the other marks are warned about, not written.

### 14.6 App wiring
Tools added to `tools/kinds.rs`: SpotHeal, Remove, Patch, ContentMove, RedEye
(J), PerspectiveCrop, Slice, SliceSelect (C), ColorSampler, Ruler, Note, Count
(I). State: `Tools.carrying`, `corners`, `slicing`, `marking`, `sources`.
Canvas drawing is in `crop_view.rs`, `source_view.rs`, `slicing_view.rs` and
`marks_view.rs`, called from `overlay.rs`. Panels: Clone Source and
Measurements (both closed at first, below Properties). `File > Export Slices...`
is a command that is greyed out without slices. Every change goes through
`Tab::edit` or a gesture, so each is one undo step; the Delete key goes to
Slice Select while a slice is chosen instead of clearing a selection or
deleting the layer.

### 14.7 New crates
None. Nothing in this phase needed a new dependency.

### 14.8 Splits recorded
Healing and Remove on all layers ("sample all layers"), shadow and reflection
handling, a live Patch preview, a perspective warp of separate layers, PSD
colour samplers, ruler and notes, per-slice quality settings and slice
metadata. See PROGRESS.md.

## 15. Photogon 0.2 adjustments and filters (phase 7)

### 15.1 The filter table (`core/src/filter/fx/`)
A table-driven filter is `Fx { kind: FxKind, values: [f32; 32] }` (`Copy`, saved
by kind name). Each kind has a `Spec`: name, menu `Group`,
parameters (`Param` with range and default), `reach` (how far outside a
selection it reads), `spreads` (grows the result), `fills` (needs a fill
colour), `basic` (the label gains " (basic)") and a tooltip. `SPECS` and
`RUNNERS` in `fx/mod.rs` list the files that answer for their own kinds, so the
menu, dialog, command search, "repeat last filter", smart filters and Filter
Gallery are all built from the table. `filter/apply.rs` holds `Plan` and
`apply_planned`, which run a filter on a layer, limited by the selection and
touching only changed tiles, so each filter is one undo step. The 12 filters of
0.1.0 keep their own `Filter` variants.

### 15.2 Adjustments (`core/src/adjust/`)
Per-pixel adjustments are `Adjustment` variants (adjustment layers, destructive
commands, PSD): PhotoFilter, ChannelMixer, SelectiveColor, ColorLookup
(`lookup.rs`: .cube and .3dl), ranged HueSaturation (`ranges.rs`), six-slider
BlackWhite with tint (`mixers.rs`), ReplaceColor (`replace.rs`), Equalize,
MatchColor (`matching.rs`: luma and colour-difference statistics, source is
another open picture). Auto Tone, Contrast and Color are in `auto.rs`; the
Levels and Curves eyedroppers, Auto and presets are in `dropper.rs` and
`presets.rs`. Adjustments that need the neighbourhood (Shadows/Highlights,
Clarity, Dehaze, Grain, HDR Toning) are filters.

### 15.3 Blur Gallery, Camera, Liquify
- Blur Gallery (`fx/gallery.rs`, `gallery_specs.rs`, `gallery_pins.rs`,
  `gallery_guides.rs`): the picture is blurred by a ladder of Gaussian blurs and
  each pixel reads between two of them, so blur can vary per pixel. Handles
  (`handles`, `drag_handle`) and guide lines are derived from the settings; the
  canvas draws and drags them (`app/src/canvas/pins.rs`).
- Camera Raw Filter (until 0.3.3; see 24.2), Lens Correction, Adaptive Wide Angle (`fx/camera.rs`,
  `fx/lens.rs`): own formulas on an ordinary picture. No raw files, no lens
  profiles, no lens detection.
- Liquify (`filter/liquify/`): a displacement mesh with push, twirl, pucker,
  bloat and reconstruct stamps, previewed on a reduced picture and applied to
  the full layer as one edit.

### 15.4 Sky Replacement, Place in Plane, Upscale
- Sky Replacement (`segment/sky_replace.rs`, `sky_edge.rs`, `sky_presets.rs`):
  `find_sky` (Select Sky) gives a soft mask; `fill_by_colour` adds the thin
  sky-coloured areas that touch it; the edge is moved and softened; the chosen
  sky (a built-in drawn gradient with value-noise clouds, or an image) is
  scaled to cover the canvas; the result is a new top layer with that mask.
- Place in Plane (`transform/place.rs`, sharing the homography solver in
  `perspective.rs`): the reduced Vanishing Point. A picture is mapped into four
  corners by a projective transform, taking 2 to 4 samples along each axis of a pixel.
- Upscale (`transform/upscale.rs`): Image Size resampling and an unsharp mask.

### 15.5 App wiring
Commands are in `commands/table.rs`; `families.rs::effect_commands!()` lists
those that open the floating effect dialog; `effects.rs` and `effects_more.rs`
turn a command into its starting settings; `gate.rs` greys out colour-only
commands in single-channel modes and all of them in Indexed and Bitmap.
Dialogs: `dialogs/effect/` (live preview through `app.begin_preview`),
`gallery.rs`, `liquify.rs`, `upscale.rs`, `sky.rs`, `plane.rs`; the Levels and
Curves extras are `panels/adjust_tools.rs`. Filters and adjustments are menu
items built in `menus/filters.rs`.

### 15.6 PSD
Written and read: Photo Filter, Channel Mixer, Selective Color, Color Lookup,
Hue/Saturation with ranges, Black & White with six sliders and tint. Replace
Color, Equalize and Match Color have no Photoshop layer type and are written as
a neutral layer with a warning. Filters, Camera Raw Filter, Sky Replacement and
Place in Plane have no PSD form: they are applied to pixels in the file.

### 15.7 New crates
None. Nothing in this phase needed a new dependency (so the three checks for a
new crate did not apply).

### 15.8 Splits recorded
Vanishing Point is split: only Place in Plane is built. No thumbnails in the
Filter Gallery; no bokeh, light or noise settings in the Blur Gallery; no
freeze masks in Liquify; Sky Replacement does not relight the foreground. See
PROGRESS.md.

## 16. The name

The program was called Lamina in 0.1.0 and was renamed Photogon on 14 Dec 2026
(before Phase 8). Rules that follow from it:
- Crates are `photogon` and `photogon-core`; the program is `photogon.exe`; the
  installer identifier is `org.photogon.editor`; the environment variables
  start with `PHOTOGON_`.
- The project extension is `.photogon`. The 0.1.0 extension `.lamina` is read
  by the same code (`io::is_project`), offered in the Open dialog, kept by
  Save when the file was opened that way, and never offered for new files.
- The settings folder is `%APPDATA%\Photogon` (`photogon` under
  `$XDG_CONFIG_HOME` or `~/.config`). Once, when it does not exist, the old
  `Lamina` folder is copied into it (`settings/legacy.rs`). Never moved, never
  overwritten. The copy is made beside it and put in place only when whole, so a
  failure leaves no half folder, shows a "Settings" notice and is retried on the
  next start. Recovery files with either extension are offered after a crash.
- The installer removes an installed Lamina before installing (it reads the old
  uninstall key and runs the old uninstaller silently) and associates both
  extensions.
- "Lamina" is allowed to appear only in: the code that reads the old names
  (`io/mod.rs`, `files/mod.rs`, `settings/legacy.rs`), the installer settings
  in `crates/app/Cargo.toml`, the 0.1.0 test fixture and the tests that use
  it, the README, the two places in sections 9.5 and 11.3 above that say what
  0.1.0 files contain, this section, and the rename note in PROGRESS.md.
  `scripts/check.sh` does not enforce this; the rename sweep in PROGRESS.md
  lists every remaining hit and the reason for it.

## 17. App icon (14 Dec 2026)
A rounded square in a deep orange gradient (#d94a00 to #8f2a00) with a light
orange (#ffb55e) "Pg", a capital P and a lower-case g, centred on it (the ink
is centred both ways, so the P sits a little above the middle because the g
hangs below the line). No shadow. It is a design of Photogon's own.
- Font: the letters are outlined from **Source Sans 3 Bold** (SIL Open Font
  License). They are plain paths in the SVG, so the font is not needed to use
  or build the icon. `python3 scripts/make-icon.py <font file>` redraws
  everything.
- `icon.ico` holds 16, 24, 32, 48, 64, 128 and 256 pixel pictures, each drawn
  from the SVG at its own size, not shrunk from one picture.
- Needs fonttools and playwright (with Chromium) to regenerate; neither is
  needed to build Photogon.

## 18. Photogon 0.2 type, shapes, paths and transform (phase 8)
Written as the phase goes. Everything here is Photogon; nothing in this phase
uses the old name.

### 18.1 New crate, with the three checks
- `spellbook` 0.4.2 (spell check, in `photogon-core`): **docs** read for the
  pinned version (`Dictionary::new(aff, dic)`, `check`, `suggest(word, &mut
  Vec)`, `add("word/flags")` and the registry source for what each does);
  **licence** MPL-2.0 (file-level copyleft; we use it unmodified as a
  dependency); **no C library** (pure Rust; its only dependencies are
  `hashbrown` and `foldhash`).
- Dictionary data: `crates/core/assets/dict/en_US.aff` and `en_US.dic`, taken
  from Debian's hunspell-en-us package, which is built from SCOWL. SCOWL's
  licence is a permissive "use, copy, modify, distribute and sell" notice that
  must travel with the files, so `en_US-LICENSE.txt` sits beside them and is
  bundled. Only English (US) ships; other languages are not supported.

- `i_overlay` 9.3.0 (polygon boolean operations for combined shapes, in
  `photogon-core`): **docs** read for the pinned version
  (`FloatOverlay`-style entry point `subject.overlay(&clip, OverlayRule, FillRule)`
  on `[f64; 2]` contours returning `Shapes<[f64; 2]>`; rules Union, Difference,
  Intersect, Xor; the library reads the non-zero fill rule that tiny-skia paths
  use); **licence** MIT OR Apache-2.0 for `i_overlay`, MIT for its dependencies
  `i_float` 5.0.0, `i_shape` 5.0.0, `i_key_sort` 0.12.0 and `i_tree` 0.20.0, all
  permissive; **no C library** (pure Rust, `build = false`, no build script).

### 18.2 Rich text model
- `TextSpec` keeps its 0.1.0 fields and adds, each with a serde default:
  `runs` (character ranges with the settings that differ from the layer's),
  `paras` (per-paragraph alignment, indents and spacing), `box_width`, `warp`,
  `on_path`, `vertical`. Runs hold only differences, so a layer with no runs
  looks exactly as a 0.1.0 layer. Ranges count characters, not bytes.
- Project format **version 6** (version 5 files open; 0.1.0 files open; a
  newer version is refused). `crates/core/tests/project_versions.rs` opens the
  0.1.0 fixture and a version-5 file.
- Layout is Photogon's own (`text/layout.rs`): cosmic-text shapes each
  paragraph unwrapped, Photogon breaks lines at spaces and places outlines.
  Text stays outlines; colour emoji are the one bitmap exception.

### 18.3 PostScript names
PSD files name fonts by PostScript name. `text/names.rs` keeps a table of the
installed faces (family, PostScript name, bold, italic) published by every
new `FontLibrary`; the PSD code uses it in both directions. A face a family
lacks (bold, italic) is written as the family's regular face with faux bold or
italic switched on. An import whose font is not in the table stays pixels.

### 18.4 PSD text mapping
- Export (`io/psd/text_out.rs`): editable text for point and box text, always
  together with the pixels. Run lengths are in UTF-16 units, as ag-psd and
  Photoshop count them. Box text writes `shape_type` Box, `box_bounds`
  `[0, 0, width, height]` and a translation whose y is the baseline less
  `size x ASCENT` (0.85). Leading is written as size x leading with auto
  leading off. Features other than `liga` and `dlig` have no field and are
  dropped with a warning.
- Export keeps warped, vertical and on-path text as pixels only, with a
  warning, because the PSD warp and path records are not mapped.
- Import (`io/psd/text_in.rs`): see PROGRESS.md "PSD text". The Photoshop
  pixels stay as the layer's content until the text is edited.
- Checks: ag-psd round trip tests and a psd-tools read. Nothing was opened in
  Photoshop.

### 18.5 Shapes
- `ShapeKind` gained `RoundedRect {radii}`, `Triangle {radius}`, `Star {points,
  ratio, radius, smooth}`, `Custom {commands}` (a path in a unit box that is
  stretched to the layer's size) and `Combined {parts}`. `ShapePart` is a kind,
  a size, a transform and a `CombineOp` (Add, Subtract, Intersect, Exclude).
  `StrokeStyle` gained `cap`, `join`, `align` and `dash`; `ShapeSpec` gained
  `paint` (a gradient or pattern used instead of the fill colour). Each new
  field has a serde default, so 0.1.0 and version-5 files load; old strokes get
  round caps and joins, which is what 0.1.0 drew.
- Painting (`vector/look.rs`) builds one tiny-skia path and draws fill then
  stroke. Gradient and pattern fills are rendered by `Fill::render` over the
  shape's bounds and masked by the path. Inside and Outside strokes use a stroke
  twice as wide masked by the fill's coverage.
- Combining (`vector/combine.rs`) flattens every part with kurbo at 0.1 px,
  runs `i_overlay` with the non-zero rule, and turns the result back into one
  tiny-skia path. `merge_below` joins two shape layers as one history step.
- The custom shape library (`vector/custom.rs`, app `shape_library.rs`) keeps
  `CustomShape {name, commands, aspect}`. The six starters are drawn in code;
  the user's are in `custom-shapes.json` beside the other settings.

### 18.6 Paths
- Paths are `PenPath` (subpaths of `Anchor {point, before, after}`) in the
  document, saved in the project and in history. They are not written to PSD.
- `doc/path_edit.rs`: smooth ("flowing") anchors, splitting a segment at a
  parameter, nearest point on a path, bounds, transforms. `doc/fit.rs` is
  Schneider's curve-fitting algorithm for the Freeform Pen (corners are found
  from the turn over a short stretch of the stroke; no curve may turn more than
  1.9 radians before it is cut in two).

### 18.7 Transform
- `core/src/transform/deform.rs`: `Deform` is either an `Affine` (exact, used by Free
  Transform) or a `Mesh` (`mesh.rs`: `cols`, `rows`, source points and destination
  points). Everything that moves pixels takes `impl Into<Deform>`: layers, masks,
  planes (`planes.rs`) and the selection (`layer.rs`).
- Meshes are built in `mesh_build.rs`: `quad_mesh` (Skew, Distort, Perspective; the
  four corners must form a convex quadrilateral or it returns None), `grid_mesh` (Warp:
  a 4 by 4 grid of control points, a bicubic Bezier surface, `grid_point`),
  `puppet_mesh` (moving least squares with rigid motion, `puppet_point`) and
  `perspective_mesh` (a homography from the marked plane to the moved corners, applied
  to the whole box). The app uses 24 cells a side (32 for Puppet Warp).
- `mesh::warp` draws a mesh: each triangle of the destination is walked in 16-row
  bands in parallel, each destination pixel is sampled several times and the hits are
  averaged, so folds do not leave holes and edges fade instead of stepping.
- `resample.rs` has four qualities: `Preview` (fast), `Nearest`, `Final` (bilinear with
  supersampling when shrinking) and `Bicubic` (Catmull-Rom, clamped to the 2 by 2
  neighbours so it cannot overshoot). Pixels are premultiplied while they are mixed.
- `transform_layer` keeps text, shape and smart layers editable under an `Affine`
  and rasterizes them first under a `Mesh`. `free_transform_all` moves several
  layers and the selection once; `transform_selection` moves only the outline.
- `seam.rs`: seam carving on the pixels (energy: brightness gradient plus alpha,
  protected pixels cost 1e5; the cheapest vertical seam by dynamic programming; wider
  inserts averaged copies of seams found on a copy, in rounds of at most half the
  width; height is done on the transposed picture). `scale_content.rs` applies it to
  a raster layer.
- `image.rs`: `rotate_image` turns every layer about the middle of the canvas and
  grows the canvas to fit; `trim.rs`: `trim_rect`, `trim_image`, `reveal_all`.
- App: `transforming/` (`mod.rs` the session and the mode, `geometry.rs` the box and
  its numbers, `drag.rs` Free mode grips, `bend.rs` the other modes and the corner
  rules (`dragged_quad`), `view.rs` the overlay, `bar.rs` the options bar). The view's
  `angle` (`canvas/view.rs`) turns `to_screen` and `to_doc` about the middle of the
  canvas area; tiles are drawn as quads when it is not zero (`canvas/turned.rs`).
- No new crates in this part.
- 0.3 Phase 6: `Params` has a skew, so Free is `translate * [cos -sin; sin cos] *
  [1 tan h; tan v 1] * scale`. `Base` is what Free began with: the plain box, four corners
  or a Warp grid. Free carries those points by its affine map, which is exact for both, so
  modes can follow each other without resampling. `pose.rs` has the mode changes and the
  turns and flips, `menu.rs` the right-click menu, `controls.rs` the Move tool's box,
  `bar_parts.rs` the reference point grid.

### 18.8 Numbers beside the pointer, and dragging between documents (0.3 Phase 6)
- `canvas/readout.rs`: `lines(app)` says what there is to say about the drag under way,
  in the unit of the rulers; `paint` draws it at the corner from `ViewPrefs.readout`.
- `workspace/carry_over.rs`: a drag carries a `LayerDrag` (the tab it came from, the layer
  ids or a clip of selected pixels, and where it was grabbed) as egui's drag payload.
  `lift` turns a Move drag into one when the pointer reaches another document's tab, after
  undoing the move. `over_tabs` switches after 0.35 s, `over_canvas` drops. The tools get
  no pointer input while something is carried.
- `tools/input.rs` keeps the last click, so that a tool hears of a double-click at the
  second press. egui reports one only at the release.

### 18.9 Type, shapes and paths (0.3 Phase 7)
- **Faces.** `text/faces.rs` lists every face of a family with a style name; weights of
  variable fonts come from the `fvar` table (`ttf-parser`). `TextSpec` and `CharStyle` have
  `face` (a style name, empty for "whatever bold and italic say"). `names::face(family,
  style, bold, italic)` gives the face and which of bold and italic must be faked;
  `text/embolden.rs` thickens or slants the outlines.
- **Edges.** `TextSpec::anti_alias` picks a curve on the coverage of each pixel
  (`vector/coverage.rs`). Files without the field read as Smooth; new text starts Sharp.
- **Spacing.** `CharStyle::leading` is pixels, 0 for automatic; `auto_kern` is Metrics,
  Optical (`text/optical.rs`, white between outlines in 24 bands) or Off with `kerning`.
- **The next text.** `Options::text`, `text_chars` and `text_para` hold what new text starts
  with. `text_format::shown_or_next` gives the panels the text on show or those settings.
- **Pixels first.** `commands/pixels_first.rs` decides whether a command or tool needs
  pixels the active layer does not have, and opens Rasterize; `reasons.rs` says in words why
  a menu entry is greyed.
- **Shapes.** `Tool::{Rectangle, Ellipse, Triangle, Polygon, Line, CustomShape}` share
  `tools/shaping.rs` and `ShapeOptions`. `vector/live.rs` reads and writes a shape as numbers
  (place, size, angle, radii) and resizes it by a handle; `vector/arrow.rs` adds arrowheads.
- **Paths.** `PenPath::work` marks the Work Path; a `SubPath` has `op: Option<CombineOp>`.
  `select/trace.rs` turns a selection into a path (outline of the 50% level, then curve
  fitting). Vector masks and PSD vector masks keep subtract and intersect.

### 18.10 Image menu, adjustments, styles and filters (0.3 Phase 8)
- **Resampling.** `transform/kernel.rs` has the kernels (bilinear, bicubic, and a softer and a
  sharper bicubic); `Method` in `scale_image.rs` maps Photoshop's seven choices to them.
  Preserve Details adds back the fine detail a bicubic enlargement loses, held to the values
  around each pixel. `Document::scale_styles` scales every length in the layer styles.
- **Adjustments in Properties.** `panels/adjusting.rs` turns a drag on a control into one
  "Modify ... Layer" step. `Document::only_below(id)` is what the histogram, Auto and the
  eyedroppers look at. `adjust/on_image.rs` (`Hold`, `hold`, `drag`) is the on-image tool for
  Curves, Hue/Saturation and Black & White. `panels/dock/contents.rs` keeps the row of buttons
  at the foot of the panel.
- **Styles.** New fields read as their old behavior when missing. Interior effects are drawn as
  one group only with `Advanced::interior_group`; without it they keep Normal, as Photoshop
  does. Order of work: `composite/style/{interior, relief, bevel}.rs`.
- **Filter pane.** `preview.rs` keeps the filtered document (`result`) and a counter;
  `dialogs/filter_pane.rs` draws a piece of it. The canvas shows it only while Preview is on.
- **Shake Reduction.** The dip in the cepstrum of a 256-pixel square gives length and direction;
  Richardson and Lucy's method sharpens along that line (`filter/fx/shake.rs`,
  `filter/fourier.rs`).

### 18.11 Files, saving and export (0.3 Phase 9)
- **One set of options.** `io::Options` holds everything about a flat file besides its format:
  metadata, size, method, canvas, transparency, matte, color conversion, profile, JPEG layout,
  PNG level or palette, TIFF packing and layers. `io/prepare.rs` makes the picture that is
  written; `io::rendered` encodes it and reads it back for previews.
- **Saving back.** `SaveKind::of(path)` says what a file is; `would_lose(doc, kind)` lists what
  it cannot hold. Ctrl+S writes back only if that list is empty, else Save As opens. `Tab.path`
  is where Save writes, `Tab.source` what Revert reads, `Tab.save_as` the options chosen before.
- **Layered TIFF.** Tag 65112 (a private tag) holds a whole Photogon project beside the flat
  picture. Without it, or in another program, the file is an ordinary TIFF.
- **Parts.** `io/parts.rs` takes a document apart into artboards, layer comps or layers, each a
  document of its own, and names the files `prefix_0000_name`.
- **Stacks** (`crates/core/src/stacking`). `corners` and `matching` find the same places in two
  pictures, `model` fits a shift, a similarity or a homography with RANSAC, `align` spreads from
  the reference along the surest links. `small` averages layers on a grid of at most 1200 cells;
  `seams` floods the overlaps from the greatest difference down, `focus` compares fine detail,
  `cover` turns the choice into masks whose stacked result is opaque, `tones` spreads the
  logarithm of the difference at the seams with a pyramid.
- **Linked smart objects.** `Source.link` is a path with the file's time and size. The pixels
  stay in the project. `Document::links(LinkState)` lists changed or missing files;
  `replace_source` keeps each layer's middle, scale and filters.
- **History names.** `Tool::step` in `tools/steps.rs` and the string at each `edit` call.
- **zune-jpeg 0.5.17.** 0.5.15 read JPEG files with a scan for each color and halved color
  detail wrongly (green stripes); found with Photogon's own Baseline Optimized files.

## 19. Photogon 0.2 workspace and interface (phase 9)
Written as the phase goes. Everything here is Photogon; nothing in this phase
uses the old name.

### 19.1 Docking: checked, not adopted
- `egui_dock` 0.23.0: **docs** read for the pinned version (`DockState`,
  `DockArea`, `TabViewer`; it takes the whole remaining area and draws tabs and
  splits itself); **licence** MIT; **no C library** (dependencies: `duplicate`,
  `egui` 0.38.0, `paste`, `thiserror` 2); `serde` is optional.
- `egui_tiles` 0.19.0: **docs** read for the pinned version (`Tree`, `Behavior`;
  drag and drop of tiles inside a container); **licence** MIT OR Apache-2.0; **no
  C library** (`ahash`, `egui` 0.38.0, `itertools` 0.15, `log`, `serde`).
- Both resolve to the single egui 0.38.0 in the workspace (checked in a scratch
  crate with `cargo tree`), so version support is not what decided it. Neither
  was added: the canvas, the rulers and the tools need the exact rectangle of the
  centre area and its pointer input, and both crates would make the canvas one tab
  inside a dock tree. Photogon's panels are plain sections drawn into a `Ui`, so a
  layout of its own (section 19.5) is smaller than the adapter would be. No crate
  was added, so there is no new three-check entry.

### 19.2 Guides, grid and snapping
- A guide is `Guide { orientation, at }`, `at` in document pixels (an `f32`). Guides are part of `Marks` and so are saved in
  the project, kept through undo, and follow the picture through crops, flips,
  quarter turns and resizes (see PROGRESS). A guide that would not stay straight
  under another transform, or that falls outside the canvas, is dropped.
- Rulers, ruler unit, show guides, lock guides, grid spacing and subdivisions,
  Snap, Snap To (guides, grid, layers, slices, document bounds) and Smart Guides
  are interface settings, not part of the document.
- Snapping is applied once, to the pointer, before a tool sees it (`workspace::snap`).
  Reach is 8 screen points. The Move tool snaps what it carries instead.
  Eyedropper, Hand, Zoom and Rotate View do not snap. Guides and the grid only
  attract while they are shown.

- 0.3 Phase 6: `GuideSettings.extras` (View > Extras) switches everything in `show`
  (`Shown`: layer edges, selection edges, target path, notes, slices, pixel grid), the
  guides and the grid off together; `shows(|s| ...)`, `guides_shown` and `grid_shown`
  combine the two. `View.flip` mirrors the view in `to_screen` and `to_doc`.

### 19.3 Project and PSD
- Project file version 7 adds guides (version 6 files open unchanged; a version 7
  file is refused by builds before this phase with their usual message).
- PSD: guides are read and written in the grid and guides resource
  (locations in 32nds of a pixel). The grid spacing is an interface setting and
  is neither read nor written.

### 19.4 Settings added in this phase
All are optional keys with defaults, so older settings files load:
`guides` (rulers and the rest of 19.2), `layout` and `workspaces` (19.5),
`toolbar` (hidden tools by name, group order by key name, one column),
`tool_cursors`, `ui_scale` (0.75 to 2.0), `task_bar`, `tool_presets` (by tool
name; each preset is a JSON subset of the tool options), `tool_keys` (tool name
to key name) and `menus` (command ids hidden from menus). Unknown names, tools
and commands from another version are dropped when the file is read.

### 19.5 Panel layout (rewritten in 0.3 Phase 3)
- `PanelId` lists the twenty-eight panels (`workspace/panel_id.rs`). A `Layout`
  is `left` and `right` (each a list of `Column`s, number 0 at the window's edge),
  `floats` and `closed`. A `Column` has a width, an icon width, `icons` (folded to
  icons) and `Group`s. A `Group` has `tabs`, `front`, `collapsed` and the `height`
  its contents would like. A `Floating` is a group with a position and a size.
  Everything is plain data, saved in the settings file and in workspaces.
- `heights::share` shares a column's height out in proportion to the groups'
  heights, with a minimum of 60 points of contents; if even that does not fit, the
  column scrolls. `drag_border` moves height between the nearest open groups.
- A drag carries `Dragged::Tab` or `Dragged::Group`; `dragging::target` turns the
  pointer into `Join`, `Between`, `Column` or `Float`, and `dragging::mark` into the
  blue line. `Layout::place` does the move. A whole floating group follows the
  pointer while it is dragged.
- Closing a panel keeps a `Closed` record (its neighbours, place, group, and the
  column if that went too), so opening it puts it back. A panel that was never in
  the workspace floats.
- A layout from 0.2 (a list of `slots`) opens with one panel to a group in the
  same order. The layout in use, but not a saved workspace, is replaced by the new
  one if it is exactly as 0.2 shipped it (`layout_old.rs`).
- Loading never fails: unknown panels are left out, repeats and empty groups go,
  numbers are pulled into range (`layout_tidy.rs`).
- Drawing is in `panels/dock/`: `column` (double arrow, borders, width), `group`
  (tabs and contents), `icons` (icon columns and the flyout), `float`, `drag`,
  `menu`. The canvas stays outside it. Accessible names: a tab or icon is
  "<name> panel", its menu "<name> menu", a grip "Move <first tab> group".
- A flyout closes on a press outside it, unless a menu or dialog of its own is
  open or Preferences > Workspace > Auto-Collapse Icon Panels is off.
- Panels whose list fills their height (Layers, History, Brushes) use `panels/fill.rs`,
  which remembers what the rest of the panel needed in the last frame.
- `panels/menus/` holds each panel's commands. `egui_dock` and `egui_tiles` were
  considered again and not adopted: no icon columns or flyouts (see 19.1).

### 19.5a Preferences and view settings (0.3 Phase 3)
- Preferences keeps a copy of the settings, shortcuts and tool options from when it
  opened; changes apply at once and Cancel restores the copy. Pages are in
  `dialogs/preferences/`.
- New optional keys, all with defaults: `auto_collapse_icons`, `panels` (thumbnail
  size and contents, the Info panel's two readouts, compact histogram, Navigator
  box color, all tool presets), `view` (see `settings/view.rs`) and `history_log`.
- Animated zoom (`View::glide`) moves the zoom and centre so that the point under
  the pointer stays still, over 0.14 s. A new zoom command first finishes the glide
  under way. Without Overscroll, `View::keep_in` centres a picture that fits and
  stops a larger one at its edges.
- The history log (`history_log.rs`) is a tab-separated text file: time in UTC,
  picture, and what happened. Off by default; "Concise" adds every history step.
- A brush preset has a `folder`; presets saved by 0.2 are listed under "My
  Brushes". The brush library (13.8a) and eight adjustment looks
  (`adjust/looks.rs`) are settings only, made for Photogon.

### 19.6 Windows and views
- The front tab is `app.current`. Every tool, command and panel works on it.
- A second pane (`Split`) shows either another tab (with that tab's own view and
  tile cache) or the same picture again (`Other::Mirror`, with a view and a tile
  cache of its own). It is read-only: wheel, middle button and dragging zoom and
  pan, a click makes it the front pane.
- Extra view windows (`ViewWindow`) are read-only in the same way.
- A tab with `detached` set is drawn in an egui viewport of its own
  (`show_viewport_immediate`), with `app.current` set to it for that window's
  frame so the canvas, tools and shortcuts work as in the main window; it is the
  front tab while its window has focus. The main window shows a notice in its
  place. Dialogs open in the main window.
- Tile caches of everything on view are kept up to date by the same renderer; a
  render's result is routed by an id (tab id; with the top bit for Quick Compare's
  "before", bit 62 for a second pane's copy, bit 61 plus a counter for view
  windows).

### 19.7 Other interface behaviour
- Tool flyouts (`shell/flyout.rs`): one `egui::Popup` per group, anchored from the
  button to the right edge of the strip. It opens on a secondary click, on the
  corner mark (toggle), or when the primary button has been held on the face button
  for 0.4 s with the pointer within 6 points of where it went down. The hold sets a
  temporary flag so the click that ends it does not choose the face tool; letting
  go over a row chooses that row. Rows are drawn by hand (icon, name, key) with the
  accessible name "<name> <key>".
- F cycles screen modes; Tab and Shift+Tab hide panels (not saved). Tab also
  gives egui's keyboard focus to the first widget, so the focus is released at
  the end of that frame.
- Interface size is `Context::set_zoom_factor`; egui's own keyboard zoom is off.
- The tool cursor is drawn by `canvas/cursors.rs`; the system cursor is hidden
  over the picture while it is drawn.

## 20. Photogon 0.2 files, export, automation, animation and platforms (phase 10)
Written as the phase goes. Everything here is Photogon; nothing in this phase
uses the old name.

### 20.1 New crates, with the three checks
Every crate below was first built in a scratch crate, natively and for
`x86_64-pc-windows-gnu` with the same cross-build the app uses (all of them
built). "Docs" means the source and README of the exact pinned version under the
cargo registry, because docs.rs is not reachable from the build machine.

- `resvg` 0.51.0 (with `usvg` 0.51.0; SVG import, in `photogon-core`, features
  `svgz` (compressed SVG), `text`, `system-fonts` and `raster-images`, default
  features off): **docs**
  read for the pinned version (`usvg::Tree::from_data(data, &Options,
  &Resolvers)` where the `Resolvers` carry a `FontResolver`; in this version a
  `FontdbResolver::system()` is made for text; `resvg::render(&Tree, Transform,
  &mut PixmapMut)`); **licence** Apache-2.0 OR MIT (`tiny-skia` BSD-3-Clause, the
  same 0.12.0 the program already uses, so there is one copy); **no C library**
  (pure Rust; fonts are read from the system font folders, not linked).
- `hayro` 0.10.0 (PDF pages, BASIC; in `photogon-core`): **docs** read
  (`hayro_syntax::Pdf::new(Vec<u8>)`, `pdf.pages()`, `hayro::render(page,
  &RenderCache, &InterpreterSettings, &RenderSettings, &PixmapSettings) ->
  vello_cpu::Pixmap`; the page size is in points); **licence** Apache-2.0 OR MIT
  (`vello_cpu` and `kurbo` are the same); **no C library** (pure Rust, forbids
  unsafe itself). It is the most complete pure-Rust PDF rasteriser, but PDF is
  large: transparency groups of some kinds, some fonts and some colour spaces
  are not drawn like Acrobat does, and nothing here claims they are.
- `rawloader` 0.37.2 (replaced by `rawler` 0.8.0 in 0.3.3, the same licence; camera RAW, behind the default-on `raw` feature of
  `photogon-core`): **docs** read (`decode(&mut dyn Read) -> RawImage` with
  `width`, `height`, `cpp`, `cfa`, `wb_coeffs`, `blacklevels`, `whitelevels`,
  `xyz_to_cam`, `crops`, `orientation` and `data: RawImageData`); **licence
  LGPL-2.1, the one weak-copyleft crate in the program** (used unmodified as a
  library; the complete source of Photogon ships with it so the library can be
  replaced; recorded in the README); its dependencies `byteorder`, `enumn`,
  `lazy_static`, `rayon` and `toml` 0.5 are permissive; **no C library**. The
  pure-Rust alternatives (`rawler`, `quickraw`) are LGPL too, so there was no
  permissive choice. It supplies the raw sensor values only; the demosaic, white
  balance and colour matrix to sRGB are Photogon's own.
- `heifer` 1.6.2 (AVIF import, UNTESTED; features `["avif"]`, default features
  off so the HEIC/HEVC part is not built): **docs** read (`decode_srgb_rgba8(&[u8],
  &Options) -> Image<u8>` with `width`, `height`, `has_alpha`, `data`;
  `read_info`); **licence** MIT OR Apache-2.0 (its crates `heifer-isobmff` and
  `heifer-av1-dec` are the same version); **no C library** and no unsafe in its
  own code. Why not the others: `avif-decode` 3.0.0 needs rustc 1.98 (we have
  1.97) and 1.0.2, the last that builds here, calls the C library libaom;
  `rav1d` offers only an `unsafe extern "C"` interface that our code may not
  call; `rav1d-safe` and `zenavif` are AGPL-3.0. `heifer` is young (October
  2026), which is part of why AVIF reading is labelled UNTESTED.
- `ravif` 0.13.0 (AVIF export, UNTESTED; `default-features = false` with only
  `threading` turned on (rayon, which the program already has), so no assembly
  and no nasm): **docs** read (`Encoder::new().with_quality(f32 1..=100)
  .with_speed(u8 1..=10).with_alpha_quality(..).with_exif(..)`, `encode_rgba(Img<&[RGBA8]>)
  -> EncodedImage { avif_file }`; the quality setters `assert!` on a bad value, so
  callers clamp first); **licence** BSD-3-Clause (`rav1e` BSD-2-Clause, with the
  Alliance for Open Media patent licence that goes with AV1); **no C library**
  (pure Rust, `rav1e` without `asm`). `Img` and `RGBA8` are re-exported, so
  `imgref` and `rgb` are not added by us. Slower than libaom builds, and the
  threads come from rayon.
- `pdf-writer` 0.16.0 (PDF export; built and used): **docs** read from the
  registry source of 0.16.0 (`Pdf::new()`, `Ref::new`, `catalog(..).pages(..)`,
  `pages(..).kids(..).count(..)`, `page(..).media_box(Rect).parent(..).contents(..)`
  with `resources().x_objects().pair(Name, Ref)`, `image_xobject(Ref, &[u8])`
  with `filter(Filter::FlateDecode)`, `s_mask(Ref)` for the alpha plane and
  `decode_parms().predictor(Predictor::PngUp)` from `pdf_writer::types`,
  `icc_profile(Ref, &[u8]).n(3)`, `Content::new().save_state().transform(..)
  .x_object(Name)`, `finish() -> Vec<u8>`); **licence** MIT OR Apache-2.0; **no C
  library**. The files were checked with qpdf (`--check`, no errors) and poppler
  (`pdfinfo`, `pdftoppm`), not only with Photogon's own reader.
- `flate2` 1.1.11 (Flate compression for the PDF streams; already in the program
  through `zip`, `png` and `ag-psd`, now also a direct dependency of
  `photogon-core`, same version, default features): **docs** read
  (`write::ZlibEncoder::new(Vec::new(), Compression::new(6))`, `write_all`,
  `finish() -> io::Result<Vec<u8>>`); **licence** MIT OR Apache-2.0; **no C
  library** (the Rust backends `miniz_oxide` and `zlib-rs`; the `zip` crate
  turns on `zlib-rs`, which is also Rust).
- `rhai` 1.27.0 (scripting; `default-features = false`, feature `std`): **docs**
  read (`Engine::new()`, `register_fn`, `register_type_with_name`,
  `Engine::run_with_scope`, `set_max_operations`, `set_max_call_levels`,
  `set_max_expr_depths`, `set_max_string_size`, `on_progress` to stop a script,
  `Scope::push`); **licence** MIT OR Apache-2.0 (its `smartstring` is MPL-2.0,
  file-level copyleft, unmodified dependency, same as `spellbook` in 18.1); **no
  C library**. Scripts run on the Photogon functions registered by us and nothing
  else (no file or network access beyond them).
- Not new: the `webp` 0.3.1 crate already in the program has `AnimEncoder` and
  `AnimFrame` (animated WebP), the `image` 0.25.10 crate has `GifEncoder`,
  `BmpEncoder` and (with its `tga` feature, added) `TgaEncoder`, and `ag-psd`
  0.3.0 has `WriteOptions { psb: Some(true), .. }`. A second WebP crate
  (`webp-animation`) was tried and dropped, because it would link a second copy
  of libwebp.

### 20.2 Automation (`core/src/automate/`, `app/src/automate/`)
- **Steps.** `Step` is a serde enum: `Adjust(Adjustment)`, `Filter(Filter)`,
  `ImageSize{width,height}`, `Fit{width,height,enlarge}`, `Turn(Turn)`, `Flatten`
  and `Script(String)`. `Step::run(&mut Document, &Run) -> Result<Vec<String>,
  String>` returns the notes (what did nothing, what was skipped). A step acts on
  the active layer; on a smart layer a filter is added as a smart filter. `Run`
  carries the shared fonts, the variable map (`file` is set for each batch
  picture) and an optional cancel flag. `Fit` never enlarges unless asked.
- **Files in Photogon's own format.** `ActionFile` is `{"kind":
  "photogon-actions","version":1,"actions":[{"name","steps"}]}`; `JobFile` is
  `{"kind":"photogon-job","version":1,"job":{steps, outputs, destination,
  clash, subfolders}}`. Reading refuses another `kind` (an Photoshop `.atn` is not
  JSON at all) and any `version` above the one this build knows.
- **Batch.** `collect(inputs, subfolders)` gives a sorted list of files the
  program can open (`openable`); `run_file(job, input, &Run) -> FileReport` opens
  with `io::open`, runs the steps, converts to the depth the output needs and
  writes each `Output { target: Image(ExportFormat) | Psd | Project, resize,
  folder, suffix, metadata }`. A name clash is numbered (default), replaced or
  skipped; an output that would land on the input file itself is never written.
  `run_batch(job, files, &Fonts, &cancel, progress)` continues after a failed
  file and checks `cancel` between files. `Job::problem()` names a job that
  cannot run (no outputs, two outputs with the same folder and suffix).
- **Droplet.** `Name.cmd` (CRLF) and `Name.droplet.json` (a `JobFile`). The
  command line is `photogon.exe --droplet job.json inputs… [--quiet]` or
  `--run-job job.json inputs…`; it runs without opening a window, writes the
  report next to the job file (`job.log.txt`; for `Name.droplet.json` that is
  `Name.droplet.log.txt`), and shows a message box on Windows unless `--quiet`
  (elsewhere it writes to standard error). Exit status is non-zero when any file
  failed.
- **Rhai sandbox (`script.rs`).** `Engine::new()` (Rhai itself has no file,
  network or process functions) plus the functions in `script_fns.rs`;
  `DummyModuleResolver` so `import` cannot read other files, `eval` disabled,
  `print` collected as notes. Limits: 20 million operations, 120 s (checked every 512
  operations in `on_progress`, which also looks at the cancel flag), call
  depth 32, expression depth 64/32, strings 1 MB, arrays 100 000, maps 10 000.
  The script works on a clone and the document is replaced only on success.
  `var` is reserved in Rhai, so the variable lookups are `variable` and
  `has_variable`.
- **Variables (`doc/variables.rs`).** `Variables { bindings: Vec<Binding{name,
  kind: Text|Visible, layer}>, sets: Vec<DataSet{name, values}> }`, kept in
  `Extras` and in the project file (**project format version 8**; a version 7
  file reads with no variables). Names are unique and non-empty. `csv.rs`
  parses comma, semicolon or tab tables (BOM, quoted fields, doubled quotes,
  newlines inside quotes). `data.rs` applies a data set (`set_text` re-renders
  the text with the same fonts; visibility accepts yes/no, true/false, 1/0,
  on/off, show/hide, visible/hidden) and writes one file for each set. Not built:
  pixel replacement. PSD export drops variables and warns.
- **App.** `FilePicker` gained `open_folder`, `open_kind(parent, &[Filter])` and
  `open_several` (default bodies return nothing). `dialogs::modal()` is a window
  that does not take the Enter key (the older `frame()` accepts on Enter, which
  would start a batch by accident). `edit_job_try` makes one undo step from a
  fallible edit and puts the error in the status bar. The Batch dialog runs its
  job on a thread and reports through a channel; the fonts are taken with
  `Fonts::shared()` inside that thread because loading them can block.

### 20.3 Animation (`core/src/doc/animation.rs`, `io/anim_out.rs`, app `panels/timeline/`)
- **Model.** `Timeline { frames: Vec<Frame>, loops: Option<u32> }` in `Extras`
  (`None` loops means for ever; `Some(n)` is the number of plays). `Frame {
  delay_ms, layers: Vec<FrameLayer { layer, visible, opacity, offset }> }`. Limits:
  1000 frames (`MAX_FRAMES`, also the cut-off for GIF and PDF import), 10 ms to 60 s
  a frame, 100 frames in one tween. A frame stores every layer present when it was
  saved; `show_frame` skips layers that are gone and leaves later layers alone.
- **Methods on `Document`.** `add_frame(at, delay)`, `duplicate_frame`,
  `update_frame`, `remove_frame`, `set_frame_delay`, `move_frame`, `set_loops`,
  `show_frame`, `frame_document(i)` (a clone with the frame applied; tiles are
  shared, so it is cheap), `tween(i, count)` and `frames_from_layers(delay)`.
  Tween mixes opacity and offset linearly; a layer shown in only one of the two
  frames is shown in the new frames and fades from or to zero.
- **Project file.** `timeline` is a field of the project's extras entry with a
  serde default (format version 8; no new version).
- **Import.** `io/import.rs::animation_document` builds one layer for each GIF or
  animated WebP frame and one timeline frame showing only its layer. A GIF's
  NETSCAPE repeat count n becomes n+1 plays; no count reads as for ever (the
  decoder cannot tell the two apart).
- **Export.** `ExportFormat::{GifAnimated, WebpAnimatedLossy(q), WebpAnimatedLossless}`.
  For each timeline frame `anim_out` takes `frame_document(i)`, resizes it if the
  export size differs, and flattens it. GIF goes through the `image` crate's
  `GifEncoder` frame by frame (so memory is one frame; palette search speed
  depends on the area; each frame replaces the one before; repeat n plays is
  written as n-1 repeats, once as no loop block). WebP goes through
  `webp::AnimEncoder` with `WebPConfig` (`quality` or `lossless = 1`); frames are
  held in memory (refused above 1 GiB) and the 24-bit duration of the last
  `ANMF` chunk is rewritten by `webp_time::set_last_frame`, because the crate's
  assembler passes 0 as the end time and libwebp then guesses it from the frame
  before. A document without frames writes one.
- **Panel.** `PanelId::Timeline` ("Timeline (basic)", hidden by default). State
  lives in `Workspace.timeline`. Frame pictures are made by `thumbs.rs` (box
  filter over the flattened frame, a few a frame, tied to `history.state()`).
  Playing (`play.rs`) is a preview in the panel; it never changes the document.

### 20.4 Platforms
- **Windows is the only platform that has been built, packaged and run (under
  Wine).** `photogon-core` contains no platform-specific code. The app's
  platform-specific parts are: the screen eyedropper (`xcap`, Windows only,
  section 13.9), the command-line message box (`cli.rs`), the Windows version
  resource in `build.rs`, the settings folder (`%APPDATA%\Photogon`, else
  `$XDG_CONFIG_HOME/photogon`, else `~/.config/photogon`) and the droplet
  launcher: `.cmd` on Windows, an executable `#!/bin/sh` script elsewhere.
- **macOS:** built and packed on Linux, UNTESTED on a Mac. `scripts/build-macos.sh`
  compiles the standard library and Photogon for `aarch64-` and `x86_64-apple-darwin`
  (macOS 11 and later) with clang and LLVM's linker; the C headers and the list of
  functions in `libSystem` come from Zig. Apple's SDK is not used: each framework is an
  empty stand-in with the real one's path, and its functions are looked up by name when the
  program starts (`-undefined dynamic_lookup`). `scripts/package-macos.sh` joins both, makes
  the bundle and signs it ad hoc. `app/src/mac.rs` replaces the window library's menu, whose
  Quit ends the program without asking; `on_exit` writes recovery copies of unsaved work for the
  ways out that cannot be stopped (`recovery::keep_unsaved`, on every system). Settings go to
  `~/Library/Application Support/Photogon`. New crates on a Mac: `muda` (the menu, MIT or Apache
  2.0) and `winit` by name (already used by eframe).
- **Browser:** not built. `TARGET=wasm32-unknown-unknown scripts/check-macos.sh`
  passes for the core crate and stops at `rfd::FileDialog` for the app. The
  reasons it was skipped are in PROGRESS.md (Phase 10, platforms). No new crate
  was added for this item, so there is nothing for section 20.1 to record.

## 21. Release 0.2.0 (phase 11)
- **Version.** `version = "0.2.0"` in the workspace `Cargo.toml`; both crates take it
  from there. The About window, the Windows version resource (`build.rs`) and the
  installer name (`photogon_0.2.0_x64-setup.exe`) all read it, so there is one place
  to change. The project format version is independent of it (version 8).
- **Uninstall leaves nothing behind.** `crates/app/Cargo.toml` adds to the
  cargo-packager 0.11.8 NSIS template: after the file associations are removed, the
  `.photogon` and `.lamina` keys go too when no other program had the extension (the
  template's macro leaves them holding a backup value, and after an install over an
  install that backup is Photogon's own class); the template's install-folder key
  (`Software\Photogon\Photogon`) and an empty `Software\Photogon` go as well.
- **Settings on uninstall.** `appdata-paths` makes the uninstaller show "Delete the
  application data", off by default. Ticked, it removes `%APPDATA%\Photogon` and the
  0.1.0 copy in `%APPDATA%\Lamina`; left off (and in a silent uninstall) both stay. The
  paths must use backslashes: with `/`, NSIS's `RMDir /r` removed nothing under Wine.
- **Close paths.** `tests/quit.rs` (the window's close button) and
  `tests/close_paths_ui.rs` (File > Exit, Ctrl+Q, Ctrl+W, a tab's close button, Close
  All, and no question when nothing is unsaved). Exit and Ctrl+Q go through the same
  window close request as the close button, so `guard_quit` holds every path.
- No new crates in this phase.

## 22. Release 0.3.1 (the findings of the test of 0.3.0)
- **Tiles on screen.** `View::look()` gives the part of the picture in view and a level: a
  tile is averaged over squares of `1 << level` before it becomes a texture. `Cache` asks for
  tiles in view first (96 at a time), then for the rest at level 3 or coarser, and lets at most
  200 sharper tiles stay that are out of view.
- **Filters in bands.** `Work` (`filter/apply.rs`) keeps the layer as it was and writes about a
  million pixels at a time, reading `reach` more on every side. `FxKind::sees_all` names the
  filters that cannot be cut up. Positions, and anything random, go by the place on the canvas,
  so a part looks the same as the whole (`apply_tests.rs` checks every filter).
- **Previews.** `Quick::Seen` filters what is in view; `Quick::Afar` filters a copy reduced by the
  view's level, with every setting that is named "(px)" reduced too, and the window's own
  preview exactly. After half a second of rest the whole picture follows; OK takes that
  result. `filter::until` stops it when a setting changes.
- **Smart objects.** `Source.contents` holds the document inside. In a project it is the entry
  `contents/{id}.photogon`, a project in a project; older versions of Photogon do not see it and use
  the flat picture. `Tab.inside` ties the tab with the contents to its picture.
- **Gradients.** `ColorRamp` has clear stops, middles, `method` and `smooth`. Classic mixes the
  stored values, Linear mixes light, Perceptual mixes in OKLab, Smooth is one curve through all
  stops. Projects without these fields read as Classic with no smoothing, as they were drawn.
- **Warp.** `transform::Lattice` is a surface of cubic patches: moving a point takes its handles
  along, pulling the surface moves the points of its patch by how much they weigh there, and a
  split keeps the shape. Named shapes are fitted to it.
- **Finding the subject.** `segment/salient.rs`: distance from the picture's border by the
  smallest range of colors on a path (minimum barrier distance) and how rare a color is, joined
  with a preference for the middle; GrabCut then draws the edge.
- **Filling holes.** PatchMatch from coarse to fine, then every pixel is copied from its own
  match and the steps between pieces are evened out by solving for the known differences
  (`paint/inpaint/meld.rs`); among many small pieces the grain is put back.
- **PSD files on opening.** `io/psd/raw` reads the pixel data, masks and blocks that `ag-psd` does
  not give, at 8, 16 or 32 bits and in every color mode. `patch::readable` changes only a copy in
  memory, so that `ag-psd` gets past files it would refuse.
- **Keyboard in windows.** `widgets::Keyboard` marks the window as the top layer for the focus,
  gives the first number the keyboard, and answers Enter and Escape. Space is taken out of
  number boxes, so it goes on moving the picture.

## 23. Release 0.3.2 (0.3 plan, phases 15 and 16)
- **Where a smart object lies.** `SmartSpec` has a matrix (`transform`) and, on top of it, one
  `Bend`: four corners (Distort, Perspective), a surface (`Lattice`, Warp) or a net of points
  (Puppet Warp). `settle_smart` draws the layer from the original every time; nothing is drawn
  from an earlier result. A later matrix is multiplied in and carries the bend along.
- **Smart filters.** `SmartFilter { work, enabled, opacity, blend }`, where `work` is a filter or
  an adjustment. The filtered picture is worked out in order and mixed with the unfiltered one
  through `FilterMask` last. The mask is a plane in the layer's own coordinates, like the
  layer mask, so it moves with it. `Layer::edited_mask` says whether the brush paints it or the layer mask.
- **Frames.** A frame is a smart object with `PicFrame { outline, inside }`; source 0 means empty.
  `FramePart` says whether the frame, what is in it, or both move.
- **Artboards.** Still groups with a rectangle at the top level. `fit_canvas_to_artboards`
  makes the canvas the smallest rectangle round all of them and moves everything when it grows
  up or to the left. `carry_over_artboards` (while layers are dragged: the most overlap, worked out
  from the state before the drag) and `stand_on_board` (after drawing: the point where it
  began) put layers into them. The window shows between
  artboards, because the checkerboard is drawn under the artboards only.
- **Adjustments that look around a pixel.** `Adjustment::reach` and `whole`: the compositor
  works out a rectangle larger by `reach` and cuts it, so tiles have no seams.
- **Light.** Regions are smooth weights over the brightness, turned into one table for
  the settings; the table never runs backwards (running maximum). **Color and Vibrance:** white
  balance scales the channels in linear light and white keeps its brightness; the eyedropper solves for
  the two sliders that make the color gray.
- **Dynamic Text.** `TextPath.dynamic` has the shape, the side of the line and the span.
  `FontLibrary::fit` finds the size at which the text is as long as its part of the line.
  `TextSpec.fit_box` does the same for a box, by its height.
- **Recording.** `automate::derive(before, after, label)` compares two states of the document
  and writes down edits; it plays them on a copy and keeps them only if the result is the
  same. What has no edits is named when recording stops. Brush strokes keep their points and
  their brush. The picture of an action is the action played on a reduced copy
  (`Action::sample`).
- **Project files** are version 9 (bends, frames, filter masks, dynamic text). Older projects
  read as before.
- No new crates.

## 24. Release 0.3.3 (0.3 plan, phases 14, 17, 18 and 19)

### 24.1 PSD, PSB and layered TIFF (`io/psd/`)
- **Reading.** `raw::parse` cuts the file into resources, layer records and blocks. `ag-psd` reads the
  layers' settings from a copy (`patch::readable`); pixels, masks, channels, paths, smart objects
  (`smart_in`, `links_in`, `warp_in`, `filters_in`), comps and the text engine's data
  (`engine_in`, `text_all_in`) are read here.
- **Writing.** `write::items` walks the layer tree and gives each record its blocks;
  `write::file::parts` puts records, blocks and resources together; `bytes` makes a PSD or PSB
  of them and `for_tiff` the contents of two TIFF tags. Channels are RLE at 8 bits and ZIP with
  prediction above, as Photoshop has them; the flattened picture is mixed with white where it is
  clear.
- **Filters** in smart objects are described by two tables (`filter_table*.rs`): Photoshop's key
  for a setting, its unit, and Photogon's number. The same table reads and writes.
- **Kept data.** `Extras.kept` points to a `KeptFile` shared by every state of the document: the
  layers as they were and their blocks. `write::keep` compares a layer with how it was, part by
  part (contents, mask, style, settings), and puts back the blocks of the parts that are the same.
  It is not saved in projects.
- **Small end first.** A TIFF from Photoshop for Windows has its numbers the other way round.
  `swap::Turn` reads a number, turns it and passes it on, block by block, so the PSD reader can
  take over. A block whose numbers are not known is left out.

### 24.2 Camera Raw (`core/src/develop/`, `core/src/io/raw/`, `app/src/develop/`)
- **Source.** `Source` holds the light of a photo or a layer as 16-bit square roots of linear
  Rec. 2020, with room to 16 times white, and half-size copies. A raw file fills it by way of
  `io/raw`: `read` (rawler) -> `Mosaic` -> `demosaic` -> `recover` -> color matrix.
- **Settings.** `Develop` is all there is to set. The sliders that masks have too stand in one
  table, `KNOBS`, with their names, ranges and XMP names. `Develop::raw()` is where a raw file
  begins, `Develop::default()` where a layer does.
- **Plan.** `Plan::new` works out what depends on the whole picture from a copy of 520 pixels: the
  smooth base for the light sliders (guided filter), the haze, the glow. `Plan::render(rect, scale)`
  then makes any part at any size; parts fit together.
- **Order.** Repairs; one resampling for lens, geometry and crop; masks weighed on the photo's own
  colors; white balance and exposure; noise; haze, regions of light, clarity, texture; calibration,
  mixer, points, grading, curve, tables; sharpening, Defringe; glow, vignette, grain.
- **XMP.** `xmp::write` puts Adobe's names in the first description, and everything as JSON in
  `photogon:Develop`, with a checksum over the shared names: when another program has changed one,
  the shared names count. Anything else in the file stays.
- **Smart filter.** `SmartWork::Develop`. A PSD cannot hold it: the pixels are written, with a
  warning.
- **Window.** `Session` holds the photos; `work::pump` asks for one picture at a time (`Want`: the
  settings, the part and the scale) and the newest request wins. While a button is held it asks for
  half the size. `Photo` keeps its own undo: a step ends when the button is up.

### 24.3 The big windows (`app/src/stage/`, engines in the core)
- **Frame.** `Stage` is the open window; `show` draws it in place of everything else. `Easel` is the
  picture with moving and zooming, `foot` the line below with the keys all windows share.
- **Large filters.** `filter::window::Large` holds the settings of Blur Gallery, Lens Blur, Lighting
  Effects and Displace, `SmartWork::Large` makes smart filters of them, `Step::Large` actions.
  `scaled(by)` gives the same for a smaller picture, which the previews use. Places are in canvas
  pixels. A map (depth, bumps, displacement) is a `Sheet`: 8 bits, deflated, base 64.
- **Lens blur.** `aperture::blur` sums each row of the opening from running sums in 32-bit whole
  numbers that wrap, so a pixel costs as much as its radius and every pixel may have its own.
- **Vanishing Point.** `vanish::Planes` are four corners and wings with angle and length; `Sheet`
  unrolls them into one flat plane on which strokes, floats and healing work.
- **Panorama.** `turn::Cameras` finds how the camera was turned and its focal length from matched
  points; `roll` lays the pictures on a plane, cylinder or sphere.
- **HDR.** `hdr_curve` solves for the camera's curve; places where the pictures disagree are left out
  in rounds. Ghosts are found in blocks of 8 pixels against one base picture.
- **Perspective Warp.** `Facets`: corners shared by planes; each plane has its own homography, what
  lies beyond follows the nearest planes by inverse distance, on a mesh of up to 280 cells.
- **Paths.** `transforming::path::Points` moves points through the same `Deform` as layers.

### 24.4 Painting (`core/src/paint/`)
- **Pen.** `Pen{pressure, tilt, rotation, wheel}` goes with every point of a stroke and is
  interpolated between them. What a device does not tell counts as full, as a mouse has full
  pressure. `Pose::held` puts the brush's pose in place of what is missing or overruled.
  `app/src/pen/` turns the words of a tablet into it: `heard.rs` for any system, `ink.rs` for
  Windows Ink through `octotablet`.
- **Dabs.** `Dabber::next` makes a dab from the settings; only what is switched on takes a random
  number, so older strokes repeat exactly. `Tuft` draws a picture for each dab of a tip that
  changes. `Meeting` is how a texture or a second tip meets the paint; Multiply acts at the dab,
  the others when the stroke is composed.
- **Line.** `Trail` keeps where the pointer is and where the brush has come to; Stroke and Mixer
  share it. `rest(seconds)` is called while the button is down.
- **Mixer Brush.** `Wells` hold paint for each place under the brush. The share that comes from
  the canvas is taken to the power of spacing, so the result does not depend on how many dabs
  fall on a place. A reservoir lasts `40 * load / (1.02 - load)` brush sizes.
- **Brush files.** `abr/`: `mod.rs` splits the file, `tips.rs` reads pictures, `preset_in.rs` and
  `tip_in.rs` settings, `*_out.rs` and `write.rs` write version 6.2. Records, patterns and
  packed rows are shared with PSD through `io::psd::for_brushes`. Angles turn the other way. As
  seen in real files: bristle settings are parts of one although marked as percents; in `dTips`,
  `dtipsType` 0 is a point that wears and 1 a spray, and `Shp ` tells which point; the least size,
  roundness and texture depth stand beside their record, whose own `Mnm ` is 0.
- **Color limits.** `Similar`: sampling, limits and a protected color; Contiguous walks from the
  middle of the dab, Find Edges also stops where colors change steeply.
- **Noise gradients.** `fill::Noise` on a `ColorRamp`; its stops are samples of it for older
  versions. Contours: `Contour.smooth` marks points the line goes round (`ready()` turns it into
  short straight pieces).
- **Keeping up.** `dirty_parts_for` gives the changed rectangle of each tile and `render_parts`
  draws only that; `Cache` puts it into the texture. `keep_up` waits up to 10 ms for it, so a move
  is seen in the frame it was made in. `rows` spreads pixel work over the processors. Bounds are
  looked for from the rim inwards.

## 25. Release 0.3.4 (0.3 plan, phases 20 and 21)

### 25.1 Models on the computer (`crates/ai`, `app/src/models/`)
- `photogon-ai` knows nothing of documents: it takes a `Picture` (sRGB, 0 to 1) and gives a `Map` or a
  `Picture`. `catalog` lists the three models with address, size and SHA-256; `store` is the folder
  (`%LOCALAPPDATA%\Photogon\models`, or `models` beside the settings); `fetch` runs `curl`, which is
  part of Windows 10 and 11, with resume and a stop; `store::accept` checks the fingerprint before a
  file gets its name. `kit` opens a model on first use and lets go of it after two minutes of rest.
- `runner` runs networks with `tract` on all processor cores. The full clean-up pass of `tract` is
  skipped: it took 11 s and saved 2.
- `subject` (BiRefNet lite): the published file spells out its deformable convolutions in small steps;
  `rejoin` puts each back together as one step of ours (`sample`) and a convolution. The same
  numbers in less time and half the memory.
- `click` (EfficientSAM): the picture is looked at once, each question takes a tenth of a second. The
  finder asks for the object under the pointer; a box or a click is then answered from a closer look at that part of
  the picture. `sky` asks at 15 points near the top and keeps answers that touch the top, are smooth and are not
  green or red.
- `fill` (LaMa): the published weights are a TorchScript file; `lama` writes the network out and reads
  the weights in order. The Fourier steps are products with tables (`lama_waves`).
- Core: `paint::Filler` is anything that fills a square; `inpaint::by_model` cuts each hole out with
  as much again around it, fills it at 512 pixels, and for larger holes adds the grain of the
  places in the photo that look most like each spot (PatchMatch on the small picture, Yi and others,
  2020). `segment::take_soft_edge` is Refine Hair's last step.
- Edges: a map made on a coarse grid is laid along the edges of the photo by the guided filter.
- App: `offer` asks before a download; `Not Now` holds until the program ends, `Don't ask again` for
  good. Names lose their "(basic)" where a model does the work. When a model fails the old way is
  taken and the status bar says so.
- Camera Raw: `Shape::Found` keeps what was found as a small compressed picture in the settings, so
  the `.xmp` file and the project need no model to show it again.

### 25.2 The picture's own numbers (`core/src/space/`, `core/src/mode/`, `core/src/tile/`)
- A pixel is four numbers. The mode says what the first three mean: red, green and blue; cyan, magenta
  and yellow as light (1 is no ink); L, a and b on a scale of 0 to 1; or one gray three times. CMYK
  adds black: `InkPx` is `[c, m, y, coverage, k]`. In memory a plane with inks has a second sheet for
  the black next to the first, so work that knows four numbers runs over both
  (`Document::on_sheets`). Multichannel has no layers: each root layer is one channel (`props.ink`).
- `Own` (from `Document::own`) turns colors of settings into the picture's numbers and back.
  `Space` is the compile-time side of the same: `Rgb`, `Cmyk`, `Lab`, `Linear`. The compositor is
  written once over `Space`, so RGB pictures compile to the code they had. Speed: see PROGRESS.
- **Typed colors.** A CMYK or Lab color someone typed is kept beside its 8-bit RGB form in
  `DocInfo::typed` and laid down exactly. Fills, painting, shapes, styles and gradients ask there first.
- **Blend modes** work on light, ink by ink. Hue, Saturation, Color and Luminosity work on the three
  colors and take the black of the layer below (Hue, Saturation, Color) or above (Luminosity). `offers.rs`
  says which blend modes, adjustments and filters a mode has; the menus gray out the rest and say
  why. The table comes from Adobe's help pages and from `psd-tools`.
- Adjustments that are made of curves have a curve for each of the picture's channels. The ones made
  for light (Hue/Saturation, Photo Filter, Gradient Map and so on) work on the look of the picture and leave
  black alone. Filters that treat every channel alike (`filter::sheets::is_even`) run on the numbers; the others run
  on the RGB look and are separated again.
- `convert_mode` converts pixels, settings' colors and styles once. Layers whose adjustment a mode does not
  have stay and do nothing; a note names them. Projects of the older kind are converted on opening.
- Projects that hold own numbers, or linear light, are format 11 and are refused by older
  versions; the others stay format 10.

### 25.3 32 bits (`mode/light.rs`, `space/linear.rs`)
- A 32-bit picture holds linear light (`DocInfo::linear`). Colors of settings are decoded once. Blend modes
  run on light; a rule per mode says what happens above white. Filters read and write past 1
  (`Image::open`). `ViewSettings::exposure` is a gain for the screen only.
- 32-bit projects from before keep encoded numbers and the blending they had; Image > Mode > Blend in Linear
  Light turns them round.

### 25.4 Color Settings (`cms/working.rs`, `cms/tone.rs`, `app/src/color_settings/`)
- `Working` is one set for the program: the RGB, CMYK, gray and spot working spaces, intent and black
  point compensation. Untagged pictures use it. `moxcms` has no black point compensation; `cms/press.rs`
  scales linear light between black and the darkest color it finds by asking the profile, as Adobe's
  published paper describes.
- Profiles are looked for in the program, in Windows' `spool\drivers\color` folder and in Linux' `icc`
  folders. Adobe's are not shipped.

### 25.5 Printing (`cms/proof.rs`, `filter/trap.rs`, `io/pdf_out/`)
- A proof is a profile, an intent and whether to keep the numbers, to show paper and ink black. Color
  blindness is the published simulation of Viénot, Brettel and Mollon (1999).
- Trap spreads the lighter of two inks under the darker, by up to 10 pixels; how dark an ink is comes from
  handbook densities.
- PDF: one image in the picture's own colors at 8 or 16 bits. With CMYK the spot channels are in the same
  image (`DeviceN`, attributes `NChannel`); with RGB, gray and Lab each is an image of its own that is
  overprinted, and multiplied for viewers that do not know overprinting. PDF/X-4 adds the output
  intent, the identification in XMP, a file ID and the trim box.

### 25.6 Files (`io/psd/`, `io/tiff_in.rs`, `io/tiff_own.rs`, `io/jpeg_in.rs`, `io/plates.rs`)
- PSD and PSB: the numbers of CMYK, Lab and Multichannel go in and out as they are; settings' colors are
  written as `CMYC` and `LbCl`. 16-bit Lab counts a and b in steps of 1/256, so they are scaled. Spot channels are
  light there: white is no ink.
- TIFF: the `tiff` crate stops at kinds of color it does not know, so the tag that names the kind is changed
  in memory to gray for as long as it reads, and the samples are then interpreted here. The result is put
  together as a flattened PSD and read by the PSD reader, which knows channels, their names and
  inks. Written: gray, RGB, `Separated` (with `InkSet` 2 and names for Multichannel), `CIELab`; transparency as
  unassociated alpha; alpha and spot channels as extra samples with their names where Photoshop keeps them.
- JPEG: CMYK is written as YCCK with Adobe's mark, inverted as Photoshop does; files without the mark are read as
  amounts. Gray is one channel.
- `prepare::keeps` says which formats hold a mode's own numbers. Resizing on the way out is done in them.
- New direct dependency: `zune-jpeg` 0.5.17 (MIT, Apache-2.0 or Zlib; pure Rust; the version the image
  crate already uses), for the four channels the image crate turns into RGB.

## 26. Release 0.3.5 (the 57 points of a test of 0.3.4)

### 26.1 Measured from Photoshop's own pictures
A PSD holds the picture Photoshop saw. From the test files of psd-tools and ag-psd (both MIT) values before
and after were read off, a rule fitted, and the rule checked on files it was not fitted to.
- **Brightness/Contrast** (`adjust/bright.rs`): brightness multiplies by 2 to the power b/110 up to 132.55 of 255 and
  runs into white on a cubic Bezier curve; a negative one is the way back. Contrast comes second: two parabolas
  about the middle, 24.35 high at 100. Fitted to four settings in RGB (0.26 of 255 on average, which is rounding);
  on the CMYK file, which was not used, 0.01 to 0.18.
- **Levels** (`adjust/tone_table.rs`): at 8 bits input, gamma and output each end in whole numbers. Near black a
  gamma over 1 starts as a line and joins the power below 32 of 255. **Curves** round between a channel's curve and the
  common one. **Posterize** shares out 256 values and cuts its levels down.
- **Exposure in Grayscale** works on light by the curve in the picture's profile (`cms/gray_curve.rs`).
- **Color Lookup** layers hold a device link profile: `cms/link.rs` reads the kinds mAB, mft1 and mft2, with
  tetrahedral interpolation.
- **Compositing:** a knockout is worked out as if the layer covered the pixel whole and then mixed in by its coverage;
  several strokes do not blend with each other but each with what lay there before them; what is clipped to a
  shape goes between its inside and its line (`vector/parts.rs`); what is clipped to an adjustment stays inside its
  mask and on what is there; a centered line of one pixel on whole edges moves half a pixel right and down.
- `Own::eight` tells the tables that the picture has 8 bits, `Own::gray` its gray curve.

### 26.2 Finding things
- **Quick Selection** (`segment/stroke_cut.rs`, `banded_cut.rs`): the region the stroke's color reaches is cut
  by a graph cut along strong edges. Object colors come from under the brush, others from what was not reached or is far. Far means a
  walk: cheap over even ground, dear over edges. First on 160 cells a side, then in a band at full size.
- **Object finder** (`ai/whole.rs`, `models/finder.rs`): asked about a point, the model often means a part. Boxes of 13
  shapes round the part are tried, and the surest larger answer is the next part. Half of the picture is the most.
- **Old sky between leaves** (`segment/sky_leaves.rs`): small patches in the color of the sky near them, among
  something much darker or of another color (0.33 away in RGB, measured on a house whose windows and wall must not
  count), and not lower than any sky around (water).

### 26.3 Work that takes a while
- `filter::stop::Watch` carries a stop and how much is done; `jobs.rs` holds jobs that can be given up, and
  `shell/progress.rs` shows a box with a bar and Cancel after 0.7 s. Commands chosen meanwhile run afterwards.
- `filter/median_wide.rs` counts by columns (Perreault and Hebert, 2007), `fx/alike.rs` averages by likeness a row at a
  time. `fx/hdr_tone.rs` parts light from detail with a guided filter.

### 26.4 Previews
Every preview goes through `canvas/on_screen.rs::Colors`, the same step as the canvas: mode, profile, proof
and exposure.

### 26.5 Modes
`dialogs/merge_first.rs` asks about merging. `EffectDialog::then` makes HDR Toning end in another depth as one step.
`commands/mode.rs::reachable` says which mode can follow which.

## 27. Measured against Photoshop (0.3 plan, phase 11)

### 27.1 The comparison (`crates/compare`, not shipped)
- `io::psd::stored` gives the flattened picture of a file and who wrote it (resource 1057). Only files by Photoshop with layers and a real
  picture count.
- `look.rs` turns pixels into Lab: sRGB and Gray by sRGB's curve, 32 bits as amounts of light, Lab as it is. CMYK is not turned
  into anything: the difference is that of the ink that is furthest off, in percent. `delta.rs` is CIEDE2000, tested with the
  pairs of Sharma, Wu and Dalal. A difference in transparency counts one for each percent.
- `redraw.rs` draws text, shapes and smart objects again from their settings (`transform::refresh`), since a PSD brings Photoshop's
  pixels for them and a match with those says nothing. Text is left out if a font is missing.
- `known.tsv` keeps the grades reached. After an improvement: `scripts/compare.sh --keep crates/compare/known.tsv`.

### 27.2 PSD
- Row lengths in the block of filter masks (FEid, FXid) take four bytes in every file, read with either (`raw/sheet.rs`).
- `write/levels.rs` puts the mark into the Levels block. `write/modes.rs` knows the short and the long names of blend modes.
- `text/face_list.rs` names the weights of a variable font by Adobe's Technical Note 5902: name 25, or the family, then the style.

### 27.3 Test report (`app/src/report`)
- `notes.rs` listens to the log (warnings and errors), to `PhotogonApp::warn` and to status lines that say "could not", and keeps the last 40.
  When the program breaks down it writes the reason to `last-problem.txt` beside the settings, for the next report.
- `plain.rs` takes names out before anything is kept. `machine.rs` asks `sysinfo` and wgpu. `window.rs` shows the text, which can be
  changed before it is saved or copied.

### 27.4 Menus
`menus::tall` wraps every menu of the menu bar, so none is taller than the window.

## 28. Results like Photoshop's (0.3 plan, phase 12)
What each item came to, with grades and sources: PROGRESS.md, "0.3 Phase 12"; the formulas: `crates/compare/RESEARCH.md`.

- **Text:** `space/letters.rs` mixes letters in light raised to 1/1.45. `text/`: `setting`, `shaping`, `settle`, `place` (lines and boxes),
  `compose` (Every-line Composer: least sum of squared looseness), `hyphen` (`hyphenation` crate, English US), `warp`, `bend`, `vertical`,
  `optical`.
- **Adjustments:** `adjust/` for RGB and gray; `space/adjust.rs` (CMYK), `adjust_lab.rs`, `adjust_light.rs` (32 bits, stored light, not cut
  off at white). `adjust/mapper.rs` picks the way.
- **Layer styles** (`composite/style/`): `field` (distances and soft masks), `tent` (two box means), `relief` and `bevel`, `glow`, `inside`
  (satin and inner shadow), `stroke`. `composite/advanced.rs`: Fill in the eight special modes, Transparency Shapes Layer.
- **Shapes:** `vector/scan.rs` counts exact cover on 16 rows to a pixel; masks and marquees use it as well.
- **Fills:** `fill/ramp/table.rs` (Smoothness), `fill/tiling.rs` (patterns).
- **Image Size:** `transform/kernel.rs` holds the measured kernels.

## 29. The look of 2027 (0.3 plan, phase 13)
- **Theme** (`app/src/theme/`): `palette.rs` is the one place with the grays of the four themes and the three highlights; `mod.rs` hands them out
  by what they are for (`panel()`, `field()`, `accent()`, …), with corners and heights. The theme in use is one number for the whole program.
  Lines on the picture use `mark()`, which knows no theme. `settings/look.rs` keeps theme, highlight, task bar and hover groups; a brightness from
  before 0.4.0 becomes Darkest or Dark.
- **Icons** (`app/src/icons/`): a grid of 24 by 24, lines of 1.6 with round ends and corners. `draw.rs` knows straight and smooth lines (Catmull-Rom),
  rings, drops, lenses and so on; the artwork is in `set_tools.rs`, `set_more.rs` and the files for panels and adjustments.
- **Toolbar:** `shell/hover.rs` opens a flyout after 0.3 s of rest (0.06 s while one is open) and closes it 0.35 s after the pointer left button
  and flyout.
- **Panels:** `panels/dock/tab_row.rs` and `tab_fit.rs`: tabs shrink to 54 points, then the last ones go to the Tab Group list, never the front one.
- **Quick Compare** (`canvas/compare/`): the picture as opened has a cache of its own in the renderer. A picture whose size, depth, mode or profile
  changed starts in Single View; with another size the divider is not offered.
- **Contextual Task Bar** (`canvas/task_bar/`): `about()` decides what it is about, `parts.rs` what it holds, `place.rs` where it lies. For a layer or a
  picture it shows only with tools that pick things, not over brushes.
- **Recent colors** (`panels/recent_colors.rs`): 28 at most, in the settings. A foreground color counts once the mouse button is up and the picker
  shut; black and white do not.
- **Dots** (`panels/dots.rs`) stand for channels and ranges; `widgets/rail.rs` paints slider rails in colors.

## 30. Speed, memory, keys and presets (0.3 plan, phase 22)
- **Quick drawing:** `composite/small.rs` keeps the layers reduced by a power of two. `canvas/render_work.rs` draws from them when more than 16
  tiles are wanted below 100 %, and draws properly once nothing has changed for 200 ms.
- **Wide blurs:** `filter/wide.rs` blurs averages of cells instead of pixels from a radius of 12 px on. The width of its three running means is
  solved from the variance they really have.
- **Scratch disk:** `tile/scratch.rs` is the file. `tile/rest.rs` goes through every place that could hold a tile (picture, history,
  snapshots) in one round, since memory is free only when all let go; a tile comes back when it is read. `app/src/memory.rs` moves 32 MB a
  frame while the pictures are over the limit from Preferences: the history first, then tabs in the back, never what is in front.
- **Speed test:** `photogon --speed-test PICTURE…` (`speed.rs`).
- **Keys:** `commands/keyed.rs` holds the commands that exist because of a default key, `commands/blend_keys.rs` Shift+Alt with letters,
  `tools/more_keys.rs` page keys, brushes and borrowed tools, `tools/habits.rs` the numbers.
- **Behind and Clear** are `paint::Place` in the brush settings, since they are no blend modes of layers.
- **Channels alone:** `channel_edit.rs` opens a channel as a gray picture in its tab; leaving it writes it back as one step.
- **Presets:** `core/src/io/presets/` reads `.grd`, `.pat`, `.asl`, `.csh`, `.aco`, `.ase`, `.act`, `.acv` and `.alv`; descriptors are read by the
  PSD reader.
- **For print:** `io/pdf_out/marks.rs` (bleed and crop marks, `io::PdfPage`), `PenPath.clipping` and resource 2999.
- **Handles before a transform** (0.4.1): `transforming/controls.rs` decides what they are around and what a press takes hold of; `cursor.rs` shows it. A
  transform begun that way ends by itself when the first drag changed nothing. `finish.rs` has the bar with OK and the choice between picture and outline.
- **Exact edges** (0.4.3): `segment::exact::exact_edge` takes a hard mask and the picture and gives each pixel near the edge its share, by projecting its
  color on the line between the mean colors on both sides (`rim`). `segment::exact_object` leads there from a rough map. `select::apart` uses the same mix to split
  the pixels a selection cuts through, before anything is lifted, cleared or filled.
- **Jobs:** `crates/app/tests/jobs_ui.rs` follows ten published tutorials through the menus.
- **HEIC** (0.4.52): `io/heic.rs` tells a photo by its first bytes and has a program of the system turn it into TIFF or PNG (`sips` on a Mac, the tool of
  libheif on Linux), in a folder that is removed at once. `import::image_bytes` is the one place that calls it, so every way of opening a picture has it.
  The HEVC half of `heifer` stays out of the build because of the patents.
- **From outside** (0.4.52): `arrivals.rs` takes files and Quit that come while the program runs. On a Mac they come from `mac.rs`, through
  `fmv-macos-events` 0.2.0 (MIT or Apache-2.0), which hears the Apple events for opening and quitting without touching the delegate of `winit`. Its calls are not
  safe Rust, which is why they are in a crate; it was read in full, and the version is fixed for that reason. `scripts/mac/bundle.py` names the kinds of files.
- **Held keys** (0.4.52): `canvas/birds_eye.rs` (H) and `tools/caps.rs` (Caps Lock; asked from `NSEvent` on a Mac, elsewhere counted from
  the key and put right by typed letters).
