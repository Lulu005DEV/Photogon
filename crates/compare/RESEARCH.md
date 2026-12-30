# What the reference files do not cover

Looked up on 28 Dec 2026 in Adobe's help pages, papers, articles and open projects. A number is used only when a file made in
Photoshop confirms it, or when two sources that do not copy each other agree. "Now" is what Photogon 0.3.5 does.

- **Confirmed**: may be used in Phase 12.
- **One source**: somebody measured it in Photoshop and wrote the numbers down, but nobody else is known to have. Stays
  "not measured" for Photogon until a second source or a file turns up.
- **Not known**: nothing beyond Adobe's description.

"PhotoCraft" is github.com/storytold/photocraft at 35f37c055ad4 (MIT or Apache 2.0). Its authors ran Photoshop 25.4 to 27.11
and wrote what came out into their tests; the paths are its files.

| Item | Standing | Finding |
| --- | --- | --- |
| Type laid on the picture | Confirmed by files | see 1 |
| Image Size methods | Confirmed by two measurements | see 2 |
| Auto Tone, Auto Contrast, Auto Color | Confirmed in part (Adobe) | see 3 |
| Dust & Scratches | Confirmed in part | see 4 |
| Find Edges | Confirmed by two sources, strength by one | see 5 |
| Radial Blur | Confirmed in part | see 6 |
| Surface Blur | Published, not measured | see 7 |
| Equalize | One source | see 8 |
| Brush tip and its fade | One source | see 9 |
| How a held airbrush builds up | One source | see 9 |
| Smart Blur | One source | see 10 |
| Match Color | One source | see 11 |
| Replace Color | One source | see 12 |
| Offset | Known from Adobe's description | see 13 |
| Smart Sharpen, Reduce Noise | Not known | see 14 |
| Preserve Details 1 and 2.0 | Not known | see 2 |

## 1 Type
The corpus shows Photoshop's own letter pixels beside its finished picture, so the way it lays one on the other can be worked
out. It mixes as `encode((a * t^(1/1.45) + (1 - a) * b^(1/1.45))^1.45)`, with t and b the amounts of light of text and
background. In ten files with one text layer on white the largest difference is 0.5 of 255: rounding. 1.45 is also the value
of "Blend Text Colors Using Gamma" that Photoshop's Color Settings start with.
Now: letters are mixed like any other pixels, up to 40 of 255 off at their edges. 52 of the 54 "close" type files show
just this, with the same largest difference.

## 2 Image Size
Two measurements, of versions many years apart, give the same kernels: J. Summers on Photoshop CS5.1
(https://entropymine.com/resamplescope/notes/photoshop/) and PhotoCraft on 25.4 (`crates/algo/src/resample.rs`, every weight
within 1/4000). `s` is the scale, kernels are the Keys cubic with parameter a (C = -a):
- Bicubic: a = -0.75. Reducing widens it by 1/s.
- Bicubic Smoother: stretched by 1.15; enlarging a = -0.625, reducing a = -1.125 + 0.5 s.
- Bicubic Sharper: stretched by 1.05; enlarging a = -1, reducing a = -2.6 + 1.6 s.
- Below a quarter of the size: first a plain average down to four times the target, then the kernel for a quarter.
- Bilinear: a triangle, below half the size a plain average.
- All rows first and then all columns, clipped to the range of the picture in between. PhotoCraft adds: sample positions are
  rounded to 1/128 pixel.
- Automatic: Smoother for enlarging, Sharper for reducing (Adobe,
  https://helpx.adobe.com/photoshop/desktop/crop-resize-transform/resize-adjust-resolution/resampling-options.html).
Preserve Details: Adobe describes it only; PhotoCraft has a guess of its own.
Now: Bicubic a = -0.5, Smoother is Mitchell and Netravali's 1/3, 1/3, Sharper a = -0.75.

## 3 Auto commands
Adobe, https://helpx.adobe.com/photoshop/using/making-quick-tonal-adjustments.html: Auto Tone is Enhance Per Channel Contrast,
Auto Contrast is Enhance Monochromatic Contrast, Auto Color is Find Dark & Light Colors with Snap Neutral Midtones; "By default,
Photoshop clips 0.1% of shadow and highlight pixels"; "Auto Color uses RGB 128 gray as the default midtone target." The CS4
manual says the same, with 0.5% for Auto Contrast (https://www.manualsdir.com/manuals/753896/adobe-photoshop-cs4.html?page=197).
How the dark and light colors are found, and how far midtones are moved, is not published.
Now: 0.1% is right for all three. Auto Color brings the averages together instead of moving them to 128.

## 4 Dust & Scratches
The median of the surroundings, taken only where it differs from the pixel by more than the threshold (the blog of
"Modern Photoshop Color Workflow", http://www.moderncolorworkflow.com/blog/dust-scratches-discussion; PhotoCraft `dust_and_scratches_threshold_tests.rs`: a
difference of just the threshold stays). One source: the surroundings are a square, one color beyond the threshold replaces all
of them, see-through pixels do not count.
Now: the same rule.

## 5 Find Edges
Sobel's two gradients for each channel, their length taken from white. ImageShop
(https://www.cnblogs.com/Imageshop/p/3171425.html, which finds about 10% between it and Photoshop) and PhotoCraft
(`stylize.rs`: a step of 60 darkens by 240 in 27.11).
Now: the same.

## 6 Radial Blur
Adobe: Spin turns by the amount in degrees, Zoom is an amount from 1 to 100. PhotoCraft and Photogon came to the same reading
apart from each other: an arc of `amount` degrees centered on the pixel; a stretch of the ray `amount`/2 percent long towards
the center. One source: beyond the picture its edge is repeated.
Now: the same arc and stretch. Quality takes 12, 32 or 96 samples whatever the length, PhotoCraft one for each pixel of it.

## 7 Surface Blur
Each channel on its own, over a square of 2r + 1: a neighbor counts `1 - |difference| / (2.5 * threshold)`, never less than 0.
Published in several Chinese articles that seem to share one origin (https://www.cnblogs.com/mightycode/p/6283038.html,
https://www.cnblogs.com/mtcnn/p/9412452.html, https://www.p-chao.com/2020-11-29/保边滤波之surfaceblur/) and used by PhotoCraft
(`blur.rs`). None shows it against Photoshop's own result, so it is likely but not confirmed.
Now: a bell curve over the difference of all colors together.

## 8 Equalize
PhotoCraft (`extra_cmds.rs`): one histogram of all red, green and blue values together, 256 steps, one table for the three
channels. At 8 bits a value goes to the middle of its step, stretched so that the first and the last value in use become black
and white; at 16 and 32 bits to the end of its step.
Now: a histogram of the brightness, and colors keep their ratio.

## 9 Brushes
PhotoCraft (`crates/paint/src/lib.rs`, 27.11, single dabs): a solid core, then `exp(-((d - core) / width)^2)`. Core and width as
parts of the radius, for hardness 0, 10 .. 100%: core 0, .14, .28, .40, .52, .63, .70, .78, .84, .89, 1; width .664, .58, .50,
.44, .36, .29, .24, .19, .15, .11, 0. The edge is never narrower than about 1.2 pixels. A soft tip paints beyond its size.
Within a stroke, dabs build up by the flow to the brush's opacity and no further. A held airbrush adds about ten dabs a second,
and a click with it lays two (`airbrush_rate_tests.rs`: 13 px, soft, flow 10%, black on white: 205 after a click, 26 after 2 s).
Now: a smooth curve from the core to the size, which ends there: at hardness 0 a softer middle and nothing outside.

## 10 Smart Blur
PhotoCraft (`blur2.rs`): the plain average of the neighbors in a circle that differ by no more than the threshold in every
channel; with radii under 1 they count less. Edge Only draws a pixel white if its right or lower neighbor differs by more than
the threshold.
Now: nearly the same average; the edges are drawn by how many neighbors were left out.

## 11 Match Color
PhotoCraft (`tone.rs`): Reinhard and others' "Color Transfer between Images" (IEEE Computer Graphics and Applications, 2001) in
its logarithmic space: mean and deviation of the source for those of the target. Luminance multiplies the light by
(L / 100)^(1/sqrt 3), Color Intensity adds the logarithm of I / 100 to the deviation. At 8 bits only.
Now: mean and deviation in Lab.

## 12 Replace Color
PhotoCraft (`tone.rs`): distance in Lab for each axis, lightness x 2, a and b x 2.55, the largest of them; falling off by a
quadratic B-spline as wide as the fuzziness x 256/255, half at half its width.
Now: a falloff of our own.

## 13 Offset
Moves the picture by whole pixels; what comes free is clear, or the edge repeated, or the other side. No number to measure.

## 14 Smart Sharpen, Reduce Noise
Adobe describes the settings only. For Smart Sharpen, KookaPictura (https://github.com/KookaStudio/KookaPictura/pull/240) read
two screenshots of Photoshop and says itself that this is no measurement; PhotoCraft's Lens and Motion Blur are its authors' own
choice, its Sharpen Details in Reduce Noise is fitted to one picture. Both stay "not measured".

## Tried without result
Threads on photo.net (Snap Neutral Midtones, no numbers) and comp.graphics.algorithms; Photopea's article on Surface Blur
(speed only); patents for equalizing and noise (none by Adobe for these commands). Not reachable: a thread on RetouchPRO about
Unsharp Mask, two CSDN articles, and some of PhotoCraft's issues (their numbers are in its tests).

# Measured on files that Photoshop wrote (0.3 Phase 12)
These come from the corpus itself, not from a text: each formula was fitted to Photoshop's stored pictures and then drawn again
over all files. PhotoCraft's code was read for ideas; what stands here is what the files confirm.

- **Smooth gradients:** with Smoothness at 100% a color runs on a Catmull-Rom curve through the four stops around it.
- **Dot gain:** Dot Gain g% is a power whose half tone is 50 - g. 20% is v^1.737.
- **Lab:** the hue of Hue/Saturation is a place on the square max(|a|, |b|). Colorize stands 40 degrees further on, and its
  saturation is the larger of a and b. Photo Filter goes through XYZ and keeps L. Invert turns a and b round their neutral value.
- **CMYK:** Hue/Saturation and Color Balance work on the plain opposites of the inks. Colorize leaves only black at full black, and the
  other inks fade over the last quarter. Selective Color stops at 0 and 100% for each family on its own.
- **32 bits:** stored light, not cut off at white. Channel Mixer in steps of 1/1024, its constant times 255/512. Photo Filter in XYZ of
  D65 with the filter's color in D50.
- **Bevels:** a height field from two box means of the size; outer, inner, emboss and pillow differ in where it begins. Chisel Soft
  has a step at the edge. Emboss and Pillow rise over the size and 2 pixels. Stroke Emboss is an outer bevel, an emboss or an inner bevel
  by where the stroke lies.
- **Satin:** both blurred copies go through the contour, then the difference is taken, moved by whole pixels; Invert comes last.
- **Anti-aliased** beside a contour: the field is read a third of a pixel to the right and down.
- **Glows:** the gradient runs from the edge outwards and is opaque from the square of the range. Center turns it round after the contour.
- **Effects under Fill:** in the eight modes that Fill weakens, an effect's opacity weakens its color instead of its cover.
- **Transparency Shapes Layer** off: the layer's own transparency acts like Fill in those modes.
