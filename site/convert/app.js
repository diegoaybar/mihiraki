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

const workerCount = Math.max(1, Math.min(3, (navigator.hardwareConcurrency || 2) - 1));
const idle = [];
const waiting = [];
const jobs = new Map();
let nextId = 1;
let started = 0;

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

function startWorker() {
  const worker = new Worker(new URL("./worker.js", import.meta.url), { type: "module" });
  worker.onmessage = ({ data }) => {
    const job = jobs.get(data.id);
    if (data.type === "progress") {
      job.bar.max = data.total;
      job.bar.value = data.done;
      job.status.textContent = `Page ${data.done} of ${data.total}`;
      return;
    }
    if (data.type === "done") finish(job, data);
    if (data.type === "error") fail(job, data.message);
    release(worker);
  };
  worker.onerror = (event) => {
    event.preventDefault();
    for (const job of jobs.values()) {
      if (job.worker === worker && !job.finished) fail(job, "The converter stopped unexpectedly. The file may be too large for this device.");
    }
    worker.terminate();
    const index = idle.indexOf(worker);
    if (index >= 0) idle.splice(index, 1);
    release(startWorker());
  };
  return worker;
}

function release(worker) {
  const job = waiting.shift();
  if (!job) {
    idle.push(worker);
    return;
  }
  run(worker, job);
}

function run(worker, job) {
  job.worker = worker;
  job.item.classList.add("working");
  job.status.textContent = "Reading pages…";
  worker.postMessage({ id: job.id, file: job.file, options: job.options });
}

function finish(job, { epub, summary, seconds }) {
  job.finished = true;
  job.item.classList.remove("working");
  job.item.classList.add("done");
  job.bar.remove();
  const saved = 1 - summary.output_bytes / job.file.size;
  const name = `${summary.title}.epub`;
  const blob = new Blob([epub], { type: "application/epub+zip" });
  const link = element("a", "button primary", "Download EPUB");
  link.href = URL.createObjectURL(blob);
  link.download = name;
  const checked = summary.broken_spreads === 0 ? "every spread opens whole" : `${summary.broken_spreads} spreads split`;
  const change = saved >= 0 ? `${Math.round(saved * 100)}% less` : `${Math.round(-saved * 100)}% larger`;
  job.status.textContent = `${summary.pages} pages · ${megabytes(job.file.size)} → ${megabytes(summary.output_bytes)} (${change}) · ${checked} · ${seconds.toFixed(0)} s`;
  job.actions.append(link);
  if (summary.skipped.length) {
    job.item.append(element("p", "queue-note", `${summary.skipped.length} files were not pages and were left out.`));
  }
}

function fail(job, message) {
  job.finished = true;
  job.item.classList.remove("working");
  job.item.classList.add("failed");
  job.bar.remove();
  job.status.textContent = message;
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
    const job = { id: nextId++, file, options: options(), item, status, bar, actions, finished: false };
    jobs.set(job.id, job);
    let worker = idle.pop();
    if (!worker && started < workerCount) {
      started += 1;
      worker = startWorker();
    }
    if (worker) run(worker, job);
    else waiting.push(job);
  }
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
