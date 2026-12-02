import { compileEngine, createPageEngine } from "./engine.js";

const pages = fetch(new URL("./mihiraki.wasm", import.meta.url))
  .then((response) => {
    if (!response.ok) throw new Error(`Could not load the converter (${response.status}).`);
    return compileEngine(response);
  })
  .then(createPageEngine);

self.onmessage = async ({ data: { call, name, bytes, options } }) => {
  try {
    const result = await (await pages).process(name, bytes, options);
    self.postMessage({ call, result }, result ? [result.bytes.buffer] : []);
  } catch (error) {
    self.postMessage({ call, error: error.message || String(error) });
  }
};
