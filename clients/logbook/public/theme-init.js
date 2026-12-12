// Applies the saved colour theme before the page is first drawn, so it never flashes in the
// wrong colours. Loaded as a plain blocking script from index.html (the app's security policy
// allows scripts from the app itself, not inline ones). src/lib/theme.svelte.ts takes over
// once the app starts; the two must agree on the storage key and values.
(function () {
  var choice = "system";
  try {
    choice = localStorage.getItem("shacksuite.theme") || "system";
  } catch (e) {
    // Storage unavailable: follow the system.
  }
  var light =
    choice === "light" ||
    (choice !== "dark" && choice !== "contrast" && window.matchMedia("(prefers-color-scheme: light)").matches);
  document.documentElement.dataset.theme = choice === "contrast" ? "contrast" : light ? "light" : "dark";

  // Control density the same way (src/lib/display.svelte.ts): Comfy on a touch screen, Compact
  // with a mouse, unless one is chosen.
  var density = "auto";
  try {
    density = (JSON.parse(localStorage.getItem("shacksuite.display") || "null") || {}).density || "auto";
  } catch (e) {
    // Storage unavailable or unreadable: automatic.
  }
  if (density !== "compact" && density !== "comfy") {
    density = window.matchMedia("(pointer: coarse)").matches ? "comfy" : "compact";
  }
  document.documentElement.dataset.density = density;
})();
