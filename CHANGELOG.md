# Changelog

## 0.4.52 (1 January 2027)

- **iPhone photos (HEIC) open on a Mac.** macOS can read them, so Photogon asks it to. They open the right way up, with their colors, and a photo that is
  called `.jpg` by mistake opens as well. On Linux it works with the small package `libheif-examples` (Fedora: `libheif-tools`, Arch: `libheif`). On Windows Photogon says
  what to do instead: how these photos are packed is patented. File > Open, dragging in, placing, batch jobs and all other ways of opening a picture take them.
- **Double-clicking a Photogon project in the Finder opens it**, also while Photogon runs. Pictures, PSD files and raw photos have Photogon under Open With, and can be dropped on
  Photogon in the Dock. They keep the program that opens them now.
- **Quit in the Dock's menu asks about unsaved work.**
- **Hold H and press on the picture** to see all of it with a frame round the pointer. Move the frame and let go: that part is shown, at the zoom from before.
- **Caps Lock** turns the brush ring and the tool pointers into a crosshair, and back.

*What is for a Mac only is UNTESTED: it was built without one.*

## 0.4.51 (31 December 2026)

**Photogon tells you about new versions and updates itself.** Once a day, when it starts, it asks GitHub for the number of the newest version.
If there is one, a small message in the corner offers it: **Update** downloads it, checks that the file is whole and the right one, and **Restart Now**
puts it in place, after asking about unsaved work. **Later** and **Skip This Version** are there, too. Nothing about you or your pictures is sent. Switch it off in
Preferences > General; Help > Check for Updates always works. This goes for the Windows setup, the Mac app in Applications and the Linux AppImage. The
`.deb` and `.rpm` are looked after by your system, so there the message opens the download page.
*UNTESTED on a real Mac and a real Windows PC.*

A long hunt for bugs came before this version. What it found is fixed:

### Selecting

- **Object Selection** understands large boxes. A box round most of the picture used to select the background, and one round a cup only took part of it. Now what stands in front
  is what is meant, up to four things at once. With the Select Subject model downloaded, boxes round nearly everything use it.
- **Quick Selection** always keeps what you brushed over, however many colors it has, and stops much better at the edge of the thing. In a trial on 22 photos one
  stroke matched the thing to 60% instead of 41%, and four strokes to 81% instead of 65%.
- **Select Sky** finds skies of any color, sunsets too, and no longer takes snow, sand or people along. Without the download it now does about as well as with it, and with the
  download its edges are sharp. **Sky Replacement** offers the download as Select Sky does.
- **Focus Area** takes even parts of a sharp thing along and ends at its edge.
- **The Magnetic Lasso** goes straight where there is no edge to follow, instead of in square corners.
- Without its download, Object Selection says where to get it when the result looks poor.

### Retouching

- **Spot Healing, Remove and Content-Aware Fill** keep the grain of grass, fur and cloth instead of leaving a smear, and no pale or dark shine where the brush touched something. Large spots use the
  Remove model if it is there.
- **Content-Aware Move** leaves the moved thing its own colors.

### Filters and styles

- **Blurs and distortions no longer stop at the layer's own pixels:** Field, Iris, Tilt-Shift, Path, Spin and Radial Blur, Fragment, Twirl, ZigZag, Pinch, Spherize, Shear, Wave, Ripple, Displace,
  Polar Coordinates, Lens Correction, Adaptive Wide Angle, Crystallize, Pointillize, Wind, Diffuse, Extrude and Tiles go on over the clear pixels around them.
- **HDR Toning** no longer turns layers with clear parts nearly black.
- **Glass, Spatter, Sprayed Strokes and Ocean Ripple** leave no black specks at see-through edges.
- **Color Halftone** is as light as the picture; its dots were half as large again as they should be.
- **Shake Reduction** looks at nine places instead of one and leaves sharp photos alone. In a trial on 8 photos it made all 24 shaken ones better.
- **Cutout** has no thin rings round its shapes.
- **Sharpen, Sharpen Edges and Sharpen More** treat both sides of a see-through gap alike.
- **Outer Bevel** with Chisel has no light dots where two shapes nearly touch.

### Files and layers

- A Smart Object with **Levels** as a smart filter can be saved as PSD.
- **TGA** files are packed line by line, as other programs expect.
- **Stamp Selected Layers** and **Stamp Visible** go right above the layer you chose, not on top of everything.
- **Delete Layer** is greyed out when there is only one layer.
- **The Magic Eraser** works in Quick Mask mode.
- Commands that change nothing leave no undo step. **Detach Text from Path** and the two text conversions are greyed out where they do nothing.

Pictures that already have one of these filters as a smart filter are drawn with the corrected version.

### Speed

- **Large pictures are quicker.** On a picture of 24 megapixels, turning the canvas takes a quarter of a second instead of more than three,
  Flatten and Merge Visible 0.7 instead of 2 to 2.5, and Lasso, Select All, Stamp Visible, Copy Merged and Convert to Smart Object take half as long or less.
- Code that nothing used any more is gone, and what was there twice is there once. Nothing looks different for it.

## 0.4.5 (30 December 2026)

- **Object Selection keeps thin edges.** A stripe, a rim or an outline that is only a few pixels wide at the edge of an object, such as the outermost
  stripe of a balloon, was left behind when its color was different from the rest. Now the colors of the object and those around it are kept apart
  instead of averaged, and a thin strip that is like nothing around it goes with the object. Manes, fur and other rough edges are followed more closely, too.

## 0.4.4 (30 December 2026)

- **Photogon is on GitHub**, free and open source under the GNU General Public License, version 3.
- **For Linux**, too: a `.deb`, an `.rpm` and an AppImage.
- **Help > About Photogon > Licenses** shows the license of Photogon and those of every library in it.

## 0.4.3 (29 December 2026)

- **Nothing stays behind.** What Object Selection, the Magic Wand (with Anti-alias) or Quick Selection chose no longer leaves a faint border
  where it was when you move, turn, scale, cut or delete it. The edge of the selection is now worked out from the colors on both sides of it, pixel by
  pixel, and a pixel that holds a little of both is split: the thing takes its own color along and the background keeps its own. So there is no
  pale fringe on the piece either.
- The same goes for filling a selection, for the **Paint Bucket** and for the **Magic Eraser**, each with Anti-alias.
- **The object finder** shows the edge an object really has, instead of rough blotches, and no longer picks up things that cannot be seen.
  A click where nothing stands out says so. What you click is what gets selected, also when a closer look would have found something else.
- Feathered selections fade as before. Without Anti-alias, and with Hard Edge, every pixel is all or nothing as before.

## 0.4.2 (29 December 2026)

- **A small arrow in the corner** of a button in the toolbar says that there are more tools behind it. Buttons without one hold a single tool.

## 0.4.1 (29 December 2026)

- **A selection has its handles all the time.** Drag a square to scale it (corners keep the proportions, Shift lets them go), and drag
  just outside it, where the pointer becomes a bent arrow, to turn it. A click there still takes the selection away.
- **OK and Cancel lie under the box** while something is transformed, whichever way it began. Enter, Escape and the two buttons in the
  options bar work as before, and choosing another tool in the toolbar says OK, too.
- **Picture or Outline only.** With the Move tool the handles change the picture inside the selection, and the outline goes with it. With the
  marquee, lasso, wand and Object Selection tools they change the outline. Two buttons beside OK switch between the two, and
  the selection tools remember which you chose.
- **Show Transform Controls** is on from the start, in the options bar of the Move tool and of the marquee, lasso and wand tools. The Move tool shows
  the box around the active layer as well. Quick Selection and Selection Brush have no handles, since they would be in the way of the brush.
- **Fixed:** on a Mac the scratch disk's file stayed until the next start. It goes when Photogon ends now.
- **Orange is back.** The highlight is the orange of Photogon's icon again; Blue and Neutral stay in Preferences > Interface. The text box, selected
  text and the object finder are orange as well. If 0.4.0 was set to Blue, this version changes it to Orange once.

## 0.4.0 (29 December 2026)

- **Faster with big files.** On a small test computer with two cores and no graphics card, a slider on a 24-megapixel photo shows its result after 0.16 s
  instead of 1.3, Gaussian Blur 50 px takes 1.2 s instead of 7.1, and a 534 MB PSD with 100 layers is on the screen after 5 s. The picture is drawn
  quickly first and properly two seconds later (six with 100 layers).
- **Memory:** Preferences > Performance has Memory Usage and a scratch disk. When memory runs short, the history and the pictures of other tabs
  move there and come back when they are wanted.
- **The rest of Photoshop's default keys.** Shift+Alt with a letter for every blend mode (and the tones of Dodge, Burn and Sponge),
  two number keys for an exact opacity, `,` and `.` for the brush before and after, Page Up, Page Down, Home and End, a tool letter held
  down to borrow the tool, and `Ctrl+/`, `Ctrl+Alt+T`, `Ctrl+Alt+0`, `Ctrl+Alt+Backspace`, `Shift+F7`, `Shift+F`, F1 to F4, Black & White, Lens
  Correction, Adaptive Wide Angle and nine more for text. The table is under "Shortcuts".
- **Channels:** a click on an alpha or spot channel shows it alone, and every tool, adjustment and filter works on it. Thumbnails, an eye for each,
  Ctrl+click for a selection, Duplicate Channel also into a new picture, and Ctrl+Alt+2 to 6.
- **Photoshop's preset files:** gradients, patterns, styles, shapes, swatches, curves and levels, from File > Import > Presets…, from each
  panel's menu, or dropped on the window.
- **Filter Gallery** with Photoshop's six groups and all 47 effects (basic).
- **For print:** clipping paths in PSD, TIFF and JPEG files, PDF with bleed and crop marks. **Fixed: Export As turned a CMYK picture into sRGB**
  on its way to PDF or TIFF.
- **Layers:** Quick Export and Export As for the chosen layers; Layer Style > Create Layers, Global Light, Scale Effects and Hide All
  Effects; Rasterize Layer Style; delete hidden or empty layers; Flatten All Effects and Masks; Color Decontaminate; Edit > Purge.
- **Brushes** paint Behind and Clear, and rub out while `~` is held.
- **Also new:** the Options button beside Auto in Levels and Curves, Export > Color Lookup Table, Pattern Preview,
  Transform > Scale and Rotate, a layer dropped on the New Layer button with Alt asks for its name, Escape turns a rotated view back. New pictures
  carry the working color profile.
- **Results like Photoshop's.** 953 public PSD files that hold Photoshop's own picture are drawn and compared (CIEDE2000, all color modes
  and bit depths). 865 match now, 67 are close and 21 differ; before this work it was 650, 232 and 71. A change that loses a match is noticed from now on. **Pictures you made with older versions can look a
  little different**, wherever the old look was not Photoshop's:
  - *Text:* letters are mixed with the picture the way Photoshop does it (Color Settings > Blend Text Colors Using Gamma, 1.45), and stand
    on its lines: leading, the first line of a box, margins, justification. Hyphenation (English) and the Every-line Composer are in the
    Paragraph panel. Warped text bends along Photoshop's own curves.
  - *Layer styles:* Bevel & Emboss in all styles and techniques, contours, glows, satin, soft edges and strokes. A glow's gradient used to
    run the wrong way.
  - *Adjustments:* Color Balance, Vibrance, Photo Filter, Exposure, Gradient Map, Hue/Saturation and Colorize, in RGB, Grayscale, CMYK,
    Lab and 32 bits.
  - *Filters:* Gaussian, Box and Motion Blur, Emboss, High Pass, Median, Maximum and Minimum, Unsharp Mask, Shadows/Highlights (with its
    clipping values), and how strong Add Noise is.
  - *Gradients* with Smoothness, the edges of shapes, masks and selections, Image Size (Bicubic, Smoother, Sharper, Bilinear), and the grays
    of Dot Gain.
- **Text whose font is not installed stays text** when a PSD is opened, and keeps its look until you change it. Small caps, ligatures and
  styles over a whole text come through. Box Blur and Shadows/Highlights stay smart filters.
- **The look of Photoshop 2027.** New grays, more contrast, rounded panels, buttons, fields and menus. Preferences > Interface has four color
  themes, two of them light, and a highlight color: Neutral, Blue or Ember, the orange Photogon had. (0.4.1 calls it Orange and makes it the default.)
- **Toolbar:** groups of tools open when the pointer rests on them (Preferences > Tools > Show Tool Groups on Hover turns it off and brings the
  small triangle back). All icons are drawn anew as one set. Quick Compare has a button at the foot.
- **Quick Compare** shows before and after left and right, above and below, or one at a time. The divider can be dragged, the picture can be
  zoomed and moved, and Done or Escape ends it.
- **Contextual Task Bar:** on from the start, with icons, and with other contents for a picture, a layer, a selection, a mask, text, a shape and
  a crop. It can be dragged, pinned and hidden; a right click beside the picture shows or hides it.
- **Color Picker:** the colors used last under the field, shared with the Color and Swatches panels; HSB beside RGB, with CMYK or Lab from a
  list.
- **Curves, Levels, Hue/Saturation, Selective Color, Channel Mixer:** colored dots choose the channel or range. Curves has round points and a
  graph tinted in the channel's color and its opposite, and shows the curves of all channels on RGB. Hue/Saturation's sliders show the colors
  they lead to.
- **Gradients:** opacity and color stops sit on one bar.
- **Panels:** tabs that do not fit are listed under a small arrow. Essentials opens with fewer panels, as Photoshop does; the others come back
  from the Window menu into the column of icons. A new workspace, Minimal, shows only Layers and Properties. Your own arrangement is kept.
- **Fixed: Levels layers in saved PSDs** lacked a mark that some programs insist on, and the mask of smart filters was packed in a way
  only Photogon could read. If you passed on a PSD with either of them, save it again.
- **Fixed:** smart filters from Photoshop 2026 vanished when the smart object was changed. Variable fonts from a PSD are found by
  Photoshop's names for them.
- **Fixed: long menus.** On a small screen, or with Windows' scaling at 150 %, the end of the View and Window menus could not be
  reached. Every menu scrolls now.
- **Help > Save Test Report…** writes down what Photogon runs on and what went wrong, for anyone who finds a problem. It holds no names
  of files and no pictures, shows you everything first, and is sent nowhere.

## 0.3.5 (25 December 2026)

Everything on the list of a test of 0.3.4 (57 points).

- **Closer to Photoshop, measured.** 852 public test files were drawn and compared with the picture
  Photoshop saved in them. 790 have one that can be compared; in 612 of them (573 before) at most 1 % of
  the pixels are off by more than 8 of 255. New ways, worked out from those pictures: Brightness/Contrast,
  the start of Levels' gamma, Exposure in Grayscale, Levels, Curves and Posterize in whole numbers at 8
  bits, knockouts with soft edges, several strokes on one layer, layers clipped to a shape or to an
  adjustment, one-pixel outlines, and the tables in Color Lookup layers, which were skipped before.
  **Pictures from 0.3.4 with a Brightness/Contrast layer look a little different now.**
- **Quick Selection** stays on the thing you paint instead of running on into everything of that color.
- **Object Selection** comes first under `W`, can be drawn as a **Lasso**, and has **Sample All Layers** and
  **Hard Edge**. Its finder shows whole objects first.
- **Type on a path:** click the path with the Type tool. A path you drew or picked stays visible with
  every tool.
- **Another color mode or bit depth asks** whether to merge the layers first. From 32 bits to 16 or 8 you
  go by way of **HDR Toning**. Bitmap and Duotone are made from Grayscale, and Indexed Color from 8 bits.
- **Convert to Smart Object** takes a layer's effects, fill opacity and masks inside.
- **Sky Replacement** shows its result on the canvas while you choose, and finds the old sky between leaves.
- **Remove** keeps the painted mark while it works. Switch off **Remove after each stroke** to paint
  several strokes and press Enter (Alt takes away, Escape forgets them).
- **Progress and Cancel** for everything that takes longer than a moment.
- **Match Color** without a second picture, and **Shadows/Highlights** with a tone and radius for each,
  Color and Midtone. HDR Toning leaves no dark ring around a bright sun.
- **Faster:** Reduce Noise, Surface Blur, and Median with a large radius.
- **Letters as in Photoshop:** `A` is Path Selection and Direct Selection; the Adjustment Brush is under `K`
  with the Frame tool, with its own place on the toolbar.
- **Small things:** every preview shows the picture's own colors, in every mode and with every profile;
  the first number of a window has the keyboard; Escape calls off the question about a download; the
  search box finds what only a panel's menu had; a taller Properties panel; Quick Mask without the
  moving outline; the name of a layer that others are clipped to is underlined; `Ctrl+Alt+Shift+E`
  makes "Layer 1", not "Stamp 1"; the Angle of turned text; `Ctrl+P` says how to print.
- **Fixed:** a damaged layered TIFF could close the program, and damaged files could ask for all the
  memory. The crop box stayed behind after rotating the picture. A turned crop left see-through corners
  in the Background. Filters pulled white in at the edges of Multichannel pictures. Content-Aware Fill
  gave wrong colors in CMYK and Lab. The canvas could lie half a pixel off at 100 %. Keys
  pressed while an object was cut out were lost; now they wait, and a click says what is still at work. Assign Profile offered gray profiles for RGB pictures. Add Noise
  and Mezzotint gave color in Grayscale. File Info named the wrong profile after a change to CMYK.

## 0.3.4 (25 December 2026)
- **Real CMYK, Lab, Grayscale and Multichannel.** They store their own channels at 8 and 16 bits. The
  Channels panel, painting, fills, masks, blend modes, Levels, Curves and Info work on them, and a
  CMYK color you type is laid down exactly. What Photoshop does not offer in a mode is grayed
  out, with the reason. CMYK and Lab projects from older versions are converted once when you open them, with a
  note; one undo takes it back.
- **32 bits per channel in linear light**, with an exposure slider in the status bar that changes only the
  view, and filters that keep highlights brighter than white.
- **Edit > Color Settings** (Ctrl+Shift+K): working spaces for RGB, CMYK, gray and spot colors, what to do
  when profiles do not match, how colors are converted, black point compensation, and sets you can save.
- **Printing:** View > Proof Setup with your own conditions, paper color and color blindness; total ink in
  Info; Image > Trap; spot channels that print over the picture; PDF files that keep CMYK, Lab, gray
  and spot colors, and PDF/X-4.
- **Files:** CMYK, Lab and Multichannel in PSD, PSB and TIFF both ways, CMYK and gray JPEG, gray PNG, and
  alpha and spot channels in TIFF. Gray pictures now open in Grayscale.
- **Fixed:** 32-bit PSD files from Photoshop opened too dark. Spot channels in PSD files were inverted.
  Gray profiles in files were ignored. Image Size and Rotate Canvas left alpha channels behind.
- **Models on your computer, if you want them.** Three open models can be downloaded from their
  makers. The first tool that could use one asks, shows its size and license, and checks the file. Without them everything works as before.
- **Select Subject and Remove Background** cut out people, animals and things cleanly.
- **Object Selection** shows the object under the pointer; click it, or drag a box as before.
- **Select Sky** works with clouds, dusk and night.
- **Refine Hair** in Select and Mask.
- **Remove and Content-Aware Fill** continue walls, lines and streets behind what you take out. Large
  photos keep their grain.
- **Camera Raw** has Subject and Sky masks.

## 0.3.3 (24 December 2026)

- **PSD and PSB files stay editable.** Saving now keeps 16 and 32 bits per channel and
  Grayscale; shapes as shapes (outline, fill, stroke, combined parts); fill layers with their
  patterns; pattern overlays; smart objects with their file, corners, warp, split warp, smart
  filters and the filter mask; vector masks with parts taken away, density and feather; saved
  paths, the Work Path, alpha and spot channels, layer comps, links, notes, and the artboards
  of the whole document. Warped and vertical text stays text.
- **Nothing is lost without a word.** What Photogon does not understand in a PSD is written
  back as it was while its layer has not changed. When it has, the warning names the layer
  and what is lost.
- **More opens live from a PSD:** text on a path, smart filters (the 58 whose stored form is
  known), warps of smart objects, and files inside smart objects that did not open before.
- **Text from a PSD** has the right font where the file only says it in its standard style
  (before, some of it opened in Photogon's own font).
- **TIFF:** Save layers writes them the way Photoshop does, beside Photogon's own copy, and
  layered TIFFs from Photoshop open with their layers. Grayscale pictures are saved in gray.

- **Camera Raw is a window of its own**, for raw photos and as a filter (Ctrl+Shift+A). Light,
  Color with the camera's white balance, Curve, Color Mixer, Point Color, Color Grading with up
  to three color tables, Detail, Effects with five kinds of glow, Optics, Geometry with guides,
  Calibration; Crop, Heal, Red Eye; masks from a brush, gradients, colors and brightness that
  add, subtract and intersect; presets, snapshots, before and after views, a histogram with
  clipping marks and a vectorscope, and a filmstrip for several files.
- **Raw photos** come from a new reader that knows many more cameras, Canon's CR3 among them,
  with better detail and color, clipped highlights rebuilt from the colors that are left, and
  portrait photos the right way up. The settings are kept in an `.xmp` file beside the photo,
  under Adobe's published names where the meaning is the same.
- **As a smart filter** Camera Raw keeps every setting changeable; Last Filter and actions know
  it too.

- **Liquify, Vanishing Point and Content-Aware Fill are windows of their own.** Liquify has
  Freeze, Thaw, Pin Edges and saved meshes; Vanishing Point has planes that fold round corners,
  with Stamp, Brush, Marquee and Transform in perspective (it replaces Place in Plane);
  Content-Aware Fill shows and lets you paint where it takes from.
- **Photomerge, Merge to HDR Pro, Contact Sheet, PDF Presentation, Fit Image, Crop and
  Straighten Photos** are in File > Automate.
- **Blur Gallery** with any number of pins, bokeh, strobe and noise; **Lens Blur** with a depth
  map; **Lighting Effects** with up to 16 lights; **Displace** with a picture of your own. All
  are smart filters.
- **Perspective Crop** keeps layers apart; **Perspective Warp** takes several joined planes;
  **Content-Aware Scale** has its box on the canvas and protects skin or a channel; Free
  Transform works on paths and on single points. Patch and Content-Aware Move show the picture
  while you drag. Remove and Content-Aware Move can look at all layers.

- **Brushes from Photoshop** (`.abr`) come in with everything: tips, dynamics, texture, dual
  brush, color, transfer, pose, options bar and folders. Your own can be saved as `.abr`.
- **New tips:** bristles, points that wear off and can be sharpened, and spray with drops. Nine
  brushes made of them are in the library.
- **The brush engine:** ten texture modes, texture in each tip with its own depth, eight ways
  for the two tips of a dual brush to meet, Purity, color per tip or per stroke, Brush
  Projection. Pressure, lean, wheel and turn of a pen can drive every setting they can drive in
  Photoshop.
- **Smoothing** up to 100% with Pulled String Mode, Stroke Catch-up, Catch-up on Stroke End and
  Adjust for Zoom.
- **Mixer Brush** with two wells: Wet, Load, Mix, Flow, twelve ready mixtures, loading a piece of
  the picture with Alt-click, cleaning and loading after each stroke.
- **Background Eraser and Color Replacement:** three ways of sampling, Discontiguous,
  Contiguous and Find Edges, Protect Foreground Color; Hue, Saturation, Color or Luminosity.
- **Art History Brush** with ten styles, Area and Tolerance. **Pattern Stamp:** Impressionist.
- **Noise gradients** wherever a gradient can be edited, also in PSD files.
- **Contours** have an editor with smooth points and corners; yours are kept, and saved to and
  loaded from `.shc` files.
- **Painting is several times faster** on large pictures: with a 300-pixel brush on 24 megapixels
  half of the moves are worked out within 9 ms (before: 43 ms) on a computer with two cores.
- **Windows stay open** when you click beside them. Only OK, Cancel and Escape close them, so a
  slip of the mouse no longer loses what you set.

## 0.3.2 (23 December 2026)

Smart objects, frames, artboards, and what Photoshop 2026 and 2027 added without AI.

- **Smart objects:** Skew, Distort, Perspective, Warp and Puppet Warp keep the original and can
  be changed or taken back later (Reset Transform). New: Export Contents, Relink to File,
  Embed All Linked and Convert to Layers. A mark on the layer shows when a linked file has
  changed or is missing.
- **Smart filters:** one mask for the filters of a layer, painted like any mask; a selection
  made beforehand becomes the mask. Each filter has its own eye, blend mode and opacity
  (double-click the icon at its right), and can be dragged to another place, or to another
  layer (Alt+drag copies it). Adjustments of the Image menu on a smart object become smart
  filters too.
- **Frame tool (K):** rectangles and ellipses that hold a picture. Drop or place a picture in
  one, move the frame or the picture alone, and make frames from shapes, text or layers.
- **Artboard tool (Shift+V):** draw artboards, choose a size from a list, or press + at a side
  (Alt+click copies the artboard with what is on it). The canvas grows in every direction,
  and layers go into the artboard they are drawn on or dragged to. Properties has the size,
  the position and the background color.
- **New adjustments:** Light, Color and Vibrance (with a white balance eyedropper), Clarity and
  Dehaze, and Grain, as adjustment layers with masks. Light and Color and Vibrance take the place of
  Brightness/Contrast and Vibrance in the layer menus; Version > Legacy in Properties goes back
  to those. The Image menu keeps Brightness/Contrast, and old files keep their look.
- **Dynamic Text:** buttons in the options bar, the task bar and Properties put text on a
  circle, an arch or a bow, where it sizes itself. Path Selection moves its start, middle and
  end, Direct Selection bends the line, and it can stand above, on or below the line. A text
  box can size its text to fit.
- **Placeholder text:** new text starts with words that are selected, so typing replaces them.
  Preferences > Type has your own words or turns it off; Type > Paste Placeholder Text.
- **Actions:** the panel has search, a picture of each action, descriptions, and a preview
  while the pointer rests on one. Recording also keeps painting, selections, text and changes
  to layers.
- **Layer > Tidy Layers (basic):** names layers after what is on them and removes empty ones,
  from a list you approve first.
- **Preferences > File Handling:** which formats Save As and Save a Copy offer, and in which
  order.
- **Changed:** Convert to Smart Object makes a Background an ordinary layer ("Layer 0") first,
  as in Photoshop. Projects saved by 0.3.2 do not open in older versions.

## 0.3.1 (23 December 2026)

The 67 findings of a thorough test of 0.3.0 ("Photogon 0.3.0 test findings").

- **Text:** Enter and Escape in a number box no longer reach the text behind it (before,
  Enter in the size box deleted what was chosen). Ctrl+Z works while you type, a word at a
  time. A text box keeps its height, has handles to resize and turn it, shows a + when the
  text does not fit, and the text is underlined while it is edited. Typing on an empty layer
  turns that layer into the text.
- **Colors closer to Photoshop**, measured against the pictures that Photoshop itself saved
  in public test files: Brightness/Contrast (the old way is Use Legacy), Hue/Saturation with
  ranges of your own, Black & White, Curves, Vivid Light, Hard Mix, the spread of shadows and
  glows, a group's Fill, and gradients (Smoothness and the methods Classic, Perceptual,
  Linear and Smooth). A shadow no longer fills a layer whose Fill is 0.
- **PSD files:** all 852 test files open now (44 did not). CMYK, Lab, Duotone, Multichannel,
  Grayscale, Indexed and Bitmap files open as RGB with a note. 16 and 32-bit files keep
  their depth. Shapes with their strokes, fill layers, smart objects, pattern overlays,
  artboards, extra channels, paths and layer comps are kept. The note about automatic slices
  is gone. **Saving** a PSD still loses some of these, and says which.
- **Select Subject, Object Selection and Remove Background** find whole objects much more
  often (still BASIC: no AI model). **Remove** has a new filler with Sample All Layers.
- **Smart objects:** double-click to open the inside, Save to put it back. Several layers in
  one smart object stay layers. Free Transform remembers its size and angle.
- **Warp:** drag anywhere in the picture, curve handles, grids of 3, 4 or 5, split lines and
  named shapes. Free Transform starts on Bicubic Automatic and is smooth while you drag.
- **Windows:** Liquify, Camera Raw Filter and the Filter Gallery fill the screen, with
  their own tools and pictures of each effect. OK and Cancel are in the same place in
  all of them. The first number has the keyboard, Tab stays inside, and one Enter accepts.
  Layer Style opens beside the layer, with a gradient editor and pictures of patterns.
- **Adjustments:** Auto, presets, eyedroppers, the range bar of Hue/Saturation, the pencil
  in Curves and a histogram in Threshold. Presets are shown on your own picture.
- **Large pictures:** a filter shows what is in view first, and OK keeps what the preview
  worked out. Gaussian Blur, Median, Lens Blur and Shape Blur are several times quicker.
  A 48-megapixel photo takes 0.5 GB instead of 1.2.
- **Crop** keeps the zoom, centers the picture as you drag and has six overlays (O steps
  through them). **Color Range** starts from the foreground color and samples on the
  picture. **File Info** can be edited. **Full Screen Mode** shows only the picture; tools and
  panels come out at the sides of the screen.
- **Changed shortcut:** Ctrl+Y is Proof Colors, as in Photoshop. Redo is Ctrl+Shift+Z.
- **Look:** boxes and ticks have outlines, labels come before sliders, sliders that go both
  ways fill from zero, the Layers panel has a Fill box and one row of filters, new panels
  dock, and there are scroll bars. A message over the picture says why a tool cannot
  paint.

## 0.3.0 (23 December 2026)

Built phase by phase.

- **Phase 1, bugs that lost work:**
  - Quick Mask on pictures larger than 256 pixels: leaving it now selects the
    whole picture except what was painted. Before, only the 256-pixel blocks the
    brush touched were selected, and Delete cleared a block around the stroke.
  - Edit > Paste (Ctrl+V) puts the pixels in the middle of the selection, or of
    the part of the picture on screen, as Photoshop does. Before, they went back
    to where they were copied from, which could be off the canvas of a smaller
    picture. **Changed shortcut behavior:** the old placement is now Edit >
    Paste Special > Paste in Place (Ctrl+Shift+V).
  - New: Paste Into (Ctrl+Alt+Shift+V) and Paste Outside, which paste onto a new
    layer masked by the selection; Copy Merged (Ctrl+Shift+C). Edit > Paste
    also pastes a picture copied in another program (only Ctrl+V did before).
  - Selected pixels moved with the Move tool float until something else
    changes the picture: moving them again brings back what they covered, and
    undoing one move keeps them floating. Arrow keys with the Move tool now move
    the selected pixels when there is a selection, as in Photoshop (before,
    they moved the whole layer).
- **Phase 2, the Background layer and the Edit menu:**
  - A flat picture (JPEG, PNG, BMP, TIFF without transparency) opens as a locked
    **Background** layer, as in Photoshop; a picture with transparency opens as
    "Layer 0". New documents made with a color start with a Background too (the
    New dialog now also offers the background color).
  - The Background stays at the bottom and cannot be moved, styled or given an
    opacity or blend mode. Delete, Cut, the Eraser and moved pixels leave the
    background color on it. Click its lock or double-click it (or Layer > Layer
    from Background) to make it an ordinary "Layer 0"; Layer > Background from
    Layer goes the other way. Flatten Image and Merge Visible give a Background.
    PSD files keep it.
  - New: **Edit > Fill…** (Shift+F5 or Shift+Backspace) with Foreground,
    Background, Color, Content-Aware (basic), Pattern, History, Black, 50% Gray
    and White, a blend mode, opacity and Preserve Transparency; Alt+Shift+Backspace
    and Ctrl+Shift+Backspace fill while keeping transparency.
  - New: **Edit > Stroke…**: a line inside, centered on or outside the selection's
    edge.
  - New: **Edit > Fade…** (Ctrl+Shift+F) right after a filter, stroke or fill;
    **Toggle Last State** (Ctrl+Alt+Z); **Edit > Transform > Again**
    (Ctrl+Shift+T) and **Duplicate and Again** (Ctrl+Alt+Shift+T).

- **Phase 3, panels and workspace:**
  - Panels are **tab groups** now, not one long folding list. Click a tab to
    bring it forward, drag it onto another group, between groups (a blue line
    shows where), to the side of the picture for a new column, or out to float.
    The dots at the left of a group move the whole group. Drag the borders to
    resize groups and columns, the Layers panel included. Double-click a tab to
    fold its group.
  - **Icon columns**: the double arrow at the top of a column folds it to icons,
    with names if it is wide enough. Clicking an icon opens its panel beside it.
  - New Essentials, Painting, Photography and Typography workspaces.
    **Changed:** if you never moved a panel in 0.2 you get the new layout. If you
    did, or saved a workspace, your panels keep their order, each in a group of
    its own; Window > Workspace > Reset gives the new layout.
  - Every panel's **menu** (top right) holds its own commands. **Changed:** Dock
    Left, Dock Right, Move Up and Move Down are gone, because dragging does it.
    Layers has Panel Options for the size and contents of thumbnails.
  - New panels: **Adjustments** (a button for each kind, and eight ready-made
    looks), **Brushes** (in folders, with search), **Styles**, **Shapes** (drag
    one onto the picture), **Tool Presets** and **Notes**. Warp Text is a dialog.
  - Group Layers (Ctrl+G) now groups every selected layer, and there is a New
    Group command for an empty one.
  - Window menu: ticks for the panels on screen, and F5 Brush Settings, F6 Color,
    F7 Layers, F8 Info, Alt+F9 Actions.
  - **Preferences** has a page for each subject and a Cancel button. New
    settings: zoom with the scroll wheel, animated zoom, overscroll, painting and
    other cursors, checkerboard size and colors, gamut warning, guide, grid and
    slice colors, the unit of the size dialogs, how many recent files are kept,
    smart quotes, font preview size, and a history log. **Changed:** zooming is
    animated and typed quotes are curly unless you turn those off, and Open
    Recent keeps 20 files instead of 12.
  - The options bar ends with a search button and a workspace switcher.
- **Phase 4, Color Picker, painting and the toolbar:**
  - One **Color Picker** dialog behind every color box: a field and a vertical
    slider for the component you choose (H, S, B, R, G, B, L, a or b), new and
    current colors, HSB, RGB, Lab, CMYK and hex numbers, Only Web Colors, the
    out-of-gamut and web-safe warnings, and Add to Swatches. While it is open,
    click the picture to take a color from it. OK is one step in History and
    Cancel leaves none.
  - **Brush library**: 33 brushes in General, Dry Media, Wet Media and Special
    Effects, all drawn by Photogon itself. Each painting tool keeps its own tip,
    also after a restart.
  - **Right-click** with a painting or retouching tool opens the brush picker at
    the pointer. **Changed:** the menu that was there (Cut, Copy, selections) is
    in Edit and Select, and still opens with the other tools. **Alt and a right
    drag** changes size (sideways) and hardness (up is softer).
  - **Changed:** `[` and `]` take Photoshop's steps (1 px under 10, then 10, 25,
    50 and 100), and Shift with them changes hardness by 25% instead of 10%.
  - **Brush Settings** is a list of parts with tick boxes, each with a page.
    New: Transfer, Brush Pose (basic), Noise, Wet Edges, Protect Texture, Flip X
    and Y with jitter, and pictures to choose the tip, the second tip and the
    texture from.
  - Options bars: a blend mode for Clone Stamp, Pattern Stamp, Healing Brush,
    Spot Healing Brush, Blur, Sharpen, Smudge and History Brush; pressure buttons
    for size and opacity; Eraser Mode (Brush, Pencil, Block) and Erase to
    History; which layers Clone Stamp and Healing Brush sample, with Ignore
    Adjustment Layers; Spot Healing types and Sample All Layers; Patch
    Content-Aware (basic), Transparent and Use Pattern; Protect Tones, Protect
    Detail, Vibrance, Finger Painting; Eyedropper averages up to 101 by 101, its
    layers and the sampling ring; Anti-alias for the Paint Bucket.
    **Changed:** Strength is called Exposure for Dodge and Burn and Flow for the
    Sponge; Protect Tones, Protect Detail, Vibrance and the bucket's Anti-alias
    start switched on, as in Photoshop; Clone Stamp and Healing Brush no longer
    share one brush.
  - **Changed: the Gradient tool** makes a Gradient Fill layer whose ends and
    stops stay on the canvas while the layer is selected. Choose Classic
    Gradient in the options bar to paint into the layer as before. The five
    types are buttons.
  - The **History Brush** brings back clear places too. Before, it could only add.
  - **Toolbar**: Quick Mask and Screen Mode buttons under the colors
    (double-click Quick Mask for its options, with Color Indicates), and a double
    arrow for one or two columns. **Changed:** Gradient comes first under G and
    Spot Healing first under J; the first start selects Move, and later starts
    the tool you used last.
- **Phase 5, the Layers panel:**
  - The **whole row** is the target, not just the name: click picks, Ctrl+click
    adds or removes, Shift+click takes a range, and dragging anywhere moves the
    layer with everything else that is picked (Alt copies). Dropping on the
    middle of a group puts layers in it. Text shows a "T", adjustments their
    own icon, groups a folder.
  - **Eyes:** drag down the column to show or hide several; Alt+click shows only
    that layer and Alt+click again brings the rest back.
  - **Double-clicks:** the name renames (Tab goes on to the next layer); the
    empty part of the row or a picture thumbnail opens Layer Style on its new
    **Blending Options** page; an adjustment, fill or smart object thumbnail
    opens Properties; a text thumbnail selects all its text.
  - **Mask thumbnails:** Shift+click turns the mask off and on, Alt+click shows it
    alone, Ctrl+click loads it (Shift adds, Alt subtracts), double-click opens
    Properties with the mask's settings first.
  - A styled layer lists its **effects** under it, with an eye for all of them and
    one for each. Double-click one to open its page. Drag the fx mark (or one
    effect) to another layer to move it, with Alt to copy it, or to the bin.
  - **Changed: the right-click menu** is short and scrolls in a low window. What
    it no longer has is in the Layer menu.
  - **Changed: the footer** has Photoshop's buttons in Photoshop's order: link,
    fx, mask, fill or adjustment, group, new layer, bin. Drop layers on group,
    new layer or the bin. Alt+click New Layer for its dialog, Ctrl+click to add
    below. The bin asks first; Alt+click it, or tick "Don't show again", and it
    does not. Duplicate, up and down are in the Layer menu.
  - **Layer > Arrange** with Bring to Front, Send to Back and Reverse. Keys to
    pick and move layers and to step through blend modes are in the shortcut
    list. Alt+click the line between two layers clips them.
  - **Changed: Ctrl+J** is Layer via Copy. It and Layer via Cut drop the
    selection. Duplicate Layer… asks for a name and a document.
  - **Changed:** the entries in Layer > Layer Style open Layer Style on that effect,
    instead of switching it on and off.
  - New: **vector masks** that stay paths (Reveal All, Hide All, Current Path). Click
    the thumbnail and the Pen and path tools change it. PSD files keep the simple
    ones both ways. Also new: Matting (Defringe, Remove Black Matte, Remove White
    Matte), Hide Layers, Rename Layer, New Group and Group from Layers with a
    dialog, New Smart Object via Copy, and a Smart Objects submenu.
  - **Properties** has editable W, H, X, Y and angle, and Align and Distribute
    buttons when several layers are picked.
  - Layers copied to another document take their patterns and smart object
    originals with them. Before, those could turn into the wrong picture.
- **Phase 6, selecting, moving, transforming, cropping and the view:**
  - **Select and Mask (basic)** takes over the window (Ctrl+Alt+R, or the button in
    every selection tool's bar). The picture is the preview: Onion Skin, Marching
    Ants, Overlay, On Black, On White, Black & White or On Layers. Tools: Quick
    Selection, Refine Edge Brush, Brush, Object Selection, Lasso, Hand, Zoom.
    Settings: Radius, Smart Radius, Smooth, Feather, Contrast, Shift Edge, and
    Decontaminate Colors. It gives a selection, a layer mask, a new layer or a new
    document. **Changed:** it was a small dialog with a Radius of 8 and Smooth of 2;
    now everything starts at 0. No AI: edges are found by color and contrast.
  - **Selection tools:** New, Add, Subtract and Intersect are icon buttons. Style has
    Width, Height and a swap button. Hold Space while drawing a marquee, a shape or a
    crop box to move it. Quick Selection has Sample All Layers (**changed:** off, it
    looks at the active layer only) and Enhance Edge.
  - **Select menu** in Photoshop's order, with a Modify submenu, Deselect Layers, Find
    Layers and Isolate Layers. "Layer Opacity" is now **Load Layer Transparency**.
    Feather can soften the sides of the canvas too.
  - **Dragging between documents:** drag a layer or selected pixels with the Move tool,
    or a layer from the Layers panel, onto another document's tab, wait for it to come
    forward, and drop. Shift keeps the place it had.
  - **Right-click with the Move tool** (Ctrl+right-click with any other) lists the
    layers under the pointer. Double-clicking text with the Move tool edits it. Ctrl
    over a selection shows scissors: a drag would cut the pixels out.
  - **Free Transform:** a right-click menu with every mode, turns and flips; H and V
    skew; W and H linked by a chain; a Warp button; Apply and Cancel at the right end.
    Going back to Free Transform keeps what Skew, Distort, Perspective or Warp did.
    **Changed:** the reference point is hidden until you tick it, so dragging the
    middle of the box moves the layer. "Show transform controls" on the Move tool
    draws the box without starting a transform; grab a handle to start.
  - **Numbers beside the pointer:** size while drawing, distance while moving, percent
    and angle while transforming. Preferences > Interface > Show Transformation Values
    picks the corner, or Never.
  - **Changed: Crop** moves the picture under a still box: drag inside to move it,
    outside to turn it. The gear in the bar has Use Classic Mode for the old way.
  - **Changed: scrolling.** Ctrl+scroll goes sideways, Alt+scroll zooms. A picture that
    fits the window stays in the middle unless Overscroll is on. Fit on Screen also
    enlarges small pictures. Double-click the Hand icon to fit, the Zoom icon for 100%.
  - **View menu:** Extras (Ctrl+H) hides selection edges, guides, grid, paths, notes and
    slices together; Show picks which. New: a pixel grid above 500%, layer edges, 200%,
    Print Size, Flip Horizontal (on screen only), New Guide Layout, New Guides from
    Shape, and single channels (Ctrl+3, 4, 5; Ctrl+2 for all).
  - The **tab** reads "photo.png @ 100% (Layer 1, RGB/8)", with an asterisk for unsaved
    changes.
  - Fixed: double-clicking a word while typing, a gradient's color stop and a Curvature
    Pen anchor now works with a real mouse; before, only a very fast click counted.
- **Phase 7, type, shapes and paths:**
  - **Typing:** clicking outside the text only finishes it; the next click starts new
    text. A text layer is named after its words until you rename it. Painting or using a
    filter on a text, shape, fill or smart layer asks whether to rasterize it (or, for a
    filter, to convert it to a smart object) and then carries on. A grayed menu entry says
    why when you point at it.
  - **Type options bar:** a font style menu beside the font (Light, Bold, Condensed and so
    on), the size with its unit and a list of common sizes, anti-aliasing (None, Sharp,
    Crisp, Strong, Smooth), orientation, alignment icons, Warp Text, the Character panel
    button, and cancel and commit at the right end. The font list opens tall, with the
    cursor in its search box.
  - **Character panel:** Faux Bold and Faux Italic, leading as a number or (Auto), kerning
    as Metrics, Optical (basic) or a number, language, anti-aliasing. Both type panels also
    work with no text chosen: they set up the next text. Photoshop's formatting keys work
    while typing (see Shortcuts). **Changed:** the Bold and Italic buttons left the options
    bar, and new text starts with Sharp edges.
  - **Shape tools:** Rectangle, Ellipse, Triangle, Polygon, Line and Custom Shape are tools
    of their own under U, each drawing a Shape layer, a Path or Pixels. The bar has Fill and
    Stroke swatches (none, color, gradient, pattern), stroke options, W and H, path
    operations, alignment, arrangement and Align Edges. A shape keeps handles on the canvas
    to resize and turn it, and round handles for its corners. Lines can have arrowheads. A
    click on the canvas asks for a size. Properties has the live numbers. **Changed:** the
    one Shape tool is gone; a star is the Polygon tool with a Star Ratio below 100%.
  - **Pen:** Shape or Path mode, path operations, Rubber Band, Auto Add/Delete, Delete
    Anchor Point and Convert Point tools. A new path is the **Work Path** until you save it.
    **Changed:** drawing with no path chosen replaces the Work Path, and Fill and Stroke
    moved from the Pen's bar to the Paths panel.
  - **Paths panel:** thumbnails, the outline of the chosen shape layer, and buttons to fill,
    stroke, load as a selection, make a path from a selection, add a mask, add and delete.
    Alt+click a button for its options.
  - Alt+Backspace and Ctrl+Backspace recolor a text layer, a shape or a solid fill.
  - Esc closes an open menu without also cancelling the text being typed.

- **Phase 8, Image menu, adjustments, layer styles and filters:**
  - **Image Size** shows a preview you can zoom and drag, has Fit To sizes, a link
    chain, units with Percent, seven ways to resample and Scale Styles. **Canvas
    Size** has New Size, Relative, the anchor and the color of the new part.
  - The **Image menu** follows Photoshop's: Duplicate, Image Rotation, and Auto Tone,
    Auto Contrast and Auto Color directly in it. Channel commands moved to the
    Channels panel's menu.
  - **Adjustment layers in Properties** have the histogram, presets, Auto, black, gray
    and white eyedroppers and the on-image tool, tabs for the adjustment and its mask,
    and buttons to clip, compare (also `\` held down), reset, hide and delete.
  - **Curves**: drag a point off the graph or press Delete to remove it; arrow keys
    nudge; `+` and `-` go from point to point. **Changed:** a right-click no longer
    deletes a point.
  - **Layer Style** is a full-size window: Styles, Blending Options with split Blend If
    sliders, Contour and Texture for bevels, Gloss Contour, Stroke Emboss, Layer Knocks
    Out Drop Shadow, Make Default, New Style and a preview swatch. **Changed:** effects
    inside a layer no longer take on the layer's blend mode unless Blend Interior
    Effects as Group is on, as in Photoshop.
  - **Filter windows** have a preview pane with zoom; click the picture to aim it. New:
    Average, Blur, Blur More, Sharpen Edges, Sharpen More, Shake Reduction (basic),
    HSB/HSL and Convert for Smart Filters. **Changed:** Sharpen runs at once, without a
    window; use Unsharp Mask for a strength of your own.
- **Phase 9, files, saving and export:**
  - **Changed: Ctrl+S on an opened JPEG, PNG, TIFF, BMP, GIF or WebP writes that file**,
    with the format's own options the first time. If the picture has layers or anything
    else the file cannot hold, Save As opens instead. Revert (F12) works for every
    opened file and is a step you can undo.
  - **Save a Copy** offers every format. Save As offers the ones that keep layers
    (Photogon, PSD, PSB, TIFF), or all of them if you turn on Enable legacy Save As in
    Preferences > File Handling.
  - **File > Export**: Export As with a large preview of the finished file, canvas size,
    metadata and color choices; Quick Export as the format you set; Save for Web
    (Legacy) (Ctrl+Alt+Shift+S, basic); Artboards, Layer Comps and Layers to Files.
  - **Load Files into Stack** (File > Scripts), **Auto-Align Layers** and **Auto-Blend
    Layers** (Edit menu, both basic) for panoramas, focus stacking and taking passers-by
    out of a scene.
  - **New Document** has tabs of sizes (Recent, Saved, Photo, Print and so on), your own
    presets, orientation, artboards, any background color and a color profile. It takes
    the size of a picture on the clipboard.
  - The File and Edit menus follow Photoshop's order. **Changed:** Place is now **Place
    Embedded**, which makes a smart object with the transform box around it. New: **Place
    Linked**, Open as Smart Object, Replace Contents and Update Modified Content.
  - History uses Photoshop's names for its steps.
  - New shortcuts: Close Others (Ctrl+Alt+P), Keyboard Shortcuts (Ctrl+Alt+Shift+K),
    Menus (Ctrl+Alt+Shift+M).

- **Phase 10, polish and the audit again:**
  - The **options bar** starts with the tool's picture, with its presets behind it, and
    uses pictures where it spelled things out: align and distribute on the Move tool,
    Airbrush, Straighten, cancel and commit. Auto-Select picks a layer or its group. The
    Hand and Zoom bars have 100%, Fit Screen and Fill Screen.
  - The **Color panel** is a hue cube as large as the panel. HSB and Lab sliders are in
    its menu.
  - Ctrl+Tab and Ctrl+Shift+Tab go round the open documents.
  - One spelling, "Color", everywhere (also Center, Gray and Stylize), and tools have
    their full names in tooltips.
  - Every finding of the audit of 0.2.0 was tried again in the release build.
  - Fixed: JPEG files that store each color in a scan of its own could open with green
    stripes.

## 0.2.0 (16 December 2026)

The program was renamed from Lamina to Photogon. `.lamina` projects still open,
0.1.0 settings are copied over on first start, and the installer replaces an
installed 0.1.0. Items marked BASIC or UNTESTED above are part of this release
with the limits described there.

- **Layers and editing:** several layers selected at once, link, align and
  distribute; Merge Visible, Merge Selected, Stamp Visible, New Layer via Cut;
  copy and paste whole layers between pictures; layer locks, search, filter and
  color labels; right-click menus; Place, drag and drop, Open Recent, Revert,
  Save a Copy; autosave and crash recovery; reorderable tabs; History snapshots;
  a Preferences window with remappable shortcuts.
- **Color:** 16 and 32-bit editing; Grayscale, Indexed, Bitmap, Duotone, Lab,
  CMYK and Multichannel modes; a Channels panel with alpha and spot channels,
  Apply Image and Calculations; ICC profiles, soft proofing and a gamut warning;
  print resolution and EXIF, XMP and IPTC data; OpenEXR and Radiance HDR.
- **Selections and masks:** single-row and single-column marquees, fixed ratio
  and size, Magnetic Lasso, Quick Selection, Selection Brush, Object Selection,
  Color Range, Focus Area, Select and Mask, Select Subject, Select Sky, Remove
  Background, Grow, Similar and the Modify commands, Quick Mask, vector masks
  (made into pixel masks), mask density and feather, the Adjustment Brush.
- **Layer styles and layer types:** fill opacity, Blend If, knockout and channel
  blending; inner shadow, inner glow, satin, bevel and emboss, color, gradient
  and pattern overlays, several copies of one effect, saved styles; fill
  layers; smart objects and smart filters; artboards; layer comps.
- **Painting:** a brush engine (custom and sampled tips, angle, spacing,
  scatter, texture, dual brush, color dynamics, smoothing, symmetry, airbrush)
  with presets and `.abr` import; Pencil, Color Replacement, Mixer Brush,
  Background and Magic Eraser, Blur, Sharpen, Smudge, Dodge, Burn, Sponge,
  History and Art History brushes; a gradient editor; patterns and Pattern
  Stamp; swatches; HSB and Lab pickers.
- **Retouch, crop and measure:** Spot Healing, Remove, Patch, Content-Aware
  Move, Red Eye, a Clone Source panel; crop presets, turned crops and
  Perspective Crop; slices; color samplers, the ruler, notes and counts.
- **Adjustments and filters:** many new filters (blurs, sharpening and noise,
  distort, pixelate, stylize, render), a Blur Gallery, Liquify, a Filter
  Gallery; Photo Filter, Channel Mixer, Selective Color, Color Lookup,
  Hue/Saturation by color range, Replace Color, Equalize, Shadows/Highlights,
  Match Color, the Auto commands, Clarity, Dehaze, HDR Toning, Camera Raw
  Filter, Lens Correction, Adaptive Wide Angle, Upscale, Sky Replacement and
  Place in Plane.
- **Type, shapes and transform:** typing on the canvas, paragraph text, mixed
  styles, character and paragraph settings, text on a path, warped text,
  vertical type, type masks, a Glyphs panel, spell check, find and replace,
  editable PSD text; triangle, star and custom shapes, gradient and pattern
  fills, dashed strokes, combined shapes, Freeform and Curvature Pen, path
  editing tools and a Paths panel; Skew, Distort, Perspective, Warp, Puppet
  Warp, Perspective Warp and Content-Aware Scale, Rotate Canvas by any angle,
  Trim, Reveal All and Rotate View.
- **Workspace:** rulers, guides, grid, snapping and Smart Guides; Navigator,
  Info and Histogram panels; dockable, floating and collapsible panels and
  saved workspaces; a toolbar with flyouts; options bar presets; a
  context-sensitive Properties panel; a start screen; Quick Compare; screen
  modes; command search; interface scaling; the Contextual Task Bar; documents
  side by side and tabs in their own windows; hiding menu entries.
- **Files and automation:** opening SVG, PDF, Camera RAW, AVIF and every frame
  or page of GIF, WebP and TIFF files; saving TIFF, GIF, BMP, TGA, PDF, SVG,
  AVIF and PSB; an Export window with resizing, several sizes and a file-size
  preview; Quick Export; Actions; Batch and Image Processor; droplets; Rhai
  scripts and data-driven variables; a frame Timeline with animated GIF and WebP
  export.
- **Installer:** upgrades 0.1.0 in place; uninstalling now removes all its
  registry entries, and can remove your settings if you tick the box.

Changed from 0.1.0, worth knowing: Export moved to Ctrl+Alt+Shift+W (Ctrl+Shift+E
is now Merge Visible); Blur, Sharpen and Smudge moved from R to N (R is Rotate
View); W now starts with Quick Selection (the Magic Wand is fourth in its group);
plain G returns to the last tool of its group and Shift+G cycles through it.

## 0.1.0 (9 December 2026, as Lamina)

The first release: layers, groups, blend modes, masks, adjustment layers,
clipping masks and three layer effects; move, brush, eraser, fill, gradient,
eyedropper and crop; marquee, lasso and magic wand selections; Free Transform,
text and shapes; levels, curves, hue/saturation and other adjustments; blur,
sharpen, noise and other filters with live preview; clone stamp, healing brush
and the pen tool; `.lamina` projects, PSD, PNG, JPEG and WebP; tiled storage
with undo of changed tiles; a Windows installer.
