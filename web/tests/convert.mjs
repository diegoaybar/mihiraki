import { closeSync, fstatSync, openSync, readFileSync, readSync, writeFileSync } from "node:fs";
import { basename } from "node:path";
import { compileEngine, runEngine } from "../../site/convert/engine.js";

const [wasmPath, inputPath, outputPath, options = "size=70"] = process.argv.slice(2);
const module = await compileEngine(readFileSync(wasmPath));
const descriptor = openSync(inputPath, "r");
let reads = 0;
const started = performance.now();
const result = await runEngine(module, {
  name: basename(inputPath),
  size: fstatSync(descriptor).size,
  options: options.replaceAll(",", "\n"),
  readInput(offset, length) {
    reads += 1;
    const buffer = Buffer.alloc(length);
    return buffer.subarray(0, readSync(descriptor, buffer, 0, length, offset));
  },
  progress() {},
});
closeSync(descriptor);
writeFileSync(outputPath, result.epub);
const seconds = ((performance.now() - started) / 1000).toFixed(1);
console.log(JSON.stringify({ ...result.summary, seconds, reads }));
if (result.summary.broken_spreads !== 0 || result.summary.misplaced_pairs !== 0) process.exit(1);
