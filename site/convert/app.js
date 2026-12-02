const queue = document.querySelector("[data-queue]");
const dropzone = document.querySelector("[data-dropzone]");
const input = document.querySelector("#files");
const form = document.querySelector(".converter-options");
const accepted = /\.(cbz|zip|pdf)$/i;

const supported = typeof WebAssembly === "object" && typeof Worker === "function" && typeof BigInt === "function";
if (!supported) {
  document.querySelector("[data-unsupported]").hidden = false;
  dropzone.setAttribute("aria-disabled", "true");
  input.disabled = true;
}

const pageWorkerCount = Math.max(1, Math.min(6, (navigator.hardwareConcurrency || 2) - 1));
const waiting = [];
let busy = false;

function megabytes(bytes) {
  const value = bytes / (1024 * 1024);
  return value >= 100 ? `${value.toFixed(0)} MB` : `${value.toFixed(1)} MB`;
}

function element(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

function options() {
  const values = new FormData(form);
  return ["size", "compression", "direction"].map((key) => `${key}=${values.get(key)}`).join("\n");
}

function connect(url) {
  const worker = new Worker(new URL(url, import.meta.url), { type: "module" });
  const pending = new Map();
  let nextCall = 1;
  const rejectAll = (message) => {
    for (const { reject } of pending.values()) reject(new Error(message));
    pending.clear();
  };
  worker.onmessage = ({ data }) => {
    const call = pending.get(data.call);
    pending.delete(data.call);
    if (data.error) call.reject(new Error(data.error));
    else call.resolve(data.result);
  };
  worker.onerror = (event) => {
    event.preventDefault();
    rejectAll("The converter stopped unexpectedly. The file may be too large for this device.");
  };
  return {
    request(message, transfer = []) {
      const call = nextCall++;
      return new Promise((resolve, reject) => {
        pending.set(call, { resolve, reject });
        worker.postMessage({ ...message, call }, transfer);
      });
    },
    close() {
      rejectAll("Stopped.");
      worker.terminate();
    },
  };
}

let pagePool;
function pool() {
  if (pagePool) return pagePool;
  const idle = Array.from({ length: pageWorkerCount }, () => connect("./page-worker.js"));
  const backlog = [];
  const release = (worker) => {
    const next = backlog.shift();
    if (next) next(worker);
    else idle.push(worker);
  };
  pagePool = {
    async process(name, bytes, settings) {
      const worker = idle.pop() ?? (await new Promise((resolve) => backlog.push(resolve)));
      try {
        return await worker.request({ name, bytes, options: settings }, [bytes.buffer]);
      } finally {
        release(worker);
      }
    },
  };
  return pagePool;
}

async function convert(job) {
  const book = connect("./book-worker.js");
  const pages = pool();
  const started = performance.now();
  try {
    const total = await book.request({ type: "open", file: job.file, options: job.options });
    job.bar.max = total;
    let added = 0;
    let next = 0;
    const window = pageWorkerCount * 2;
    const convertPage = async (index) => {
      const { name, bytes } = await book.request({ type: "read", index });
      const inputBytes = bytes.byteLength;
      const page = await pages.process(name, bytes, job.options);
      await book.request({ type: "add", index, inputBytes, page }, page ? [page.bytes.buffer] : []);
      added += 1;
      job.bar.value = added;
      job.status.textContent = `Page ${added} of ${total}`;
    };
    const lane = async () => {
      while (next < total) await convertPage(next++);
    };
    await Promise.all(Array.from({ length: Math.min(window, total) }, lane));
    job.status.textContent = "Checking the book…";
    const result = await book.request({ type: "finish" });
    finish(job, result, (performance.now() - started) / 1000);
  } finally {
    book.close();
  }
}

function finish(job, { epub, summary }, seconds) {
  job.item.classList.remove("working");
  job.item.classList.add("done");
  job.bar.remove();
  const saved = 1 - summary.output_bytes / job.file.size;
  const link = element("a", "button primary", "Download EPUB");
  link.href = URL.createObjectURL(new Blob([epub], { type: "application/epub+zip" }));
  link.download = `${summary.title}.epub`;
  const checked = summary.broken_spreads === 0 ? "every spread opens whole" : `${summary.broken_spreads} spreads split`;
  const change = saved >= 0 ? `${Math.round(saved * 100)}% less` : `${Math.round(-saved * 100)}% larger`;
  job.status.textContent = `${summary.pages} pages · ${megabytes(job.file.size)} → ${megabytes(summary.output_bytes)} (${change}) · ${checked} · ${seconds.toFixed(0)} s`;
  job.actions.append(link);
  if (summary.skipped.length) {
    job.item.append(element("p", "queue-note", `${summary.skipped.length} files were not pages and were left out.`));
  }
}

function fail(job, message) {
  job.item.classList.remove("working");
  job.item.classList.add("failed");
  job.bar.remove();
  job.status.textContent = message;
}

async function drain() {
  if (busy) return;
  busy = true;
  while (waiting.length) {
    const job = waiting.shift();
    job.item.classList.add("working");
    job.status.textContent = "Reading pages…";
    try {
      await convert(job);
    } catch (error) {
      fail(job, error.message || String(error));
    }
  }
  busy = false;
}

function add(files) {
  for (const file of files) {
    const item = element("li", "queue-item");
    const heading = element("div", "queue-head");
    heading.append(element("strong", "", file.name));
    const actions = element("div", "queue-actions");
    heading.append(actions);
    const status = element("p", "queue-status", accepted.test(file.name) ? "Waiting…" : "Only CBZ, ZIP and PDF files work here.");
    const bar = element("progress", "queue-bar");
    bar.value = 0;
    item.append(heading, bar, status);
    queue.prepend(item);
    if (!accepted.test(file.name)) {
      item.classList.add("failed");
      bar.remove();
      continue;
    }
    waiting.push({ file, options: options(), item, status, bar, actions });
  }
  drain();
}

input.addEventListener("change", () => {
  add([...input.files]);
  input.value = "";
});
for (const type of ["dragenter", "dragover"]) {
  dropzone.addEventListener(type, (event) => {
    event.preventDefault();
    dropzone.classList.add("over");
  });
}
for (const type of ["dragleave", "drop"]) {
  dropzone.addEventListener(type, () => dropzone.classList.remove("over"));
}
dropzone.addEventListener("drop", (event) => {
  event.preventDefault();
  if (supported) add([...event.dataTransfer.files]);
});
