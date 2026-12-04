// Default theme, option "Protect images" (`protect_images`): no context menu ("Save image as…") and no dragging on
// the photos. A deterrent against casual copying, not a protection: the browser's tools or a screenshot still get them.
// The long press of iOS is disabled by the stylesheet (`.protect-images img`, `-webkit-touch-callout: none`).
(() => {
  const onImage = (event) => event.target instanceof Element && event.target.closest("picture, img") !== null;
  for (const type of ["contextmenu", "dragstart"]) {
    document.addEventListener(type, (event) => {
      if (onImage(event)) event.preventDefault();
    });
  }
})();
