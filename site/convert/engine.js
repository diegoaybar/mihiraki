const SUCCESS = 0;
const BAD_DESCRIPTOR = 8;
const NOT_SUPPORTED = 52;
const NOT_AN_IMAGE = 2;

export async function compileEngine(source) {
  if (source instanceof Response) {
    if (WebAssembly.compileStreaming && source.headers.get("content-type") === "application/wasm") {
      return WebAssembly.compileStreaming(source);
    }
    return WebAssembly.compile(await source.arrayBuffer());
  }
  return WebAssembly.compile(source);
}

async function instantiate(module, readInput) {
  const state = { memory: null, errorOutput: "", reply: null, failure: null };
  const bytes = (pointer, length) => new Uint8Array(state.memory.buffer, pointer, length);
  const view = () => new DataView(state.memory.buffer);
  const text = (pointer, length) => new TextDecoder().decode(bytes(pointer, length));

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
        if (descriptor === 2) state.errorOutput = (state.errorOutput + text(pointer, length)).slice(-4000);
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
      throw new Error(`The converter stopped (code ${code}).`);
    },
  };

  const imports = {
    mihiraki: {
      read_input(offset, pointer, length) {
        const chunk = readInput(Number(offset), length);
        bytes(pointer, chunk.length).set(chunk);
        return chunk.length;
      },
      page_read(name, nameLength, data, dataLength) {
        state.reply = { name: text(name, nameLength), bytes: bytes(data, dataLength).slice() };
      },
      page_processed(data, dataLength, note, noteLength) {
        state.reply = { bytes: bytes(data, dataLength).slice(), note: text(note, noteLength) };
      },
      finished(epub, epubLength, summary, summaryLength) {
        state.reply = { epub: bytes(epub, epubLength).slice(), summary: JSON.parse(text(summary, summaryLength)) };
      },
      failed(message, length) {
        state.failure = text(message, length);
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
  state.memory = instance.exports.memory;
  instance.exports._initialize?.();
  const exports = instance.exports;

  const pass = (data) => {
    const encoded = typeof data === "string" ? new TextEncoder().encode(data) : data;
    const pointer = exports.mihiraki_alloc(encoded.length);
    bytes(pointer, encoded.length).set(encoded);
    return [pointer, encoded.length];
  };

  const call = (name, ...args) => {
    state.reply = null;
    state.failure = null;
    let status;
    try {
      status = exports[name](...args);
    } catch (error) {
      const panic = state.errorOutput.split("\n").find((line) => line.includes("panicked"));
      throw new Error(panic ? panic.replace(/^.*panicked at [^:]+:\d+:\d+:\s*/, "") : error.message);
    }
    if (state.failure !== null) throw new Error(state.failure);
    return { status, reply: state.reply };
  };

  return { pass, call };
}

export async function createBook(module, readInput) {
  const engine = await instantiate(module, readInput);
  return {
    open(name, size, options) {
      const { status } = engine.call("mihiraki_book_open", ...engine.pass(name), BigInt(size), ...engine.pass(options));
      return status;
    },
    read(index) {
      return engine.call("mihiraki_book_read", index).reply;
    },
    add(index, inputBytes, page) {
      const bytes = engine.pass(page ? page.bytes : new Uint8Array(0));
      const note = engine.pass(page?.note ?? "");
      engine.call("mihiraki_book_add", index, BigInt(inputBytes), ...bytes, ...note, page ? 1 : 0);
    },
    finish() {
      return engine.call("mihiraki_book_finish").reply;
    },
  };
}

export async function createPageEngine(module) {
  let engine = await instantiate(module, () => new Uint8Array(0));
  return {
    async process(name, bytes, options) {
      try {
        const { status, reply } = engine.call("mihiraki_page_process", ...engine.pass(name), ...engine.pass(bytes), ...engine.pass(options));
        return status === NOT_AN_IMAGE ? null : reply;
      } catch (error) {
        engine = await instantiate(module, () => new Uint8Array(0));
        throw error;
      }
    },
  };
}
