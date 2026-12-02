import { closeSync, fstatSync, openSync, readFileSync, readSync, writeFileSync } from "node:fs";
import { basename } from "node:path";
import { compileEngine, createBook, createPageEngine } from "../../site/convert/engine.js";

const [wasmPath, inputPath, outputPath, options = "size=70"] = process.argv.slice(2);
const module = await compileEngine(readFileSync(wasmPath));
const descriptor = openSync(inputPath, "r");
const started = performance.now();
const book = await createBook(module, (offset, length) => {
  const buffer = Buffer.alloc(length);
  return buffer.subarray(0, readSync(descriptor, buffer, 0, length, offset));
});
const pages = await createPageEngine(module);
const settings = options.replaceAll(",", "\n");
const total = book.open(basename(inputPath), fstatSync(descriptor).size, settings);
const order = Array.from({ length: total }, (_, index) => index).reverse();
for (const index of order) {
  const { name, bytes } = book.read(index);
  const page = await pages.process(name, bytes, settings);
  book.add(index, bytes.byteLength, page);
}
const { epub, summary } = book.finish();
closeSync(descriptor);
writeFileSync(outputPath, epub);
const seconds = ((performance.now() - started) / 1000).toFixed(1);
console.log(JSON.stringify({ ...summary, seconds }));
if (summary.broken_spreads !== 0 || summary.misplaced_pairs !== 0) process.exit(1);
