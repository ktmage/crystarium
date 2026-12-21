(function () {
  "use strict";

  const language = document.querySelector(".docs-language");
  if (language) {
    const fragments = new Map(JSON.parse(language.dataset.fragments));
    function updateLanguageLink() {
      let id = location.hash.slice(1);
      try {
        id = decodeURIComponent(id);
      } catch {
        // Keep the page-level link for a malformed fragment.
      }
      language.hash = fragments.get(id) || "";
    }
    updateLanguageLink();
    window.addEventListener("hashchange", updateLanguageLink);
  }

  const menu = document.querySelector(".docs-menu");
  if (menu) {
    const small = window.matchMedia("(max-width: 820px)");
    const current = menu.querySelector('[aria-current="page"]');
    const nav = menu.querySelector(".docs-nav");

    function centerCurrent() {
      if (!current) return;
      const scroller = small.matches ? nav : menu.parentElement;
      if (!scroller) return;
      const target = current.getBoundingClientRect();
      const view = scroller.getBoundingClientRect();
      scroller.scrollTop +=
        target.top + target.height / 2 - (view.top + view.height / 2);
    }

    function adjustMenu() {
      menu.open = !small.matches;
      if (menu.open) requestAnimationFrame(centerCurrent);
    }

    menu.addEventListener("toggle", function () {
      if (menu.open && small.matches) requestAnimationFrame(centerCurrent);
    });

    adjustMenu();
    small.addEventListener("change", adjustMenu);
  }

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
