import { compileEngine, createBook } from "./engine.js";

const engine = fetch(new URL("./mihiraki.wasm", import.meta.url)).then((response) => {
  if (!response.ok) throw new Error(`Could not load the converter (${response.status}).`);
  return compileEngine(response);
});
let book;

self.onmessage = async ({ data: { call, type, file, options, index, inputBytes, page } }) => {
  try {
    if (type === "open") {
      const reader = new FileReaderSync();
      book = await createBook(await engine, (offset, length) => new Uint8Array(reader.readAsArrayBuffer(file.slice(offset, offset + length))));
      self.postMessage({ call, result: book.open(file.name, file.size, options) });
    } else if (type === "read") {
      const result = book.read(index);
      self.postMessage({ call, result }, [result.bytes.buffer]);
    } else if (type === "add") {
      book.add(index, inputBytes, page);
      self.postMessage({ call, result: index });
    } else if (type === "finish") {
      const result = book.finish();
      book = undefined;
      self.postMessage({ call, result }, [result.epub.buffer]);
    }
  } catch (error) {
    self.postMessage({ call, error: error.message || String(error) });
  }
};
