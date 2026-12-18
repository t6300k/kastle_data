/* KASTLE Global Dataset Portal - Client-Side Search, Filter & Sort */

(function (global) {
  "use strict";

  function getReleaseFormats(item) {
    const exts = [];
    const addExt = function (name) {
      if (!name || typeof name !== "string") return;
      const clean = name.trim();
      if (/\.part\d+$/i.test(clean)) return;
      const dot = clean.lastIndexOf(".");
      if (dot > 0 && dot < clean.length - 1) {
        const ext = clean.slice(dot + 1).toUpperCase();
        if (exts.indexOf(ext) === -1) exts.push(ext);
      }
    };
    if (item && item.splitArchive && item.splitArchive.originalFileName) {
      addExt(item.splitArchive.originalFileName);
    }
    if (exts.length === 0 && item && Array.isArray(item.files)) {
      item.files.forEach(function (f) {
        if (f && f.name) addExt(f.name);
      });
    }
    if (exts.length > 0) return exts;
    return Array.isArray(item && item.format) ? item.format : [];
  }

  function extractFilterOptions(datasets) {
    const problemTypes = new Set();
    const formats = new Set();

    (datasets || []).forEach(function (item) {
      if (item.problemType) {
        problemTypes.add(item.problemType);
      }
      getReleaseFormats(item).forEach(function (fmt) {
        if (fmt) formats.add(fmt);
      });
    });

    return {
      problemTypes: Array.from(problemTypes).sort(),
      formats: Array.from(formats).sort()
    };
  }

  function filterAndSort(datasets, options, getFieldFn) {
    const q = (options && options.query ? options.query : "").trim().toLowerCase();
    const program = (options && (options.program || options.category)) || "";
    const problemType = (options && options.problemType) || "";
    const format = (options && options.format) || "";
    const sort = (options && options.sort) || "order";

    const filtered = (datasets || []).filter(function (item) {
      if (item.status !== "published") return false;
      if (program) {
        const itemPrograms =
          Array.isArray(item.programs) && item.programs.length > 0
            ? item.programs
            : item.category
            ? [item.category]
            : [];
        if (itemPrograms.indexOf(program) === -1) return false;
      }
      if (problemType && item.problemType !== problemType) return false;
      if (format && getReleaseFormats(item).indexOf(format) === -1) {
        return false;
      }

      if (q) {
        const activeTitle = getFieldFn(item, "title") || "";
        const activeDesc = getFieldFn(item, "description") || "";
        const enTitle = (item.translations && item.translations.en && item.translations.en.title) || "";
        const enDesc = (item.translations && item.translations.en && item.translations.en.description) || "";
        const tags = Array.isArray(item.tags) ? item.tags.join(" ") : "";
        const haystack = [item.id, activeTitle, activeDesc, enTitle, enDesc, tags]
          .join(" ")
          .toLowerCase();
        if (haystack.indexOf(q) === -1) return false;
      }

      return true;
    });

    if (sort === "order") {
      return filtered;
    }

    filtered.sort(function (a, b) {
      if (sort === "title") {
        return (getFieldFn(a, "title") || a.id).localeCompare(getFieldFn(b, "title") || b.id);
      }
      if (sort === "size") {
        const sizeA = typeof a.fileSizeBytes === "number" ? a.fileSizeBytes : 0;
        const sizeB = typeof b.fileSizeBytes === "number" ? b.fileSizeBytes : 0;
        return sizeB - sizeA;
      }
      return String(b.updatedAt || "").localeCompare(String(a.updatedAt || ""));
    });

    return filtered;
  }

  global.KastleSearch = {
    extractFilterOptions: extractFilterOptions,
    filterAndSort: filterAndSort
  };
})(window);
