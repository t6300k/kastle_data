/* KASTLE Global Dataset Portal - Dataset Catalog Loader & Validator */

(function (global) {
  "use strict";

  const REQUIRED_LANGS = ["en", "ko", "zh-cn", "zh-tw", "ja"];
  const DATE_REGEX = /^\d{4}-\d{2}-\d{2}$/;

  let state = {
    loaded: false,
    siteConfig: {},
    categories: [],
    notices: [],
    about: {},
    allDatasets: [],
    publishedDatasets: [],
    validationReport: {
      errors: [],
      warnings: []
    }
  };

  function fetchOptionalJson(url, fallback) {
    return fetch(url)
      .then(function (res) {
        if (!res.ok) return fallback;
        return res.json();
      })
      .catch(function () {
        return fallback;
      });
  }

  function fetchJson(url, fallback) {
    return fetch(url)
      .then(function (res) {
        if (!res.ok) throw new Error("HTTP " + res.status + " for " + url);
        return res.json();
      })
      .catch(function (err) {
        state.validationReport.errors.push("Failed to fetch " + url + ": " + err.message);
        return fallback;
      });
  }

  function isValidHttpsUrl(value) {
    if (!value || typeof value !== "string") return false;
    try {
      const parsed = new URL(value);
      return parsed.protocol === "https:";
    } catch (e) {
      return false;
    }
  }

  function getDatasetPrograms(item) {
    if (!item || typeof item !== "object") return [];
    if (Array.isArray(item.programs) && item.programs.length > 0) {
      return item.programs.filter(function (p) {
        return typeof p === "string" && p.trim() !== "";
      });
    }
    return item.category ? [item.category] : [];
  }

  function validateDatasets(rawList, categories) {
    const errors = [];
    const warnings = [];
    const validCategoryIds = new Set(
      (Array.isArray(categories) ? categories : []).map(function (c) {
        return c && c.id;
      })
    );
    const seenIds = new Set();
    const published = [];

    if (!Array.isArray(rawList)) {
      errors.push("datasets.json root must be an array.");
      return { published: [], errors: errors, warnings: warnings };
    }

    rawList.forEach(function (item, idx) {
      const label = (item && item.id) || "index#" + idx;
      if (!item || typeof item !== "object") {
        errors.push(label + ": entry must be an object.");
        return;
      }

      if (!item.id || typeof item.id !== "string") {
        errors.push(label + ": missing required string field 'id'.");
        return;
      }
      if (seenIds.has(item.id)) {
        errors.push(item.id + ": duplicate dataset id.");
        return;
      }
      seenIds.add(item.id);

      if (!item.slug || typeof item.slug !== "string") {
        errors.push(item.id + ": missing required field 'slug'.");
        return;
      }
      if (!item.category || !validCategoryIds.has(item.category)) {
        warnings.push(item.id + ": category '" + item.category + "' is not in categories.json.");
      }
      if (Array.isArray(item.programs)) {
        const invalidPrograms = item.programs.filter(function (p) {
          return !validCategoryIds.has(p);
        });
        if (invalidPrograms.length > 0) {
          warnings.push(item.id + ": program(s) '" + invalidPrograms.join(", ") + "' not in categories.json.");
        }
      }
      if (!item.translations || !item.translations.en || !item.translations.en.title) {
        errors.push(item.id + ": missing required English title (translations.en.title).");
        return;
      }
      if (item.updatedAt && !DATE_REGEX.test(item.updatedAt)) {
        warnings.push(item.id + ": invalid updatedAt date format '" + item.updatedAt + "' (expected YYYY-MM-DD).");
      }

      REQUIRED_LANGS.forEach(function (lang) {
        const tr = item.translations[lang];
        if (!tr || !tr.title || !tr.description) {
          warnings.push(item.id + ": incomplete translation for '" + lang + "' (will fall back to English).");
        }
      });

      if (!Array.isArray(item.files) || item.files.length === 0) {
        warnings.push(item.id + ": file list is empty.");
      } else {
        item.files.forEach(function (file, fIdx) {
          if (file && file.url && !isValidHttpsUrl(file.url)) {
            warnings.push(item.id + ": files[" + fIdx + "] has invalid non-HTTPS URL '" + file.url + "'.");
          }
        });
      }

      if (item.status === "published") {
        published.push(item);
      }
    });

    return {
      published: published,
      errors: errors,
      warnings: warnings
    };
  }

  function loadAll() {
    state.validationReport = { errors: [], warnings: [] };
    const base = "../data/";

    return Promise.all([
      fetchJson(base + "site-config.json", {}),
      fetchJson(base + "categories.json", []),
      fetchJson(base + "datasets.json", []),
      fetchJson(base + "about.json", {}),
      fetchOptionalJson(base + "notices.json", [])
    ]).then(function (results) {
      state.siteConfig = results[0] || {};
      state.categories = Array.isArray(results[1]) ? results[1] : [];
      state.allDatasets = Array.isArray(results[2]) ? results[2] : [];
      state.about = results[3] || {};
      state.notices = Array.isArray(results[4]) ? results[4] : [];

      const validation = validateDatasets(state.allDatasets, state.categories);
      state.publishedDatasets = validation.published;
      state.validationReport.errors = state.validationReport.errors.concat(validation.errors);
      state.validationReport.warnings = state.validationReport.warnings.concat(validation.warnings);
      state.loaded = true;

      return state;
    });
  }

  function getCategories() {
    return state.categories;
  }

  function getCategoryById(id) {
    return state.categories.find(function (c) {
      return c.id === id;
    }) || null;
  }

  function getPublishedDatasets() {
    return state.publishedDatasets;
  }

  function getFeaturedDatasets() {
    return state.publishedDatasets.filter(function (d) {
      return d.featured === true;
    });
  }

  function getLatestDatasets(limit) {
    const sorted = state.publishedDatasets.slice().sort(function (a, b) {
      return String(b.updatedAt || "").localeCompare(String(a.updatedAt || ""));
    });
    return typeof limit === "number" ? sorted.slice(0, limit) : sorted;
  }

  function findBySlug(slug) {
    if (!slug) return null;
    return state.publishedDatasets.find(function (d) {
      return d.slug === slug || d.id === slug;
    }) || null;
  }

  function countByCategory(categoryId) {
    return state.publishedDatasets.filter(function (d) {
      return getDatasetPrograms(d).indexOf(categoryId) !== -1;
    }).length;
  }

  function getActiveNotices() {
    return state.notices.filter(function (n) {
      return n && n.active === true;
    });
  }

  function getAboutData() {
    return state.about;
  }

  function getSiteConfig() {
    return state.siteConfig;
  }

  function getValidationReport() {
    return state.validationReport;
  }

  global.KastleDataset = {
    loadAll: loadAll,
    validateDatasets: validateDatasets,
    isValidHttpsUrl: isValidHttpsUrl,
    getDatasetPrograms: getDatasetPrograms,
    getCategories: getCategories,
    getCategoryById: getCategoryById,
    getPublishedDatasets: getPublishedDatasets,
    getFeaturedDatasets: getFeaturedDatasets,
    getLatestDatasets: getLatestDatasets,
    findBySlug: findBySlug,
    countByCategory: countByCategory,
    countByProgram: countByCategory,
    getActiveNotices: getActiveNotices,
    getAboutData: getAboutData,
    getSiteConfig: getSiteConfig,
    getValidationReport: getValidationReport
  };
})(window);
