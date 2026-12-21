(function () {
  "use strict";

  const messages = window.CRYSTARIUM_I18N || {};
  const root = document.documentElement;
  const STORAGE_KEY = "crystarium-lang";
  const supported = ["ja", "en"];
  const hasTranslations = Boolean(messages.ja && messages.en);

  let currentLanguage = initialLanguage();

  function initialLanguage() {
    const requested = new URLSearchParams(window.location.search).get("lang");
    if (supported.includes(requested)) return requested;
    try {
      const saved = window.localStorage.getItem(STORAGE_KEY);
      if (supported.indexOf(saved) !== -1) return saved;
    } catch (error) {
      /* localStorage may be unavailable */
    }
    const navigatorLanguage =
      (navigator.languages && navigator.languages[0]) ||
      navigator.language ||
      "ja";
    return /^ja\b/i.test(navigatorLanguage) ? "ja" : "en";
  }

  function translate(key) {
    const language = messages[currentLanguage] || {};
    if (Object.prototype.hasOwnProperty.call(language, key)) {
      return language[key];
    }
    const fallback = messages.en || {};
    return Object.prototype.hasOwnProperty.call(fallback, key)
      ? fallback[key]
      : null;
  }

  function applyLanguage(language) {
    if (supported.indexOf(language) === -1) language = "ja";
    currentLanguage = language;
    root.lang = language;
    root.dataset.lang = language;

    document.querySelectorAll("[data-i18n]").forEach(function (element) {
      const value = translate(element.dataset.i18n);
      if (value !== null) element.textContent = value;
    });

    document.querySelectorAll("[data-i18n-html]").forEach(function (element) {
      const value = translate(element.dataset.i18nHtml);
      if (value !== null) element.innerHTML = value;
    });

    document.querySelectorAll("[data-i18n-aria-label]").forEach(function (element) {
      const value = translate(element.dataset.i18nAriaLabel);
      if (value !== null) element.setAttribute("aria-label", value);
    });

    document.querySelectorAll("[data-i18n-content]").forEach(function (element) {
      const value = translate(element.dataset.i18nContent);
      if (value !== null) element.setAttribute("content", value);
    });

    document.querySelectorAll("[data-href-en], [data-href-ja]").forEach(function (element) {
      if (!element.dataset.hrefJa) element.dataset.hrefJa = element.getAttribute("href");
      const href = element.getAttribute("data-href-" + language);
      if (href) element.setAttribute("href", href);
    });

    const title = translate("meta.title");
    if (title) document.title = title;

    const languageLabel = document.getElementById("lang-label");
    if (languageLabel) {
      languageLabel.textContent =
        translate("lang.toggleLabel") || (language === "ja" ? "English" : "日本語");
    }

    const languageToggle = document.getElementById("lang-toggle");
    if (languageToggle) {
      const label = translate("lang.toggleAria");
      if (label) languageToggle.setAttribute("aria-label", label);
    }
  }

  function setupLanguage() {
    const languageToggle = document.getElementById("lang-toggle");
    if (!hasTranslations) {
      if (languageToggle) languageToggle.hidden = true;
      return;
    }

    applyLanguage(currentLanguage);

    if (!languageToggle) return;
    languageToggle.addEventListener("click", function () {
      const next = currentLanguage === "ja" ? "en" : "ja";
      try {
        window.localStorage.setItem(STORAGE_KEY, next);
      } catch (error) {
        /* localStorage may be unavailable */
      }
      const url = new URL(window.location.href);
      if (url.searchParams.has("lang")) {
        url.searchParams.set("lang", next);
        window.history.replaceState(window.history.state, "", url);
      }
      applyLanguage(next);
    });
  }

  function setupNavigation() {
    const header = document.getElementById("site-header");
    const toggle = document.querySelector(".nav-toggle");
    const navigation = document.getElementById("site-nav");

    function closeNavigation() {
      if (!navigation) return;
      navigation.classList.remove("is-open");
      if (toggle) toggle.setAttribute("aria-expanded", "false");
    }

    if (toggle && navigation) {
      toggle.addEventListener("click", function () {
        const open = navigation.classList.toggle("is-open");
        toggle.setAttribute("aria-expanded", String(open));
      });

      navigation.querySelectorAll("a").forEach(function (link) {
        link.addEventListener("click", closeNavigation);
      });

      document.addEventListener("keydown", function (event) {
        if (event.key === "Escape" && navigation.classList.contains("is-open")) {
          closeNavigation();
          toggle.focus();
        }
      });

      document.addEventListener("click", function (event) {
        if (!navigation.classList.contains("is-open")) return;
        if (!navigation.contains(event.target) && !toggle.contains(event.target)) {
          closeNavigation();
        }
      });
    }

    if (header) {
      const updateHeader = function () {
        header.classList.toggle("is-scrolled", window.scrollY > 8);
      };
      updateHeader();
      window.addEventListener("scroll", updateHeader, { passive: true });
    }
  }

  function setupTabs() {
    document.querySelectorAll("[data-tabs]").forEach(function (group) {
      const tabs = Array.prototype.slice.call(
        group.querySelectorAll('[role="tab"]')
      );
      if (!tabs.length) return;

      function activate(tab, shouldFocus) {
        tabs.forEach(function (candidate) {
          const selected = candidate === tab;
          candidate.setAttribute("aria-selected", selected ? "true" : "false");
          candidate.tabIndex = selected ? 0 : -1;
          const panel = document.getElementById(candidate.getAttribute("aria-controls"));
          if (panel) panel.hidden = !selected;
        });
        if (shouldFocus) tab.focus();
      }

      tabs.forEach(function (tab, index) {
        tab.addEventListener("click", function () {
          activate(tab, false);
        });

        tab.addEventListener("keydown", function (event) {
          let nextIndex = null;
          if (event.key === "ArrowRight") nextIndex = (index + 1) % tabs.length;
          else if (event.key === "ArrowLeft") nextIndex = (index - 1 + tabs.length) % tabs.length;
          else if (event.key === "Home") nextIndex = 0;
          else if (event.key === "End") nextIndex = tabs.length - 1;

          if (nextIndex !== null) {
            event.preventDefault();
            activate(tabs[nextIndex], true);
          }
        });
      });
    });
  }

  function copyText(text) {
    if (navigator.clipboard && window.isSecureContext) {
      return navigator.clipboard.writeText(text).catch(function () {
        return legacyCopy(text);
      });
    }
    return Promise.resolve(legacyCopy(text));
  }

  function legacyCopy(text) {
    const textarea = document.createElement("textarea");
    textarea.value = text;
    textarea.setAttribute("readonly", "");
    textarea.style.position = "fixed";
    textarea.style.top = "-1000px";
    document.body.appendChild(textarea);
    textarea.select();
    try {
      if (!document.execCommand("copy")) throw new Error("copy failed");
    } finally {
      textarea.remove();
    }
  }

  function extractCode(target) {
    if (!target) return "";
    const lines = target.querySelectorAll(".line");
    if (lines.length) {
      return Array.prototype.map
        .call(lines, function (line) {
          return line.textContent.replace(/\u00a0/g, " ");
        })
        .join("\n")
        .replace(/\n+$/, "");
    }
    return (target.textContent || "").replace(/\r\n/g, "\n").trim();
  }

  function findCopyTarget(button) {
    const group = button.closest("[data-tabs]");
    if (group) {
      const activePanel = group.querySelector('[role="tabpanel"]:not([hidden])');
      if (activePanel) {
        return activePanel.querySelector("code") || activePanel;
      }
    }
    const targetId = button.getAttribute("data-copy-target");
    return targetId ? document.getElementById(targetId) : null;
  }

  function setupCopyButtons() {
    const liveRegion = document.getElementById("live-region");

    document.querySelectorAll("[data-copy]").forEach(function (button) {
      button.addEventListener("click", function () {
        const target = findCopyTarget(button);
        const text = extractCode(target);
        if (!text) return;

        copyText(text)
          .then(function () {
            button.classList.add("is-copied");
            const label = button.querySelector(".copy-label");
            if (label) label.textContent = translate("code.copied") || "Copied";
            if (liveRegion) liveRegion.textContent = translate("code.copied") || "Copied";

            window.clearTimeout(button._copyTimer);
            button._copyTimer = window.setTimeout(function () {
              button.classList.remove("is-copied");
              const currentLabel = button.querySelector(".copy-label");
              if (currentLabel) {
                currentLabel.textContent = translate("code.copy") || "Copy";
              }
            }, 1800);
          })
          .catch(function () {
            if (liveRegion) liveRegion.textContent = "Copy failed";
          });
      });
    });
  }

  function setupReveal() {
    const elements = Array.prototype.slice.call(
      document.querySelectorAll("[data-reveal]")
    );
    if (!elements.length) return;

    const reduceMotion =
      window.matchMedia &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    if (reduceMotion || !("IntersectionObserver" in window)) return;

    const observer = new IntersectionObserver(
      function (entries, currentObserver) {
        entries.forEach(function (entry) {
          if (!entry.isIntersecting) return;
          const element = entry.target;
          element.classList.add("is-visible");
          currentObserver.unobserve(element);
          window.setTimeout(function () {
            element.classList.remove("reveal-pending", "is-visible");
          }, 1150);
        });
      },
      { rootMargin: "0px 0px -8% 0px", threshold: 0.08 }
    );

    elements.forEach(function (element) {
      element.classList.add("reveal-pending");
      observer.observe(element);
    });
  }

  setupLanguage();
  setupNavigation();
  setupTabs();
  setupCopyButtons();
  setupReveal();
})();
