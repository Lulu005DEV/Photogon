// Lists the layers ag-psd finds in a PSD, and writes its flattened picture.
// node read.js FOLDER_WITH_node_modules FILE.psd OUT.raw
const fs = require("fs");
const path = require("path");
const [from, file, out] = process.argv.slice(2);
const { readPsd, initializeCanvas } = require(path.join(from, "node_modules/ag-psd"));
const none = () => { throw new Error("no canvas here"); };
initializeCanvas(none, (width, height) => ({ width, height, data: new Uint8ClampedArray(width * height * 4) }));
const psd = readPsd(fs.readFileSync(file), { useImageData: true, logMissingFeatures: false });
const lines = [];
const kind = (l) =>
  l.children ? "group" : l.text ? "type" : l.placedLayer ? "smart" : l.adjustment ? "adjustment"
  : l.vectorFill && l.vectorMask ? "shape" : l.vectorFill ? "fill" : "pixels";
const go = (all, deep) => {
  for (const l of all || []) {
    const text = l.text ? l.text.text.replace(/[\r\n\u0003]/g, "\\n") : "";
    const seen = [deep, kind(l), l.hidden ? 0 : 1, l.clipping ? 1 : 0, l.opacity.toFixed(2), l.name, text];
    const styles = Object.keys(l.effects || {}).filter((k) => k !== "disabled" && k !== "scale");
    lines.push(seen.concat([styles.join(","), l.blendMode]).join("\t"));
    go(l.children, deep + 1);
  }
};
go(psd.children, 0);
console.log(lines.join("\n"));
if (psd.imageData) fs.writeFileSync(out, Buffer.from(psd.imageData.data.buffer));
