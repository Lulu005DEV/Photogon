# The files Photogon is measured against

They are not part of Photogon and never shipped. `scripts/references.sh` fetches each collection at the version below into
`../references` (or `$PHOTOGON_REFERENCES`); `scripts/compare.sh` measures. Only files that Photoshop itself wrote, with
layers and with its flattened picture, count. The program checks that by itself (resource 1057 of each file).

| Collection | From | Version | Fetched | Licence | Counted |
| --- | --- | --- | --- | --- | --- |
| PhotoCraft Corpus | https://github.com/storytold/photocraft-corpus | c08e9b5af6d2 (26 Nov 2026) | 28 Dec 2026 | MIT or Apache 2.0 | 262 PSDs: 258 from Photoshop 2026 (27.10), 4 from 2025 |
| psd-tools test files | https://github.com/psd-tools/psd-tools | 5a57810a5df6 (23 Dec 2026) | 28 Dec 2026 | MIT | 616 PSDs, 432 of the collection from Photoshop 2026 and 2027, the others from CS3 to 2023 |
| ag-psd test files | https://github.com/Agamnentzar/ag-psd | 2fb6ea811587 (17 Dec 2026) | 28 Dec 2026 | MIT | 75 PSDs from Photoshop CS6 to 2026 |
| Source Serif, the one free font in their type | https://github.com/adobe-fonts/source-serif | 3.001R | 28 Dec 2026 | SIL Open Font License 1.1 | 6 type files |

Left out: files other programs wrote (36; ag-psd's `expected.psd` files carry Photoshop's name but ag-psd wrote them), files
saved without "Maximize Compatibility" (51), files without layers (22).

Read, not taken from:
- Adobe Photoshop File Formats Specification, https://www.adobe.com/devnet-apps/photoshop/fileformatashtml/
- Photoshop's help pages, https://helpx.adobe.com/photoshop/
- PhotoCraft's notes and source, https://github.com/storytold/photocraft (35f37c055ad4), MIT or Apache 2.0
- For Phase 13: Adobe Spectrum design tokens 15.9.1 (npm `@adobe/spectrum-tokens`) and
  https://github.com/AdobeDocs/uxp-photoshop, both Apache 2.0

What they do not cover, and what is known about it: `RESEARCH.md`.
