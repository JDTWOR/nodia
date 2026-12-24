// JavaScript puntual del proyecto. La CSP no permite scripts en línea.

// Un aviso de error deja de tener sentido en cuanto se intenta otra cosa.
document.addEventListener("htmx:beforeRequest", () => {
  document.getElementById("alerts").replaceChildren();
});
