const SUCCESS = 0;
const BAD_DESCRIPTOR = 8;
const NOT_SUPPORTED = 52;

export async function compileEngine(source) {
  if (source instanceof Response) {
    if (WebAssembly.compileStreaming && source.headers.get("content-type") === "application/wasm") {
      return WebAssembly.compileStreaming(source);
    }
    return WebAssembly.compile(await source.arrayBuffer());
  }
  return WebAssembly.compile(source);
}

export async function runEngine(module, { name, size, options, readInput, progress }) {
  let memory;
  let result;
  let failure;
  const bytes = (pointer, length) => new Uint8Array(memory.buffer, pointer, length);
  const view = () => new DataView(memory.buffer);
  const text = (pointer, length) => new TextDecoder().decode(bytes(pointer, length));
  let errorOutput = "";

  const system = {
    random_get(pointer, length) {
      for (let offset = 0; offset < length; offset += 65536) {
        crypto.getRandomValues(bytes(pointer + offset, Math.min(65536, length - offset)));
      }
      return SUCCESS;
    },
    clock_time_get(clock, _precision, out) {
      const milliseconds = clock === 0 ? Date.now() : performance.now();
      view().setBigUint64(out, BigInt(Math.round(milliseconds * 1e6)), true);
      return SUCCESS;
    },
    fd_write(descriptor, vectors, count, written) {
      let total = 0;
      for (let index = 0; index < count; index += 1) {
        const pointer = view().getUint32(vectors + index * 8, true);
        const length = view().getUint32(vectors + index * 8 + 4, true);
        if (descriptor === 2) errorOutput += text(pointer, length);
        total += length;
      }
      view().setUint32(written, total, true);
      return SUCCESS;
    },
    environ_sizes_get(count, size) {
      view().setUint32(count, 0, true);
      view().setUint32(size, 0, true);
      return SUCCESS;
    },
    environ_get: () => SUCCESS,
    args_sizes_get(count, size) {
      view().setUint32(count, 0, true);
      view().setUint32(size, 0, true);
      return SUCCESS;
    },
    args_get: () => SUCCESS,
    fd_prestat_get: () => BAD_DESCRIPTOR,
    sched_yield: () => SUCCESS,
    proc_exit(code) {
      throw new Error(`The converter stopped (code ${code}). ${errorOutput}`.trim());
    },
  };

  const imports = {
    mihiraki: {
      read_input(offset, pointer, length) {
        const chunk = readInput(Number(offset), length);
        bytes(pointer, chunk.length).set(chunk);
        return chunk.length;
      },
      progress: (done, total) => progress(done, total),
      finished(epub, epubLength, summary, summaryLength) {
        result = { epub: bytes(epub, epubLength).slice(), summary: JSON.parse(text(summary, summaryLength)) };
      },
      failed(message, length) {
        failure = text(message, length);
      },
    },
    wasi_snapshot_preview1: {},
  };
  for (const entry of WebAssembly.Module.imports(module)) {
    if (entry.module === "wasi_snapshot_preview1") {
      imports.wasi_snapshot_preview1[entry.name] = system[entry.name] ?? (() => NOT_SUPPORTED);
    }
  }

  const instance = await WebAssembly.instantiate(module, imports);
  memory = instance.exports.memory;
  instance.exports._initialize?.();

  const encoder = new TextEncoder();
  const pass = (value) => {
    const encoded = encoder.encode(value);
    const pointer = instance.exports.mihiraki_alloc(encoded.length);
    bytes(pointer, encoded.length).set(encoded);
    return [pointer, encoded.length];
  };
  const [namePointer, nameLength] = pass(name);
  const [optionsPointer, optionsLength] = pass(options);
  try {
    instance.exports.mihiraki_convert(namePointer, nameLength, BigInt(size), optionsPointer, optionsLength);
  } catch (error) {
    const detail = errorOutput.trim().split("\n").find((line) => line.includes("panicked")) ?? "";
    throw new Error(`${detail || error.message}`);
  }
  if (failure !== undefined) throw new Error(failure);
  if (!result) throw new Error("The converter finished without a book.");
  return result;
}
