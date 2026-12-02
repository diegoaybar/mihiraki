import { compileEngine, runEngine } from "./engine.js";

const engine = fetch(new URL("./mihiraki.wasm", import.meta.url)).then((response) => {
  if (!response.ok) throw new Error(`Could not load the converter (${response.status}).`);
  return compileEngine(response);
});

self.onmessage = async ({ data: { id, file, options } }) => {
  const reader = new FileReaderSync();
  const started = performance.now();
  try {
    const result = await runEngine(await engine, {
      name: file.name,
      size: file.size,
      options,
      readInput: (offset, length) => new Uint8Array(reader.readAsArrayBuffer(file.slice(offset, offset + length))),
      progress: (done, total) => self.postMessage({ id, type: "progress", done, total }),
    });
    const seconds = (performance.now() - started) / 1000;
    self.postMessage({ id, type: "done", epub: result.epub.buffer, summary: result.summary, seconds }, [result.epub.buffer]);
  } catch (error) {
    self.postMessage({ id, type: "error", message: error.message || String(error) });
  }
};
