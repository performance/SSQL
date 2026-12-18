/**
 * The site's appearance: colour theme, light or dark, font and text size.
 * Shared by the home page and the quick reference, so a reader's choice
 * follows them from one page to the other.
 *
 * Loaded in <head> without `defer`: the saved choice is applied before the
 * page is drawn, and the header's controls are wired once it has loaded.
 * A page reads the same without this script; only the appearance changes.
 */
try {
  const savedScheme = localStorage.getItem("color-scheme") ?? "light dark";
  document.querySelector('meta[name="color-scheme"]').content = savedScheme;
  document.documentElement.dataset.theme = localStorage.getItem("ssql-theme") ?? "sphatika";
  document.documentElement.dataset.font = localStorage.getItem("ssql-font") ?? "sans";
  document.documentElement.style.setProperty("--ui-scale", `${localStorage.getItem("ssql-scale") ?? "105"}%`);
} catch (e) {}

function setupThemeToggle() {
  // Conditionally load Invoker Commands & Popover polyfills if native support is missing
  if (typeof HTMLButtonElement !== "undefined" && !("commandForElement" in HTMLButtonElement.prototype)) {
    import("https://esm.run/invokers-polyfill@1.0.4").catch(() => {});
  }
  if (typeof HTMLElement !== "undefined" && !("popover" in HTMLElement.prototype)) {
    import("https://unpkg.com/@oddbird/popover-polyfill@0.7.3/dist/popover.min.js").catch(() => {});
  }

  const root = document.documentElement;
  const meta = document.querySelector('meta[name="color-scheme"]');
  const themeBtn = document.getElementById("theme-toggle");
  const scaleBadge = document.getElementById("font-scale-badge");
  const appearanceBtn = document.getElementById("btn-appearance");
  const appearancePopover = document.getElementById("appearance-popover");

  // Fallback click handler for browsers where commandfor="appearance-popover" is not native yet
  if (appearanceBtn && appearancePopover && !("commandForElement" in HTMLButtonElement.prototype)) {
    appearanceBtn.addEventListener("click", () => {
      if (typeof appearancePopover.togglePopover === "function") {
        appearancePopover.togglePopover();
      }
    });
  }

  const THEME_SCHEMES = {
    bhojpatra: "light",
    sphatika: "light",
    tamrapatta: "light",
    nisha: "dark",
    tamala: "dark",
  };

  function applyScale(scaleNum) {
    const clamped = Math.max(85, Math.min(155, Math.round(scaleNum)));
    root.style.setProperty("--ui-scale", `${clamped}%`);
    if (scaleBadge) scaleBadge.textContent = `${clamped}%`;
    document.querySelectorAll(".scale-preset-btn").forEach((b) => {
      b.classList.toggle("active", Number(b.dataset.scale) === clamped);
    });
    try {
      localStorage.setItem("ssql-scale", String(clamped));
    } catch (_) {}
  }

  function applyTheme(themeId) {
    const scheme = THEME_SCHEMES[themeId] || "light";
    root.dataset.theme = themeId;
    if (meta) meta.content = scheme;
    document.querySelectorAll(".theme-swatch-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.themeChoice === themeId);
    });
    try {
      localStorage.setItem("ssql-theme", themeId);
      localStorage.setItem("color-scheme", scheme);
      if (scheme === "light") localStorage.setItem("ssql-last-light", themeId);
      if (scheme === "dark") localStorage.setItem("ssql-last-dark", themeId);
    } catch (_) {}
  }

  function applyFont(fontId) {
    root.dataset.font = fontId;
    document.querySelectorAll(".font-choice-btn").forEach((b) => {
      b.classList.toggle("active", b.dataset.fontChoice === fontId);
    });
    try {
      localStorage.setItem("ssql-font", fontId);
    } catch (_) {}
  }

  // Hydrate initial active states
  const currentScale = Number(localStorage.getItem("ssql-scale") || 105);
  const currentTheme = localStorage.getItem("ssql-theme") || "sphatika";
  const currentFont = localStorage.getItem("ssql-font") || "sans";
  applyScale(currentScale);
  document.querySelectorAll(".theme-swatch-btn").forEach((b) => {
    b.classList.toggle("active", b.dataset.themeChoice === currentTheme);
  });
  document.querySelectorAll(".font-choice-btn").forEach((b) => {
    b.classList.toggle("active", b.dataset.fontChoice === currentFont);
  });

  // Wire up font size buttons to step through all preset scale levels
  const presetScales = Array.from(document.querySelectorAll(".scale-preset-btn"))
    .map((b) => Number(b.dataset.scale))
    .filter((n) => !Number.isNaN(n));
  const SCALE_STEPS = Array.from(new Set([85, 90, ...presetScales, 155])).sort(
    (a, b) => a - b
  );
  document.getElementById("btn-font-dec")?.addEventListener("click", () => {
    const cur = Math.round(parseFloat(root.style.getPropertyValue("--ui-scale")) || 105);
    const prevSteps = SCALE_STEPS.filter((s) => s < cur);
    const nextVal = prevSteps.length > 0 ? prevSteps[prevSteps.length - 1] : SCALE_STEPS[0];
    applyScale(nextVal);
  });
  document.getElementById("btn-font-inc")?.addEventListener("click", () => {
    const cur = Math.round(parseFloat(root.style.getPropertyValue("--ui-scale")) || 105);
    const nextSteps = SCALE_STEPS.filter((s) => s > cur);
    const nextVal =
      nextSteps.length > 0 ? nextSteps[0] : SCALE_STEPS[SCALE_STEPS.length - 1];
    applyScale(nextVal);
  });
  document.getElementById("btn-font-reset")?.addEventListener("click", () => {
    applyScale(105);
  });
  document.getElementById("btn-font-reset-inline")?.addEventListener("click", () => {
    applyScale(105);
  });
  document.querySelectorAll(".scale-preset-btn").forEach((btn) => {
    btn.addEventListener("click", () => applyScale(Number(btn.dataset.scale)));
  });

  // Wire up theme swatches
  document.querySelectorAll(".theme-swatch-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      if (btn.dataset.themeChoice) applyTheme(btn.dataset.themeChoice);
    });
  });

  // Wire up font pairings
  document.querySelectorAll(".font-choice-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      if (btn.dataset.fontChoice) applyFont(btn.dataset.fontChoice);
    });
  });

  // Quick 1-click light/dark toggle button
  if (themeBtn && meta) {
    themeBtn.addEventListener("click", () => {
      const isCurrentlyDark =
        meta.content === "dark" ||
        (meta.content === "light dark" &&
          window.matchMedia("(prefers-color-scheme: dark)").matches);
      if (isCurrentlyDark) {
        const nextLight = localStorage.getItem("ssql-last-light") || "sphatika";
        applyTheme(nextLight);
      } else {
        const nextDark = localStorage.getItem("ssql-last-dark") || "nisha";
        applyTheme(nextDark);
      }
    });
  }
}

/**
 * Where the reader is. The header stays at the top of the window; as the
 * page scrolls, the link to the part being read is marked (`aria-current`),
 * in the header on the home page and in the contents list on the quick
 * reference. A part is being read once its top has passed just under the
 * header; above the first linked part (the introduction) no link is marked.
 * One rule for every browser.
 */
function setupLocation() {
  const header = document.querySelector(".site-header");
  const spies = [
    { links: '.site-nav a[href^="#"]', parts: "main > section" },
    { links: 'nav.contents a[href^="#"]', parts: ".ref-main h2[id]" },
  ]
    .map(({ links, parts }) => {
      const anchors = [...document.querySelectorAll(links)];
      const targets = [...document.querySelectorAll(parts)];
      const byId = new Map(anchors.map((a) => [a.getAttribute("href").slice(1), a]));
      return { anchors, targets, byId };
    })
    .filter((s) => s.anchors.length && s.targets.length);

  // Brings the marked link into view inside its own list (the header's row
  // scrolls sideways on a narrow screen, the contents list up and down)
  // without moving the page.
  const reveal = (link) => {
    const box = link.closest(".site-nav, nav.contents");
    if (!box) return;
    const l = link.getBoundingClientRect();
    const b = box.getBoundingClientRect();
    if (box.scrollWidth > box.clientWidth && (l.left < b.left || l.right > b.right)) {
      box.scrollLeft += l.left - b.left - (b.width - l.width) / 2;
    }
    if (box.scrollHeight > box.clientHeight && (l.top < b.top || l.bottom > b.bottom)) {
      box.scrollTop += l.top - b.top - (b.height - l.height) / 2;
    }
  };

  let pending = false;
  const update = () => {
    pending = false;
    const line = (header ? header.getBoundingClientRect().bottom : 0) + 24;
    const atEnd = window.innerHeight + window.scrollY >= document.documentElement.scrollHeight - 2;
    header?.classList.toggle("is-scrolled", window.scrollY > 4);
    for (const { anchors, targets, byId } of spies) {
      let current = null;
      for (const t of targets) {
        if (t.getBoundingClientRect().top <= line) current = t;
      }
      if (atEnd) current = targets[targets.length - 1];
      const link = current && current.id ? byId.get(current.id) : null;
      for (const a of anchors) {
        if (a === link) a.setAttribute("aria-current", "true");
        else a.removeAttribute("aria-current");
      }
      if (link) reveal(link);
    }
  };
  const schedule = () => {
    if (!pending) {
      pending = true;
      requestAnimationFrame(update);
    }
  };
  window.addEventListener("scroll", schedule, { passive: true });
  window.addEventListener("resize", schedule, { passive: true });
  window.addEventListener("hashchange", schedule);
  update();
}

function setupPage() {
  setupThemeToggle();
  setupLocation();
}

if (document.readyState === "loading") {
  document.addEventListener("DOMContentLoaded", setupPage);
} else {
  setupPage();
}
