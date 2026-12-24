// cuqui compatibility shims.
//
// Servo does not implement every web API yet. This script is injected at
// document start and fills the gaps with small, conservative polyfills so
// more sites work. It only defines something when the native API is missing.
//
// Currently implemented:
//   - IntersectionObserver (simple viewport/element root, rootMargin, thresholds)

(() => {
  "use strict";

  // Servo uses a DissimilarOriginWindow as the global for cross-origin /
  // sandboxed (opaque-origin) frames. Property lookups for anything not on
  // the cross-origin whitelist then throw SecurityError instead of returning
  // undefined, which breaks feature probes like `window.google && ...`
  // (Google's xjs loader does exactly this). Pre-define the commonly probed
  // globals with safe defaults so those lookups succeed.
  const probeThrows = (fn) => {
    try {
      fn();
      return false;
    } catch (e) {
      return true;
    }
  };
  const safeDefine = (name, value) => {
    try {
      Object.defineProperty(window, name, {
        value,
        configurable: true,
        writable: true,
      });
    } catch (e) {}
  };

  if (probeThrows(() => void window.google)) {
    safeDefine("google", undefined);
  }
  if (probeThrows(() => void window.AsyncContext)) {
    safeDefine("AsyncContext", undefined);
  }
  for (const key of ["localStorage", "sessionStorage"]) {
    if (probeThrows(() => void window[key])) {
      safeDefine(key, undefined);
    }
  }

  // Servo has no requestIdleCallback yet; a timeout is a safe stand-in.
  if (typeof window.requestIdleCallback === "undefined") {
    window.requestIdleCallback = (callback, options) =>
      window.setTimeout(
        () =>
          callback({
            didTimeout: false,
            timeRemaining: () => 16,
          }),
        Math.min(50, (options && options.timeout) || 1),
      );
    window.cancelIdleCallback = (handle) => window.clearTimeout(handle);
  }

  if (typeof window.IntersectionObserver !== "undefined") {
    return;
  }

  const observers = new Set();
  let scheduled = false;

  function schedule() {
    if (scheduled) return;
    scheduled = true;
    window.requestAnimationFrame(() => {
      scheduled = false;
      updateAll();
    });
  }

  function parseRootMargin(margin) {
    const parts = String(margin || "0px")
      .trim()
      .split(/\s+/)
      .filter(Boolean)
      .map((value) => {
        const match = /^(-?\d*\.?\d+)(px|%)$/.exec(value);
        return match
          ? { value: parseFloat(match[1]), unit: match[2] }
          : { value: 0, unit: "px" };
      });
    while (parts.length < 4) {
      parts.push(parts[parts.length] || { value: 0, unit: "px" });
    }
    // top, right, bottom, left
    return parts.slice(0, 4);
  }

  function resolveMargin(margin, size) {
    return margin.unit === "%" ? (margin.value / 100) * size : margin.value;
  }

  function expandRect(rect, margins) {
    return {
      top: rect.top - resolveMargin(margins[0], rect.height),
      right: rect.right + resolveMargin(margins[1], rect.width),
      bottom: rect.bottom + resolveMargin(margins[2], rect.height),
      left: rect.left - resolveMargin(margins[3], rect.width),
      width: rect.width,
      height: rect.height,
    };
  }

  function intersect(first, second) {
    const top = Math.max(first.top, second.top);
    const left = Math.max(first.left, second.left);
    const bottom = Math.min(first.bottom, second.bottom);
    const right = Math.min(first.right, second.right);
    if (bottom <= top || right <= left) {
      return null;
    }
    return {
      top,
      left,
      bottom,
      right,
      width: right - left,
      height: bottom - top,
      x: left,
      y: top,
    };
  }

  function area(rect) {
    return rect ? Math.max(0, rect.width) * Math.max(0, rect.height) : 0;
  }

  class IntersectionObserverEntry {
    constructor(fields) {
      this.time = fields.time;
      this.target = fields.target;
      this.rootBounds = fields.rootBounds;
      this.boundingClientRect = fields.boundingClientRect;
      this.intersectionRect = fields.intersectionRect;
      this.isIntersecting = fields.isIntersecting;
      this.intersectionRatio = fields.intersectionRatio;
    }
  }

  class IntersectionObserver {
    constructor(callback, options = {}) {
      if (typeof callback !== "function") {
        throw new TypeError("IntersectionObserver callback must be a function");
      }
      this._callback = callback;
      this.root = options.root || null;
      this.rootMargin = options.rootMargin || "0px";

      let thresholds = options.threshold === undefined ? [0] : options.threshold;
      if (!Array.isArray(thresholds)) {
        thresholds = [thresholds];
      }
      this.thresholds = thresholds
        .map((threshold) => Math.min(1, Math.max(0, Number(threshold))))
        .sort((left, right) => left - right);
      if (this.thresholds.length === 0) {
        this.thresholds = [0];
      }

      this._targets = new Map();
      this._queued = [];
      observers.add(this);
    }

    observe(target) {
      if (!target || target.nodeType !== 1) return;
      if (!this._targets.has(target)) {
        this._targets.set(target, { ratio: -1, isIntersecting: null });
        schedule();
      }
    }

    unobserve(target) {
      this._targets.delete(target);
    }

    disconnect() {
      this._targets.clear();
      observers.delete(this);
    }

    takeRecords() {
      const records = this._queued;
      this._queued = [];
      return records;
    }

    _rootBounds() {
      // The root can be an Element or a Document; a Document (or no root at
      // all) means "the viewport".
      const root = this.root;
      if (root && typeof root.getBoundingClientRect === "function") {
        return root.getBoundingClientRect();
      }
      const width = window.innerWidth || document.documentElement.clientWidth;
      const height = window.innerHeight || document.documentElement.clientHeight;
      return { top: 0, left: 0, right: width, bottom: height, width, height };
    }

    _computeEntry(target) {
      const boundingClientRect = target.getBoundingClientRect();
      const rootBounds = this._rootBounds();
      const expandedRoot = expandRect(rootBounds, parseRootMargin(this.rootMargin));
      const intersectionRect = intersect(boundingClientRect, expandedRoot);

      const targetArea = area(boundingClientRect);
      let ratio = 0;
      if (targetArea === 0) {
        ratio = intersectionRect ? 1 : 0;
      } else if (intersectionRect) {
        ratio = Math.min(1, area(intersectionRect) / targetArea);
      }

      return new IntersectionObserverEntry({
        time: performance.now(),
        target,
        rootBounds,
        boundingClientRect,
        intersectionRect: intersectionRect || {
          top: 0,
          left: 0,
          right: 0,
          bottom: 0,
          width: 0,
          height: 0,
          x: 0,
          y: 0,
        },
        isIntersecting: ratio > 0,
        intersectionRatio: ratio,
      });
    }

    _shouldReport(previous, entry) {
      if (previous.ratio < 0) {
        return true;
      }
      if (previous.isIntersecting !== entry.isIntersecting) {
        return true;
      }
      const low = Math.min(previous.ratio, entry.intersectionRatio);
      const high = Math.max(previous.ratio, entry.intersectionRatio);
      return this.thresholds.some(
        (threshold) =>
          (threshold > low && threshold <= high) ||
          (threshold === 0 && low === 0 && high > 0),
      );
    }

    _deliver() {
      const entries = this._queued;
      this._queued = [];
      if (entries.length === 0) return;
      try {
        this._callback(entries, this);
      } catch (error) {
        window.reportError ? window.reportError(error) : console.error(error);
      }
    }
  }

  function updateAll() {
    const pending = [];
    for (const observer of observers) {
      for (const target of observer._targets.keys()) {
        if (!target.isConnected) continue;
        const entry = observer._computeEntry(target);
        const previous = observer._targets.get(target);
        if (observer._shouldReport(previous, entry)) {
          observer._targets.set(target, {
            ratio: entry.intersectionRatio,
            isIntersecting: entry.isIntersecting,
          });
          pending.push([observer, entry]);
        }
      }
    }
    for (const [observer, entry] of pending) {
      observer._queued.push(entry);
      Promise.resolve().then(() => observer._deliver());
    }
  }

  window.IntersectionObserver = IntersectionObserver;
  window.IntersectionObserverEntry = IntersectionObserverEntry;

  window.addEventListener("scroll", schedule, { capture: true, passive: true });
  window.addEventListener("resize", schedule, { passive: true });

  if (window.MutationObserver) {
    new MutationObserver(schedule).observe(document, {
      childList: true,
      subtree: true,
      attributes: true,
    });
  }
})();
