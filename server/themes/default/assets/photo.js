// Default theme, photo page (photo.html): full view of the photo (lightbox, a <dialog>) and moving through the album by
// swiping or with the arrow keys. Without JavaScript the photo is a plain link to its largest size and the album keeps its
// previous / next links. No inline script nor style attribute (CSP): the swipe feedback goes through the CSSOM.
(() => {
  const FULL = "#full"; // in the URL while the full view is open: the next photo opens in full view too
  const dialog = document.querySelector(".lightbox");
  const zoom = document.querySelector(".photo__zoom");
  const figure = document.querySelector(".photo__figure");
  const link = (rel) => document.querySelector(`.photo__context a[rel="${rel}"]`)?.href ?? null;
  const prev = link("prev");
  const next = link("next");
  // Right-to-left page (Arabic, Hebrew): the previous photo is on the right, so the keys and the swipe are reversed.
  const rtl = getComputedStyle(document.documentElement).direction === "rtl";
  const onLeft = rtl ? next : prev;
  const onRight = rtl ? prev : next;
  if (!dialog || !zoom) return;

  // Full view. Opening adds a history entry, so the Back button (Android, browser) closes it instead of leaving the page.
  const open = (push) => {
    if (dialog.open) return;
    dialog.showModal();
    if (push) history.pushState({ lightbox: true }, "", FULL);
  };
  const close = () => {
    if (history.state?.lightbox) history.back(); // `popstate` closes the dialog
    else dialog.close();
  };
  // Escape closes the dialog natively: drop our history entry, or the `#full` we arrived with.
  dialog.addEventListener("close", () => {
    if (history.state?.lightbox) history.back();
    else if (location.hash === FULL) history.replaceState(null, "", location.pathname + location.search);
  });
  addEventListener("popstate", () => {
    if (location.hash === FULL) open(false);
    else if (dialog.open) dialog.close();
  });
  zoom.addEventListener("click", (event) => {
    if (event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return; // new tab: the file
    event.preventDefault();
    open(true);
  });
  dialog.querySelector(".lightbox__close")?.addEventListener("click", close);
  // A tap outside the image (the dark area) closes.
  dialog.addEventListener("click", (event) => {
    if (event.target === dialog || event.target.classList.contains("lightbox__stage")) close();
  });
  if (location.hash === FULL) open(false);

  // Another photo of the album; from the full view it opens in full view (`#full`, kept by the lightbox links themselves).
  const go = (url) => {
    if (url) location.assign(dialog.open ? url + FULL : url);
  };

  // Keyboard: ← / → (not while typing, nor with a modifier: browser shortcuts).
  document.addEventListener("keydown", (event) => {
    if (event.defaultPrevented || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    if (event.target instanceof Element && event.target.closest("input, textarea, select, [contenteditable]")) return;
    if (event.key === "ArrowLeft") go(onLeft);
    else if (event.key === "ArrowRight") go(onRight);
  });

  // Swipe: left = next, right = previous (reversed right to left); down closes the full view. One finger only, and not while the page is zoomed in
  // (the finger then pans the zoomed page).
  const swipe = (area, target) => {
    let start = null;
    const zoomed = () => (window.visualViewport?.scale ?? 1) > 1.01;
    const reset = () => {
      const img = target();
      if (img) {
        img.style.transition = "transform 0.2s ease-out";
        img.style.transform = "";
      }
      start = null;
    };
    area.addEventListener(
      "touchstart",
      (event) => {
        start = event.touches.length === 1 && !zoomed() ? { x: event.touches[0].clientX, y: event.touches[0].clientY, t: Date.now() } : null;
      },
      { passive: true },
    );
    area.addEventListener(
      "touchmove",
      (event) => {
        if (!start) return;
        if (event.touches.length !== 1) return reset();
        const dx = event.touches[0].clientX - start.x;
        const dy = event.touches[0].clientY - start.y;
        const img = target();
        if (!img) return;
        img.style.transition = "none";
        // Feedback: the image follows the finger (sideways only where there is a photo that way; down in the full view).
        const canX = (dx < 0 && onRight) || (dx > 0 && onLeft);
        if (Math.abs(dx) > Math.abs(dy)) img.style.transform = canX ? `translateX(${dx * 0.4}px)` : "";
        else if (dialog.open && dy > 0) img.style.transform = `translateY(${dy * 0.5}px)`;
      },
      { passive: true },
    );
    area.addEventListener("touchcancel", reset, { passive: true });
    area.addEventListener(
      "touchend",
      (event) => {
        if (!start) return;
        const touch = event.changedTouches[0];
        const dx = touch.clientX - start.x;
        const dy = touch.clientY - start.y;
        const quick = Date.now() - start.t < 800;
        reset();
        if (!quick) return;
        if (Math.abs(dx) > 50 && Math.abs(dx) > 1.5 * Math.abs(dy)) go(dx < 0 ? onRight : onLeft);
        else if (dialog.open && dy > 80 && dy > 1.5 * Math.abs(dx)) close();
      },
      { passive: true },
    );
  };
  if (figure) swipe(figure, () => figure.querySelector("img"));
  swipe(dialog, () => dialog.querySelector("img"));
})();
