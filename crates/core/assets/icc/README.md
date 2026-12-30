# Colour profiles shipped with Photogon

Both files are used exactly as they were received. Neither is Adobe's.

| File | What it is | Licence |
| --- | --- | --- |
| `sRGB.icc` | sRGB IEC61966-2.1, equivalent to the 1998 HP profile, made by Graeme W. Gill (Argyll CMS). | Public domain, as the profile itself says ("Released into the public domain. No Warranty"). |
| `FOGRA39L_coated.icc` | A CMYK press profile for sheetfed offset on coated paper (FOGRA39L, close to US GRACoL 2006). Built by ArgyllCMS from the openly published FOGRA39 characterisation data. Full tables in both directions (A2B and B2A) and a gamut table. | The profile's copyright tag reads "This profile is free of known copyright restrictions". It is distributed in the TeX Live `colorprofiles` package (Debian `texlive-base`). |

Both were copied from the build machine's TeX Live data
(`texmf-dist/tex/generic/colorprofiles/`). The tags were read with LittleCMS
through Pillow to confirm the wording above.

A smaller CC0 CMYK profile ("CGATS001Compat-v2-micro") was tried first and
dropped: it only has CMYK-to-colour tables, so it cannot turn RGB into inks.

Photogon's CMYK mode is **basic**. Its output has not been compared with a press
proof or with Photoshop. Photogon can load any other `.icc` file the user has for
their own press condition.
