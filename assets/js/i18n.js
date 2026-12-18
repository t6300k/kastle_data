/* KASTLE Global Dataset Portal - Internationalization (i18n) Module */

(function (global) {
  "use strict";

  const SUPPORTED_LANGS = ["en", "ko", "zh-cn", "zh-tw", "ja"];
  const DEFAULT_LANG = "en";
  const STORAGE_KEY = "kastle_lang";

  let currentLang = DEFAULT_LANG;
  let fallbackDict = {};
  let activeDict = {};

  function normalizeLang(raw) {
    if (!raw || typeof raw !== "string") return DEFAULT_LANG;
    const lower = raw.trim().toLowerCase().replace(/_/g, "-");
    if (SUPPORTED_LANGS.indexOf(lower) !== -1) return lower;
    if (lower.startsWith("ko")) return "ko";
    if (lower.startsWith("ja")) return "ja";
    if (
      lower.startsWith("zh-tw") ||
      lower.startsWith("zh-hk") ||
      lower.startsWith("zh-mo") ||
      lower.indexOf("hant") !== -1
    ) {
      return "zh-tw";
    }
    if (lower.startsWith("zh")) return "zh-cn";
    if (lower.startsWith("en")) return "en";
    return DEFAULT_LANG;
  }

  function detectBrowserLang() {
    const candidates = [];
    if (navigator.languages && navigator.languages.length) {
      for (let i = 0; i < navigator.languages.length; i += 1) {
        candidates.push(navigator.languages[i]);
      }
    }
    if (navigator.language) {
      candidates.push(navigator.language);
    }
    for (let i = 0; i < candidates.length; i += 1) {
      const lower = String(candidates[i] || "").toLowerCase();
      if (
        lower.startsWith("ko") ||
        lower.startsWith("ja") ||
        lower.startsWith("zh") ||
        lower.startsWith("en")
      ) {
        return normalizeLang(lower);
      }
    }
    return DEFAULT_LANG;
  }

  function getSavedLang() {
    try {
      const saved = global.localStorage.getItem(STORAGE_KEY);
      if (saved && SUPPORTED_LANGS.indexOf(saved) !== -1) {
        return saved;
      }
    } catch (e) {
      // Storage unavailable (private mode or blocked)
    }
    return null;
  }

  function saveLang(lang) {
    if (SUPPORTED_LANGS.indexOf(lang) === -1) return;
    try {
      global.localStorage.setItem(STORAGE_KEY, lang);
    } catch (e) {
      // Ignore storage errors gracefully
    }
  }

  function getCurrentLang() {
    const docLang = document.documentElement.getAttribute("data-lang");
    if (docLang && SUPPORTED_LANGS.indexOf(docLang) !== -1) {
      return docLang;
    }
    const segments = global.location.pathname.split("/").filter(Boolean);
    for (let i = segments.length - 1; i >= 0; i -= 1) {
      if (SUPPORTED_LANGS.indexOf(segments[i]) !== -1) {
        return segments[i];
      }
    }
    return DEFAULT_LANG;
  }

  function fetchJson(url) {
    return fetch(url)
      .then(function (res) {
        if (!res.ok) throw new Error("Failed to load " + url + " (" + res.status + ")");
        return res.json();
      })
      .catch(function () {
        return {};
      });
  }

  function load(lang) {
    currentLang = SUPPORTED_LANGS.indexOf(lang) !== -1 ? lang : getCurrentLang();
    const base = "../locales/";
    const enPromise = fetchJson(base + "en.json");
    const activePromise =
      currentLang === DEFAULT_LANG ? enPromise : fetchJson(base + currentLang + ".json");

    return Promise.all([enPromise, activePromise]).then(function (results) {
      fallbackDict = results[0] || {};
      activeDict = results[1] || {};
      return currentLang;
    });
  }

  function lookup(dict, keyPath) {
    if (!dict || !keyPath) return undefined;
    const parts = keyPath.split(".");
    let cur = dict;
    for (let i = 0; i < parts.length; i += 1) {
      if (cur && Object.prototype.hasOwnProperty.call(cur, parts[i])) {
        cur = cur[parts[i]];
      } else {
        return undefined;
      }
    }
    return cur;
  }

  function interpolate(str, vars) {
    if (!vars || typeof str !== "string") return str;
    return str.replace(/\{(\w+)\}/g, function (match, name) {
      return Object.prototype.hasOwnProperty.call(vars, name) ? String(vars[name]) : match;
    });
  }

  function t(keyPath, vars) {
    let value = lookup(activeDict, keyPath);
    if (value === undefined || value === null || value === "") {
      value = lookup(fallbackDict, keyPath);
    }
    if (typeof value !== "string") {
      return keyPath;
    }
    return interpolate(value, vars);
  }

  function getArray(keyPath) {
    let value = lookup(activeDict, keyPath);
    if (!Array.isArray(value) || value.length === 0) {
      value = lookup(fallbackDict, keyPath);
    }
    return Array.isArray(value) ? value : [];
  }

  function pickTranslation(translations, field) {
    if (!translations || typeof translations !== "object") return "";
    const activeObj = translations[currentLang];
    if (activeObj && typeof activeObj[field] === "string" && activeObj[field].trim() !== "") {
      return activeObj[field].trim();
    }
    const enObj = translations[DEFAULT_LANG];
    if (enObj && typeof enObj[field] === "string" && enObj[field].trim() !== "") {
      return enObj[field].trim();
    }
    return "";
  }

  function applyStaticTranslations() {
    document.querySelectorAll("[data-i18n]").forEach(function (node) {
      const key = node.getAttribute("data-i18n");
      if (key) {
        node.textContent = t(key);
      }
    });
    document.querySelectorAll("[data-i18n-aria]").forEach(function (node) {
      const key = node.getAttribute("data-i18n-aria");
      if (key) {
        node.setAttribute("aria-label", t(key));
      }
    });
  }

  function switchLanguage(newLang) {
    if (SUPPORTED_LANGS.indexOf(newLang) === -1) return;
    saveLang(newLang);
    if (newLang === currentLang) return;
    const search = global.location.search || "";
    const hash = global.location.hash || "";
    global.location.href = "../" + newLang + "/" + search + hash;
  }

  function initSwitcher(selectEl) {
    if (!selectEl) return;
    selectEl.value = currentLang;
    selectEl.addEventListener("change", function () {
      switchLanguage(selectEl.value);
    });
  }

  global.KastleI18n = {
    SUPPORTED_LANGS: SUPPORTED_LANGS,
    DEFAULT_LANG: DEFAULT_LANG,
    normalizeLang: normalizeLang,
    detectBrowserLang: detectBrowserLang,
    getSavedLang: getSavedLang,
    saveLang: saveLang,
    getCurrentLang: getCurrentLang,
    load: load,
    t: t,
    getArray: getArray,
    pickTranslation: pickTranslation,
    applyStaticTranslations: applyStaticTranslations,
    switchLanguage: switchLanguage,
    initSwitcher: initSwitcher
  };
})(window);
