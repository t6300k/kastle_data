/* KASTLE Global Dataset Portal - 2-Column Training Program Portal & Detail Router (Phase 4) */

(function () {
  "use strict";

  const PAGE_SIZE = 6;
  const SVG_NS = "http://www.w3.org/2000/svg";

  function el(tag, attrs, children) {
    const node = document.createElement(tag);
    if (attrs) {
      Object.keys(attrs).forEach(function (key) {
        const value = attrs[key];
        if (value === null || value === undefined || value === false) {
          return;
        }
        if (key === "className") {
          node.className = value;
        } else if (key === "text") {
          node.textContent = value;
        } else if (key.startsWith("on") && typeof value === "function") {
          node.addEventListener(key.slice(2).toLowerCase(), value);
        } else {
          node.setAttribute(key, String(value));
        }
      });
    }
    if (children) {
      const list = Array.isArray(children) ? children : [children];
      list.forEach(function (child) {
        if (child === null || child === undefined || child === false) {
          return;
        }
        if (typeof child === "string") {
          node.appendChild(document.createTextNode(child));
        } else {
          node.appendChild(child);
        }
      });
    }
    return node;
  }

  function createSvg(size, paths) {
    const svg = document.createElementNS(SVG_NS, "svg");
    svg.setAttribute("width", String(size));
    svg.setAttribute("height", String(size));
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("fill", "none");
    svg.setAttribute("aria-hidden", "true");
    paths.forEach(function (d) {
      const p = document.createElementNS(SVG_NS, "path");
      p.setAttribute("d", d);
      p.setAttribute("stroke", "currentColor");
      p.setAttribute("stroke-width", "1.8");
      p.setAttribute("stroke-linecap", "round");
      p.setAttribute("stroke-linejoin", "round");
      svg.appendChild(p);
    });
    return svg;
  }

  function resolveCategoryIconFile(categoryId) {
    const cat = window.KastleDataset && window.KastleDataset.getCategoryById
      ? window.KastleDataset.getCategoryById(categoryId)
      : null;

    if (cat && typeof cat.icon === "string" && cat.icon.trim()) {
      return cat.icon.trim();
    }

    const tokens = [String(categoryId || "")];
    if (cat && cat.translations) {
      Object.keys(cat.translations).forEach(function (lang) {
        const entry = cat.translations[lang];
        if (entry && entry.name) tokens.push(entry.name);
      });
    }
    const text = tokens.join(" ").toLowerCase();

    if (/교육용|교육|kastle|education|training|tutorial|manual|매뉴얼|教育/.test(text)) {
      return "education.svg";
    }
    if (/이미지|image|vision|비전|object-detection|画像|图像|圖像/.test(text)) {
      return "image-classification.svg";
    }
    if (/예측|prediction|regression|회귀|time-series|시계열|forecast|予測|预测|預測/.test(text)) {
      return "numeric-prediction.svg";
    }
    if (/분류|classification|tabular|수치|numeric|分類|分类/.test(text)) {
      return "numeric-classification.svg";
    }
    return "other.svg";
  }

  function createCategoryIcon(categoryId, size) {
    const s = size || 32;
    if (categoryId === "all") {
      return createSvg(s, [
        "M12 3L3 7.5L12 12L21 7.5L12 3Z",
        "M3 12L12 16.5L21 12",
        "M3 16.5L12 21L21 16.5"
      ]);
    }
    const iconFile = resolveCategoryIconFile(categoryId);
    const img = el("img", {
      src: "../assets/icons/" + iconFile,
      alt: "",
      width: String(s),
      height: String(s),
      className: "category-icon-img",
      loading: "lazy",
      decoding: "async",
      "aria-hidden": "true"
    });
    return img;
  }

  function createSearchIcon() {
    return createSvg(17, [
      "M11 19C15.4183 19 19 15.4183 19 11C19 6.58172 15.4183 3 11 3C6.58172 3 3 6.58172 3 11C3 15.4183 6.58172 19 11 19Z",
      "M21 21L16.65 16.65"
    ]);
  }

  function getParams() {
    return new URLSearchParams(window.location.search);
  }

  function buildPageUrl(page, extra) {
    const params = new URLSearchParams();
    if (page && page !== "catalog") {
      params.set("page", page);
    }
    if (extra) {
      Object.keys(extra).forEach(function (key) {
        if (extra[key]) {
          params.set(key, extra[key]);
        }
      });
    }
    const qs = params.toString();
    return qs ? "./?" + qs : "./";
  }

  function t(key, vars) {
    return window.KastleI18n.t(key, vars);
  }

  function getCategoryName(categoryId) {
    const cat = window.KastleDataset.getCategoryById(categoryId);
    if (cat && cat.translations) {
      const picked = window.KastleI18n.pickTranslation(cat.translations, "name");
      if (picked) return picked;
    }
    const key = "categories.names." + categoryId;
    const translated = t(key);
    return translated === key ? categoryId : translated;
  }

  function getProblemTypeLabel(problemType) {
    if (!problemType) return t("detail.notProvided");
    const key = "datasets.problemTypes." + problemType;
    const translated = t(key);
    return translated === key ? problemType : translated;
  }

  function getReleaseFormats(dataset) {
    const exts = [];
    const addExtFromName = function (name) {
      if (!name || typeof name !== "string") return;
      const clean = name.trim();
      if (/\.part\d+$/i.test(clean)) return;
      const dot = clean.lastIndexOf(".");
      if (dot > 0 && dot < clean.length - 1) {
        const ext = clean.slice(dot + 1).toUpperCase();
        if (exts.indexOf(ext) === -1) exts.push(ext);
      }
    };
    if (dataset && dataset.splitArchive && dataset.splitArchive.originalFileName) {
      addExtFromName(dataset.splitArchive.originalFileName);
    }
    if (exts.length === 0 && dataset && Array.isArray(dataset.files)) {
      dataset.files.forEach(function (f) {
        if (f && f.name) addExtFromName(f.name);
      });
    }
    if (exts.length > 0) return exts;
    return Array.isArray(dataset && dataset.format) ? dataset.format : [];
  }

  function isArchiveFormat(formats) {
    const archives = ["ZIP", "7Z", "TAR", "GZ", "RAR"];
    return (formats || []).some(function (f) {
      return archives.indexOf(String(f).toUpperCase()) !== -1;
    });
  }

  function formatOrFallback(value) {
    if (value === null || value === undefined || value === "") {
      return t("detail.notProvided");
    }
    if (Array.isArray(value)) {
      return value.length > 0 ? value.join(", ") : t("detail.notProvided");
    }
    return String(value);
  }

  function formatVersion(version) {
    const raw = formatOrFallback(version);
    if (raw === t("detail.notProvided")) return raw;
    return /^v/i.test(raw) ? raw : "v" + raw;
  }

  function isSameText(a, b) {
    return String(a || "").trim().replace(/\s+/g, " ") === String(b || "").trim().replace(/\s+/g, " ");
  }

  function getDatasetField(dataset, field) {
    return window.KastleI18n.pickTranslation(dataset.translations, field);
  }

  function renderSidebar(activeCategory, onSelectCategory) {
    const categories = window.KastleDataset.getCategories();
    const totalCount = window.KastleDataset.getPublishedDatasets().length;

    const sidebarPanel = el("aside", { className: "sidebar-panel", id: "sidebar-panel", "aria-label": t("sidebar.trainingPrograms") }, [
      el("button", {
        type: "button",
        className: "sidebar-all-btn" + (activeCategory === "" ? " is-active" : ""),
        "aria-pressed": activeCategory === "" ? "true" : "false",
        onClick: function () {
          onSelectCategory("");
        }
      }, [
        el("span", { className: "sidebar-btn-left" }, [
          createCategoryIcon("all", 18),
          el("span", { text: t("sidebar.allDatasets") })
        ]),
        el("span", { className: "sidebar-count-pill", text: String(totalCount) })
      ]),
      el("div", { className: "sidebar-section-label", text: t("sidebar.trainingPrograms") }),
      el("div", { className: "sidebar-list" }, categories.map(function (cat) {
        const count = window.KastleDataset.countByCategory(cat.id);
        const isActive = activeCategory === cat.id;
        const isEmpty = count === 0;
        return el("button", {
          type: "button",
          className: "sidebar-cat-btn" + (isActive ? " is-active" : "") + (isEmpty ? " is-empty" : ""),
          "aria-pressed": isActive ? "true" : "false",
          onClick: function () {
            onSelectCategory(cat.id);
          }
        }, [
          el("span", { className: "sidebar-btn-left" }, [
            el("span", { className: "sidebar-cat-icon" }, [createCategoryIcon(cat.id, 32)]),
            el("span", { className: "sidebar-cat-text" }, [
              el("span", { className: "sidebar-cat-title", text: getCategoryName(cat.id) })
            ])
          ]),
          el("span", { className: "sidebar-count-pill", text: String(count) })
        ]);
      }))
    ]);

    const mobileToggle = el("button", {
      type: "button",
      className: "btn btn-secondary mobile-cat-toggle",
      "aria-expanded": "false",
      "aria-controls": "sidebar-panel",
      onClick: function () {
        const open = sidebarPanel.classList.toggle("is-open");
        mobileToggle.setAttribute("aria-expanded", String(open));
      }
    }, [
      el("span", { text: t("sidebar.toggleCategories") + (activeCategory ? ": " + getCategoryName(activeCategory) : "") }),
      el("span", { text: "▾", "aria-hidden": "true" })
    ]);

    return el("div", null, [mobileToggle, sidebarPanel]);
  }

  function createDatasetRow(dataset) {
    const detailUrl = buildPageUrl("dataset", { id: dataset.slug });
    const title = getDatasetField(dataset, "title") || dataset.id;
    const description = getDatasetField(dataset, "description") || t("detail.notProvided");
    const isSplit = Boolean(dataset.splitArchive) || (Array.isArray(dataset.files) && dataset.files.length > 1);

    const titleLine = [
      el("h3", { className: "dataset-row-title" }, [
        el("a", { href: detailUrl, text: title })
      ])
    ];
    if (dataset.pinned) {
      titleLine.push(el("span", { className: "badge badge-pinned", text: t("datasets.pinnedBadge") }));
    }
    if (dataset.featured) {
      titleLine.push(el("span", { className: "badge badge-accent", text: t("datasets.featuredBadge") }));
    }
    if (isSplit) {
      titleLine.push(el("span", { className: "badge badge-warning", text: t("download.splitBadge") }));
    }

    const validProgramIds = window.KastleDataset.getCategories().map(function (c) { return c.id; });
    const programs = window.KastleDataset.getDatasetPrograms(dataset).filter(function (pid) {
      return validProgramIds.indexOf(pid) !== -1;
    });
    const badges = programs.map(function (progId) {
      return el("span", {
        className: "badge badge-primary",
        text: getCategoryName(progId)
      });
    });
    const releaseFormats = getReleaseFormats(dataset);

    const metaGrid = el("div", { className: "dataset-meta-grid" }, [
      el("span", { className: "dataset-meta-key", text: t("detail.fields.format") }),
      el("span", { className: "dataset-meta-val", text: formatOrFallback(releaseFormats) }),
      el("span", { className: "dataset-meta-key", text: t("datasets.sizeLabel") }),
      el("span", { className: "dataset-meta-val", text: formatOrFallback(dataset.fileSize) }),
      el("span", { className: "dataset-meta-key", text: t("datasets.versionLabel") }),
      el("span", { className: "dataset-meta-val", text: formatVersion(dataset.version) }),
      el("span", { className: "dataset-meta-key", text: t("datasets.updatedLabel") }),
      el("span", { className: "dataset-meta-val", text: formatOrFallback(dataset.updatedAt) })
    ]);

    const downloadBtn = window.KastleDownload.createRowDownloadButton(dataset, detailUrl, el, t);
    const primaryCatForIcon = programs[0] || dataset.category || "";
    const showDesc = Boolean(description && description !== t("detail.notProvided") && !isSameText(title, description));

    return el("article", { className: "dataset-row" + (dataset.pinned ? " is-pinned" : "") }, [
      el("div", { className: "dataset-thumb", "data-cat": primaryCatForIcon }, [
        createCategoryIcon(primaryCatForIcon, 48)
      ]),
      el("div", { className: "dataset-row-body" }, [
        el("div", { className: "dataset-row-title-line" }, titleLine),
        showDesc ? el("p", { className: "dataset-row-desc", text: description }) : null,
        badges.length > 0 ? el("div", { className: "dataset-badges" }, badges) : null
      ]),
      metaGrid,
      el("div", { className: "dataset-row-actions" }, [
        downloadBtn,
        el("a", {
          className: "detail-text-link",
          href: detailUrl,
          text: t("download.detailsLink") + " ›"
        })
      ])
    ]);
  }

  function renderNoticesBoard() {
    const notices =
      window.KastleDataset && typeof window.KastleDataset.getActiveNotices === "function"
        ? window.KastleDataset.getActiveNotices()
        : [];
    if (!notices || notices.length === 0) return null;

    const items = notices.map(function (notice) {
      const nTitle = window.KastleI18n.pickTranslation(notice.translations, "title") || notice.id;
      const nContent = window.KastleI18n.pickTranslation(notice.translations, "content") || "";
      const level = notice.level || "info";
      const levelLabel =
        level === "important"
          ? t("notices.levelImportant")
          : level === "warning"
          ? t("notices.levelWarning")
          : t("notices.levelInfo");

      const hasContent = nContent.trim().length > 0 && !isSameText(nTitle, nContent);
      const bodyEl = hasContent
        ? el("div", { className: "notice-item-body", text: nContent })
        : null;

      if (hasContent) {
        const chevron = el("span", { className: "notice-chevron", text: "▾", "aria-hidden": "true" });
        const headBtn = el(
          "button",
          {
            type: "button",
            className: "notice-item-head notice-item-toggle",
            "aria-expanded": "false",
            onClick: function () {
              const expanded = itemEl.classList.toggle("is-open");
              headBtn.setAttribute("aria-expanded", String(expanded));
            }
          },
          [
            el("span", { className: "notice-level-badge notice-level-" + level, text: levelLabel }),
            el("span", { className: "notice-item-title", text: nTitle }),
            notice.createdAt ? el("span", { className: "notice-item-date", text: notice.createdAt }) : null,
            chevron
          ]
        );
        const itemEl = el("div", { className: "notice-item notice-item-" + level }, [headBtn, bodyEl]);
        return itemEl;
      }

      return el("div", { className: "notice-item notice-item-" + level }, [
        el("div", { className: "notice-item-head" }, [
          el("span", { className: "notice-level-badge notice-level-" + level, text: levelLabel }),
          el("span", { className: "notice-item-title", text: nTitle }),
          notice.createdAt ? el("span", { className: "notice-item-date", text: notice.createdAt }) : null
        ])
      ]);
    });

    return el("section", { className: "notice-board", "aria-label": t("notices.title") }, items);
  }

  function renderCatalogWorkspace(root, params) {
    document.title = "KASTLE DATASET";

    const allPublished = window.KastleDataset.getPublishedDatasets();
    const categories = window.KastleDataset.getCategories();
    const filterOptions = window.KastleSearch.extractFilterOptions(allPublished);

    const state = {
      program: (params.get("program") || params.get("category") || "").trim(),
      query: (params.get("q") || "").trim(),
      format: (params.get("format") || "").trim(),
      sort: (params.get("sort") || "order").trim(),
      page: Math.max(1, parseInt(params.get("p") || "1", 10) || 1)
    };

    const layoutContainer = el("div", { className: "container" });
    const portalLayout = el("div", { className: "portal-layout" });
    const sidebarMount = el("div");
    const mainArea = el("section", { className: "portal-main" });

    const headingEl = el("h1", { className: "portal-heading" });
    const leadEl = el("p", { className: "portal-lead", text: t("sidebar.portalLead") });

    const searchInput = el("input", {
      id: "filter-search",
      type: "search",
      className: "search-input",
      value: state.query,
      placeholder: t("datasets.searchPlaceholder"),
      "aria-label": t("datasets.searchLabel")
    });

    const formatSelect = el("select", {
      id: "filter-format",
      className: "filter-select",
      "aria-label": t("datasets.formatLabel")
    }, [
      el("option", { value: "", text: t("datasets.allFormats") })
    ].concat(filterOptions.formats.map(function (fmt) {
      return el("option", { value: fmt, text: fmt, selected: state.format === fmt });
    })));

    const sortSelect = el("select", {
      id: "filter-sort",
      className: "filter-select",
      "aria-label": t("datasets.sortLabel")
    }, [
      el("option", { value: "order", text: t("datasets.sortOrder"), selected: state.sort === "order" }),
      el("option", { value: "latest", text: t("datasets.sortLatest"), selected: state.sort === "latest" }),
      el("option", { value: "title", text: t("datasets.sortTitle"), selected: state.sort === "title" }),
      el("option", { value: "size", text: t("datasets.sortSize"), selected: state.sort === "size" })
    ]);

    const toolbar = el("div", { className: "toolbar-row" }, [
      el("div", { className: "search-box" }, [
        el("span", { className: "search-box-icon" }, [createSearchIcon()]),
        searchInput
      ]),
      formatSelect,
      sortSelect
    ]);

    const resultsHeading = el("h2", { className: "results-heading" });
    const resetBtn = el("button", {
      type: "button",
      className: "btn btn-secondary btn-sm",
      text: t("datasets.resetFilters"),
      onClick: function () {
        state.program = "";
        state.query = "";
        state.format = "";
        state.sort = "order";
        state.page = 1;
        searchInput.value = "";
        formatSelect.value = "";
        sortSelect.value = "order";
        updateView();
      }
    });

    const resultsHeader = el("div", { className: "results-header" }, [resultsHeading, resetBtn]);
    const rowsWrap = el("div", { id: "results-wrap" });
    const paginationWrap = el("nav", { className: "pagination", "aria-label": "Pagination" });

    function syncUrl() {
      const next = new URLSearchParams();
      if (state.program) next.set("program", state.program);
      if (state.query) next.set("q", state.query);
      if (state.format) next.set("format", state.format);
      if (state.sort && state.sort !== "order") next.set("sort", state.sort);
      if (state.page > 1) next.set("p", String(state.page));
      const qs = next.toString();
      const targetUrl = qs ? "./?" + qs : "./";
      try {
        window.history.replaceState(null, "", targetUrl);
      } catch (e) {
        // Ignore history API restrictions
      }
    }

    function updateView() {
      syncUrl();

      sidebarMount.textContent = "";
      sidebarMount.appendChild(renderSidebar(state.program, function (newProg) {
        state.program = newProg;
        state.page = 1;
        updateView();
      }));

      headingEl.textContent = state.program ? getCategoryName(state.program) : t("sidebar.portalHeading");

      const filtered = window.KastleSearch.filterAndSort(
        allPublished,
        {
          query: state.query,
          program: state.program,
          format: state.format,
          sort: state.sort
        },
        getDatasetField
      );

      const hasActiveFilters = Boolean(state.program || state.query || state.format || state.sort !== "order");
      resetBtn.style.display = hasActiveFilters ? "inline-flex" : "none";

      const scopeTitle = state.program ? getCategoryName(state.program) : t("sidebar.allDatasets");
      resultsHeading.textContent = scopeTitle + " (" + filtered.length + ")";

      const totalPages = Math.max(1, Math.ceil(filtered.length / PAGE_SIZE));
      if (state.page > totalPages) state.page = totalPages;
      const start = (state.page - 1) * PAGE_SIZE;
      const pageItems = filtered.slice(start, start + PAGE_SIZE);

      rowsWrap.textContent = "";
      if (pageItems.length === 0) {
        rowsWrap.appendChild(el("div", { className: "empty-state" }, [
          el("h3", { className: "empty-state-title", text: t("datasets.emptyTitle") }),
          el("p", { className: "empty-state-desc", text: t("datasets.emptyDesc") }),
          el("button", {
            type: "button",
            className: "btn btn-secondary btn-sm",
            text: t("datasets.resetFilters"),
            onClick: function () {
              resetBtn.click();
            }
          })
        ]));
      } else {
        rowsWrap.appendChild(el("div", { className: "dataset-rows" }, pageItems.map(createDatasetRow)));
      }

      paginationWrap.textContent = "";
      if (totalPages > 1) {
        paginationWrap.appendChild(el("button", {
          type: "button",
          className: "page-btn",
          disabled: state.page <= 1,
          "aria-label": t("download.prevPage"),
          text: "‹",
          onClick: function () {
            if (state.page > 1) {
              state.page -= 1;
              updateView();
              window.scrollTo({ top: 0, behavior: "smooth" });
            }
          }
        }));

        for (let p = 1; p <= totalPages; p += 1) {
          (function (pageNum) {
            paginationWrap.appendChild(el("button", {
              type: "button",
              className: "page-btn" + (pageNum === state.page ? " is-active" : ""),
              "aria-current": pageNum === state.page ? "page" : null,
              text: String(pageNum),
              onClick: function () {
                state.page = pageNum;
                updateView();
                window.scrollTo({ top: 0, behavior: "smooth" });
              }
            }));
          })(p);
        }

        paginationWrap.appendChild(el("button", {
          type: "button",
          className: "page-btn",
          disabled: state.page >= totalPages,
          "aria-label": t("download.nextPage"),
          text: "›",
          onClick: function () {
            if (state.page < totalPages) {
              state.page += 1;
              updateView();
              window.scrollTo({ top: 0, behavior: "smooth" });
            }
          }
        }));
      }
    }

    searchInput.addEventListener("input", function () {
      state.query = searchInput.value;
      state.page = 1;
      updateView();
    });
    formatSelect.addEventListener("change", function () {
      state.format = formatSelect.value;
      state.page = 1;
      updateView();
    });
    sortSelect.addEventListener("change", function () {
      state.sort = sortSelect.value;
      state.page = 1;
      updateView();
    });

    mainArea.appendChild(headingEl);
    mainArea.appendChild(leadEl);
    const noticesBoard = renderNoticesBoard();
    if (noticesBoard) {
      mainArea.appendChild(noticesBoard);
    }
    mainArea.appendChild(toolbar);
    mainArea.appendChild(resultsHeader);
    mainArea.appendChild(rowsWrap);
    mainArea.appendChild(paginationWrap);

    portalLayout.appendChild(sidebarMount);
    portalLayout.appendChild(mainArea);
    layoutContainer.appendChild(portalLayout);
    root.appendChild(layoutContainer);

    updateView();
  }

  function renderDatasetDetail(root, params) {
    const id = params.get("id");
    const dataset = window.KastleDataset.findBySlug(id);

    const sidebarNode = renderSidebar(null, function (newCat) {
      window.location.href = buildPageUrl("catalog", newCat ? { program: newCat } : null);
    });

    const mainArea = el("section", { className: "portal-main" });

    if (!dataset) {
      document.title = t("detail.notFoundTitle") + " — KASTLE DATASET";
      mainArea.appendChild(el("div", { className: "empty-state" }, [
        el("h1", { className: "empty-state-title", text: t("detail.notFoundTitle") }),
        el("p", { className: "empty-state-desc", text: t("detail.notFoundDesc") }),
        el("a", { className: "btn btn-primary", href: "./", text: t("detail.backToDatasets") })
      ]));
    } else {
      const title = getDatasetField(dataset, "title") || dataset.id;
      const description = getDatasetField(dataset, "description") || t("detail.notProvided");

      document.title = title + " — KASTLE DATASET";

      const validProgramIds = window.KastleDataset.getCategories().map(function (c) { return c.id; });
      const datasetPrograms = window.KastleDataset.getDatasetPrograms(dataset).filter(function (pid) {
        return validProgramIds.indexOf(pid) !== -1;
      });
      const primaryProgram = datasetPrograms[0] || "";

      const releaseFormats = getReleaseFormats(dataset);
      const isArchive = isArchiveFormat(releaseFormats);

      const headerBadges = datasetPrograms.map(function (progId) {
        return el("span", { className: "badge badge-primary", text: getCategoryName(progId) });
      });
      headerBadges.push(el("span", { className: "badge", text: formatOrFallback(releaseFormats) }));
      headerBadges.push(el("span", { className: "badge", text: formatVersion(dataset.version) }));

      const detailIconCat = primaryProgram || dataset.category || "";
      const showDetailDesc = Boolean(description && description !== t("detail.notProvided") && !isSameText(title, description));

      const headerCard = el("div", { className: "card detail-header-card" }, [
        el("nav", { className: "breadcrumb", "aria-label": "Breadcrumb" }, [
          el("a", { className: "breadcrumb-back", href: "./", text: "← " + t("sidebar.allDatasets") }),
          primaryProgram ? el("span", { className: "breadcrumb-sep", text: "/" }) : null,
          primaryProgram
            ? el("a", {
                href: buildPageUrl("catalog", { program: primaryProgram }),
                text: getCategoryName(primaryProgram)
              })
            : null
        ]),
        el("div", { className: "dataset-badges detail-header-badges" }, headerBadges),
        el("div", { className: "detail-header-main" }, [
          el("div", { className: "detail-header-icon" }, [
            createCategoryIcon(detailIconCat, 40)
          ]),
          el("h1", { className: "portal-heading", text: title })
        ]),
        showDetailDesc ? el("p", { className: "portal-lead detail-header-desc", text: description }) : null
      ]);

      const hasCount =
        !isArchive &&
        ((dataset.rowCount !== null && dataset.rowCount !== undefined) ||
          (dataset.imageCount !== null && dataset.imageCount !== undefined));
      const countDisplay =
        dataset.rowCount !== null && dataset.rowCount !== undefined
          ? Number(dataset.rowCount).toLocaleString()
          : dataset.imageCount !== null && dataset.imageCount !== undefined
          ? Number(dataset.imageCount).toLocaleString()
          : "";

      const rows = [
        [
          t("sidebar.trainingPrograms"),
          datasetPrograms.length > 0 ? datasetPrograms.map(getCategoryName).join(", ") : t("detail.notProvided")
        ],
        [t("detail.fields.format"), formatOrFallback(releaseFormats)],
        [t("detail.fields.fileSize"), formatOrFallback(dataset.fileSize)]
      ];

      if (hasCount) {
        rows.push([t("detail.fields.count"), countDisplay]);
      }

      rows.push([t("detail.fields.version"), formatVersion(dataset.version)]);
      rows.push([t("detail.fields.updatedAt"), formatOrFallback(dataset.updatedAt)]);

      const infoCard = el("div", { className: "card" }, [
        el("h2", { className: "detail-section-title", text: t("detail.infoTitle") }),
        el("table", { className: "meta-table" }, [
          el("tbody", null, rows.map(function (row) {
            return el("tr", null, [
              el("th", { scope: "row", text: row[0] }),
              el("td", { text: row[1] })
            ]);
          }))
        ])
      ]);

      const downloadPanel = window.KastleDownload.renderDownloadPanel(dataset, el, t);

      mainArea.appendChild(headerCard);
      mainArea.appendChild(el("div", { className: "detail-grid" }, [infoCard, downloadPanel]));
    }

    root.appendChild(el("div", { className: "container" }, [
      el("div", { className: "portal-layout" }, [sidebarNode, mainArea])
    ]));
  }

  function init() {
    const lang = window.KastleI18n.getCurrentLang();

    Promise.all([
      window.KastleI18n.load(lang),
      window.KastleDataset.loadAll()
    ]).then(function () {
      window.KastleI18n.applyStaticTranslations();
      window.KastleI18n.initSwitcher(document.getElementById("lang-select"));

      const root = document.getElementById("main-content");
      if (!root) return;

      const params = getParams();
      const page = (params.get("page") || "catalog").toLowerCase();
      root.textContent = "";

      if (page === "dataset") {
        renderDatasetDetail(root, params);
      } else {
        renderCatalogWorkspace(root, params);
      }
    });
  }

  document.addEventListener("DOMContentLoaded", init);
})();
