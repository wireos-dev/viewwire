import init from "./pkg/viewwire_web.js";
init().catch((error) => {
  document.getElementById("viewwire-status").textContent = `Failed to start: ${error}`;
});

// Undoes a zoom of the page, which iOS's Safari may leave after a text
// field had the focus, clipping the scene on every side until the page
// is opened again. The viewport meta tag and fonts of 16 CSS pixels in
// the fields keep it from zooming; this is for when it zooms anyway.
// Setting the tag's content again makes Safari apply its scale again.
function unzoom() {
  const viewport = window.visualViewport;
  const meta = document.querySelector('meta[name="viewport"]');
  if (!viewport || !meta || Math.abs(viewport.scale - 1) < 0.01) return;
  const content = meta.content;
  meta.content = `${content}, minimum-scale=1`;
  requestAnimationFrame(() => {
    meta.content = content;
  });
}
document.addEventListener("focusout", () => setTimeout(unzoom, 300));
window.visualViewport?.addEventListener("resize", () => {
  if (!document.activeElement || document.activeElement === document.body) unzoom();
});
