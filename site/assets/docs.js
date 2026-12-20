(function () {
  "use strict";

  const menu = document.querySelector(".docs-menu");
  const small = window.matchMedia("(max-width: 820px)");
  function adjustMenu() {
    menu.open = !small.matches;
    if (menu.open) {
      const current = menu.querySelector('[aria-current="page"]');
      menu.parentElement.scrollTop = current.offsetTop - menu.parentElement.clientHeight / 2;
    }
  }
  adjustMenu();
  small.addEventListener("change", adjustMenu);

  if (!window.mermaid) return;

  window.mermaid.initialize({
    startOnLoad: true,
    theme: "dark",
    securityLevel: "loose",
    themeVariables: {
      background: "#0c0c10",
      primaryColor: "#1a1920",
      primaryTextColor: "#f4f2f8",
      primaryBorderColor: "#5b5568",
      lineColor: "#b9b2c8",
      secondaryColor: "#16151b",
      tertiaryColor: "#121116",
      fontFamily: '"Space Grotesk", "Hiragino Sans", "Noto Sans JP", sans-serif'
    },
    flowchart: {
      htmlLabels: true,
      curve: "basis",
      useMaxWidth: true
    }
  });
})();
