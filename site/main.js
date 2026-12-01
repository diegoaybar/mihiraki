"use strict";

const reduceMotion = matchMedia("(prefers-reduced-motion: reduce)").matches;
(function linkRepository() {
  const host = location.hostname;
  if (!host.endsWith(".github.io")) return;
  const owner = host.slice(0, -".github.io".length);
  const repo = location.pathname.split("/").filter(Boolean)[0] || `${owner}.github.io`;
  const base = `https://github.com/${owner}/${repo}`;
  document.querySelectorAll("[data-repo]").forEach((a) => (a.href = base));
  document.querySelectorAll("[data-issues]").forEach((a) => (a.href = `${base}/issues`));
  document.querySelectorAll("[data-release]").forEach((a) => (a.href = `${base}/releases/latest`));
  document.querySelectorAll("[data-download]").forEach((a) => (a.href = `${base}/releases/latest/download/Mihiraki-macos.dmg`));
  document.querySelectorAll("[data-install]").forEach((code) => {
    code.textContent = `cargo install --git ${base} mihiraki`;
  });
})();
document.querySelectorAll(".copy").forEach((button) => {
  button.addEventListener("click", async () => {
    const code = button.parentElement.querySelector("code");
    try {
      await navigator.clipboard.writeText(code.textContent.trim());
      button.textContent = "Copied";
    } catch {
      button.textContent = "Select and copy";
    }
    setTimeout(() => (button.textContent = "Copy"), 1600);
  });
});
(function pairing() {
  const section = document.querySelector("[data-pairing]");
  if (!section) return;
  const list = section.querySelector("[data-views]");
  const status = section.querySelector("[data-status]");
  const buttons = section.querySelectorAll("[data-mode]");

  const sources = {
    1: "page-40",
    2: "page-41",
    3: "page-42",
    4: "page-43",
    5: "spread",
    6: "spread",
    7: "page-47",
  };
  const layouts = {
    plain: {
      views: [[null, 1], [2, 3], [4, 5], [6, 7]],
      text: "Straight from the file: page 5 lands in view 3 and page 6 in view 4, so the spread is cut in half.",
    },
    mihiraki: {
      views: [[null, 1], ["blank", 2], [3, 4], [5, 6], [7, null]],
      text: "With Mihiraki: one blank page after page 1 moves every later page by one, and pages 5 and 6 open together in view 4.",
    },
  };

  const pages = new Map();
  const page = (id) => {
    if (pages.has(id)) return pages.get(id);
    const element = document.createElement("div");
    element.setAttribute("aria-hidden", "true");
    if (id === "blank") {
      element.className = "page blank";
      element.innerHTML = "<span>Blank page<br>added</span>";
    } else {
      const half = id === 5 ? " half right" : id === 6 ? " half left" : "";
      element.className = `page${half}`;
      element.innerHTML = `<img src="assets/blackjack/${sources[id]}.jpg" alt="" loading="lazy"><b>${id}</b>`;
    }
    pages.set(id, element);
    return element;
  };

  const describe = (view) => {
    const numbers = view.filter((id) => id !== null).map((id) => (id === "blank" ? "a blank page" : `page ${id}`));
    return numbers.join(" and ");
  };

  let mode = null;

  function render(next) {
    if (next === mode) return;
    const first = new Map([...pages].map(([id, element]) => [id, element.getBoundingClientRect()]));
    mode = next;
    const views = layouts[mode].views;
    list.replaceChildren(
      ...views.map((view, index) => {
        const item = document.createElement("li");
        const spread = view.includes(5) || view.includes(6);
        const whole = view.includes(5) && view.includes(6);
        item.className = "view" + (whole ? " whole" : spread ? " broken" : "");
        const book = document.createElement("div");
        book.className = "view-book";
        for (const id of view) {
          const slot = document.createElement("div");
          slot.className = "slot";
          if (id !== null) slot.appendChild(page(id));
          book.appendChild(slot);
        }
        const note = whole ? "Spread opens whole" : spread ? "Spread cut in half" : "";
        item.innerHTML = `<span class="visually-hidden">View ${index + 1}: ${describe(view)}. ${note}</span>`;
        item.appendChild(book);
        const caption = document.createElement("p");
        caption.setAttribute("aria-hidden", "true");
        caption.innerHTML = `View ${index + 1}${note ? `<em>${note}</em>` : ""}`;
        item.appendChild(caption);
        return item;
      }),
    );
    status.textContent = layouts[mode].text;
    buttons.forEach((button) => button.setAttribute("aria-pressed", String(button.dataset.mode === mode)));
    if (reduceMotion) return;
    for (const [id, element] of pages) {
      if (!element.isConnected) continue;
      const before = first.get(id);
      const after = element.getBoundingClientRect();
      if (!before || before.width === 0) {
        element.animate([{ opacity: 0, transform: "scale(0.9)" }, { opacity: 1, transform: "none" }], {
          duration: 500,
          delay: 250,
          easing: "cubic-bezier(0.16, 1, 0.3, 1)",
          fill: "backwards",
        });
        continue;
      }
      const dx = before.left - after.left;
      const dy = before.top - after.top;
      if (Math.abs(dx) < 1 && Math.abs(dy) < 1) continue;
      element.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: "none" }], {
        duration: 700,
        easing: "cubic-bezier(0.16, 1, 0.3, 1)",
      });
    }
  }

  buttons.forEach((button) => button.addEventListener("click", () => render(button.dataset.mode)));
  render("plain");
})();
(function shrinkBars() {
  if (reduceMotion || !("IntersectionObserver" in window)) return;
  document.querySelectorAll("[data-chart]").forEach((chart) => {
    chart.setAttribute("data-waiting", "");
    const observer = new IntersectionObserver(
      (entries) => {
        if (entries.some((entry) => entry.isIntersecting)) {
          requestAnimationFrame(() => chart.removeAttribute("data-waiting"));
          observer.disconnect();
        }
      },
      { threshold: 0.5 },
    );
    observer.observe(chart);
  });
})();
document.querySelectorAll("[data-compare]").forEach((view) => {
  const range = view.querySelector("[data-compare-range]");
  const update = () => view.style.setProperty("--split", `${range.value}%`);
  range.addEventListener("input", update);
  update();
});
