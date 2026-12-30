# What Photogon owes to other projects

The libraries Photogon is built with are listed in `Cargo.toml`, each with its
own license. This page names what was learned or taken from elsewhere.

## PhotoCraft

All of this was written anew for Photogon, from that project's descriptions and
numbers, and checked against files saved by Photoshop.

Copyright (c) 2026 ArtCraft Team and the PhotoCraft contributors, MIT License
or Apache License 2.0 (https://github.com/storytold/photocraft).

- The control points of the fifteen warp shapes (`crates/core/src/text/bend.rs`)
  are the ones PhotoCraft measured on Photoshop 27.11.
- The tables and curves of Shadows/Highlights
  (`crates/core/src/filter/fx/shadows_math.rs`), and the way it judges the
  surroundings of a pixel, are PhotoCraft's measurements of Photoshop 25.4.
- The rules of Color Balance, Vibrance and Photo Filter
  (`crates/core/src/adjust/balance.rs`, `vibrance.rs`, `mixers.rs`) are the
  ones PhotoCraft found and fitted.
- Hue/Saturation in Lab going round a square
  (`crates/core/src/space/adjust_lab.rs`), and the steps of saturation and of
  the Channel Mixer at 32 bits (`space/adjust_light.rs`).
- Layer styles (`crates/core/src/composite/style/`): the two averages that make
  a shadow, a glow and a smooth bevel soft, how high and how long the slopes of
  an inner and an outer bevel are, what Range does to a bevel's contour, the
  third of a pixel that Anti-aliased moves a contour by, and which way the
  colors of a glow run. (The slopes of Emboss and Pillow Emboss, Stroke Emboss
  with a centered stroke, and what a contour does to Satin were read from
  Photoshop's own files for Photogon.)

The MIT License:

> Permission is hereby granted, free of charge, to any person obtaining a copy
> of this software and associated documentation files (the "Software"), to deal
> in the Software without restriction, including without limitation the rights
> to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
> copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
> 
> The above copyright notice and this permission notice shall be included in all
> copies or substantial portions of the Software.
> 
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
> IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
> FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
> AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
> LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
> OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
> SOFTWARE.
