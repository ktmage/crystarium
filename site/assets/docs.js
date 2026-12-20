(function () {
  "use strict";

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
