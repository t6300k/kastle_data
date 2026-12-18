/* KASTLE Global Dataset Portal - Release Download & Integrity UI Module (Phase 4) */

(function (global) {
  "use strict";

  function isValidReleaseUrl(url) {
    if (global.KastleDataset && typeof global.KastleDataset.isValidHttpsUrl === "function") {
      return global.KastleDataset.isValidHttpsUrl(url);
    }
    if (!url || typeof url !== "string") return false;
    try {
      return new URL(url).protocol === "https:";
    } catch (e) {
      return false;
    }
  }

  function createDownloadIcon() {
    const svgNS = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(svgNS, "svg");
    svg.setAttribute("width", "16");
    svg.setAttribute("height", "16");
    svg.setAttribute("viewBox", "0 0 20 20");
    svg.setAttribute("fill", "none");
    svg.setAttribute("aria-hidden", "true");

    const path = document.createElementNS(svgNS, "path");
    path.setAttribute("d", "M10 3V13M10 13L6 9M10 13L14 9M4 16H16");
    path.setAttribute("stroke", "currentColor");
    path.setAttribute("stroke-width", "1.8");
    path.setAttribute("stroke-linecap", "round");
    path.setAttribute("stroke-linejoin", "round");
    svg.appendChild(path);
    return svg;
  }

  function copyToClipboard(text, buttonEl, t) {
    const onCopied = function () {
      const original = t("download.copySha");
      buttonEl.textContent = t("download.copied");
      setTimeout(function () {
        buttonEl.textContent = original;
      }, 1800);
    };

    if (navigator.clipboard && navigator.clipboard.writeText) {
      navigator.clipboard.writeText(text).then(onCopied).catch(function () {});
    } else {
      const area = document.createElement("textarea");
      area.value = text;
      area.setAttribute("readonly", "");
      area.style.position = "absolute";
      area.style.left = "-9999px";
      document.body.appendChild(area);
      area.select();
      try {
        document.execCommand("copy");
        onCopied();
      } catch (e) {
        // Ignore copy failure
      }
      document.body.removeChild(area);
    }
  }

  function createRowDownloadButton(dataset, detailUrl, el, t) {
    const files = Array.isArray(dataset.files) ? dataset.files : [];
    const isSplit = Boolean(dataset.splitArchive) || files.length > 1;

    if (isSplit) {
      return el("a", { className: "btn btn-primary", href: detailUrl + "#download-section" }, [
        createDownloadIcon(),
        el("span", { text: t("download.splitDownload") })
      ]);
    }

    if (files.length === 1 && isValidReleaseUrl(files[0].url)) {
      return el("a", {
        className: "btn btn-primary",
        href: files[0].url,
        target: "_blank",
        rel: "noopener noreferrer",
        download: files[0].name || ""
      }, [
        createDownloadIcon(),
        el("span", { text: t("download.button") })
      ]);
    }

    return el("a", {
      className: "btn btn-secondary",
      href: detailUrl + "#download-section",
      title: t("detail.downloadPreparingTitle")
    }, [
      createDownloadIcon(),
      el("span", { text: t("download.preparing") })
    ]);
  }

  function renderFileItem(file, index, isSplit, el, t) {
    const rawUrl = file && typeof file.url === "string" ? file.url.trim() : "";
    const hasUrl = rawUrl.length > 0;
    const validUrl = hasUrl && isValidReleaseUrl(rawUrl);
    const fileName = (file && file.name) || "file-" + (index + 1);
    const fileSize = (file && file.size) || t("detail.notProvided");
    const sha256 = file && typeof file.sha256 === "string" ? file.sha256.trim() : "";

    const children = [
      el("div", { className: "release-file-head" }, [
        el("span", {
          className: "release-file-name",
          text: (isSplit ? (index + 1) + ". " : "") + fileName
        }),
        el("span", { className: "release-file-size", text: fileSize })
      ])
    ];

    if (validUrl) {
      children.push(
        el("a", {
          className: "btn btn-primary btn-sm",
          href: rawUrl,
          target: "_blank",
          rel: "noopener noreferrer",
          download: fileName,
          style: "width: 100%;"
        }, [
          createDownloadIcon(),
          el("span", { text: t("download.button") })
        ])
      );
    } else if (hasUrl && !validUrl) {
      children.push(
        el("div", { className: "notice-box notice-danger", text: t("download.invalidUrlWarning") })
      );
    } else {
      children.push(
        el("button", {
          type: "button",
          className: "btn btn-disabled btn-sm",
          disabled: true,
          style: "width: 100%;",
          text: t("detail.downloadNotAvailable")
        })
      );
    }

    if (sha256) {
      const copyBtn = el("button", {
        type: "button",
        className: "btn btn-secondary btn-sm",
        text: t("download.copySha"),
        onClick: function () {
          copyToClipboard(sha256, copyBtn, t);
        }
      });
      children.push(
        el("div", { className: "sha-row" }, [
          el("code", { className: "sha-code", title: sha256, text: "SHA-256: " + sha256 }),
          copyBtn
        ])
      );
    } else {
      children.push(
        el("div", {
          style: "font-size: 0.78rem; color: var(--color-text-secondary);",
          text: t("download.shaNotProvided")
        })
      );
    }

    return el("div", { className: "release-file-item" }, children);
  }

  function renderDownloadPanel(dataset, el, t) {
    const files = Array.isArray(dataset.files) ? dataset.files : [];
    const isSplit = Boolean(dataset.splitArchive) || files.length > 1;
    const anyValidUrl = files.some(function (f) {
      return f && isValidReleaseUrl(f.url);
    });

    const panelChildren = [
      el("h2", { className: "detail-section-title", text: t("detail.downloadTitle") })
    ];

    if (dataset.releaseTag) {
      panelChildren.push(
        el("div", { style: "margin-bottom: 12px; font-size: 0.84rem; color: var(--color-text-secondary);" }, [
          el("strong", { text: t("download.releaseTagLabel") + ": " }),
          el("code", { text: dataset.releaseTag })
        ])
      );
    }

    if (dataset.license === "VERIFY_BEFORE_PUBLISH" || dataset.source === "VERIFY_BEFORE_PUBLISH") {
      panelChildren.push(
        el("div", {
          className: "notice-box",
          style: "margin-bottom: 12px;",
          text: t("download.verifyLicenseNotice")
        })
      );
    }

    if (files.length === 0) {
      panelChildren.push(
        el("div", { className: "notice-box", text: t("download.emptyFilesNotice") })
      );
    } else {
      if (!anyValidUrl) {
        panelChildren.push(
          el("div", { className: "notice-box", style: "margin-bottom: 12px;" }, [
            el("strong", { text: t("detail.downloadPreparingTitle") }),
            el("p", { style: "margin: 4px 0 0;", text: t("detail.downloadPreparingDesc") })
          ])
        );
      }

      panelChildren.push(
        el("div", {
          style: "font-size: 0.85rem; font-weight: 700; color: var(--color-secondary); margin-top: 4px;",
          text: t("download.fileListTitle") + " (" + files.length + ")"
        })
      );

      panelChildren.push(
        el(
          "div",
          { className: "release-file-list" },
          files.map(function (file, idx) {
            return renderFileItem(file, idx, isSplit, el, t);
          })
        )
      );
    }

    if (isSplit && typeof global.KastleDownload.renderSplitGuide === "function") {
      const guideNode = global.KastleDownload.renderSplitGuide(dataset, el, t);
      if (guideNode) {
        panelChildren.push(guideNode);
      }
    }

    return el("aside", { id: "download-section", className: "card" }, panelChildren);
  }

  function createCommandBox(label, command, el, t) {
    const copyBtn = el("button", {
      type: "button",
      className: "cmd-copy-btn",
      text: t("split.copyCmd"),
      onClick: function () {
        const original = t("split.copyCmd");
        const done = function () {
          copyBtn.textContent = t("split.copiedCmd");
          setTimeout(function () {
            copyBtn.textContent = original;
          }, 1800);
        };
        if (navigator.clipboard && navigator.clipboard.writeText) {
          navigator.clipboard.writeText(command).then(done).catch(function () {});
        } else {
          const area = document.createElement("textarea");
          area.value = command;
          area.setAttribute("readonly", "");
          area.style.position = "absolute";
          area.style.left = "-9999px";
          document.body.appendChild(area);
          area.select();
          try {
            document.execCommand("copy");
            done();
          } catch (e) {}
          document.body.removeChild(area);
        }
      }
    });

    return el("div", { className: "cmd-box" }, [
      el("div", { className: "cmd-box-head" }, [
        el("span", { text: label }),
        copyBtn
      ]),
      el("pre", { className: "cmd-pre", text: command })
    ]);
  }

  function renderSplitGuide(dataset, el, t) {
    const split = dataset.splitArchive || {};
    const files = Array.isArray(dataset.files) ? dataset.files : [];
    const partNames = files.map(function (f, i) {
      return (f && f.name) || (dataset.slug + ".part0" + (i + 1));
    });
    const originalFile = split.originalFileName || dataset.slug + ".zip";
    const method = split.method || "binary-split";

    const children = [
      el("h3", { className: "split-guide-title", text: t("split.title") }),
      el("p", { className: "split-guide-summary", text: t("split.summary") }),
      el("div", { className: "split-stats" }, [
        el("div", { className: "split-stat-box" }, [
          el("span", { className: "split-stat-label", text: t("split.originalSize") }),
          el("span", { className: "split-stat-val", text: split.originalSize || dataset.fileSize || t("detail.notProvided") })
        ]),
        el("div", { className: "split-stat-box" }, [
          el("span", { className: "split-stat-label", text: t("split.partCount") }),
          el("span", { className: "split-stat-val", text: String(files.length) })
        ])
      ])
    ];

    if (split.requiredDiskSpace) {
      children.push(
        el("div", { className: "split-stat-box" }, [
          el("span", { className: "split-stat-label", text: t("split.diskSpace") }),
          el("span", { className: "split-stat-val", text: split.requiredDiskSpace })
        ])
      );
    }

    children.push(el("p", { className: "split-step", text: t("split.stepOrder") }));
    children.push(el("p", { className: "split-step", text: t("split.stepRestore") }));

    if (method === "7z-split") {
      children.push(el("div", { className: "notice-box", text: t("split.sevenZipNote") }));
    } else {
      const winCmd = "copy /b " + partNames.join("+") + " " + originalFile;
      const prefix = partNames[0] ? partNames[0].replace(/\.part\d+$/i, ".part*") : dataset.slug + ".part*";
      const unixCmd = "cat " + prefix + " > " + originalFile;

      children.push(createCommandBox(t("split.windowsLabel"), winCmd, el, t));
      children.push(createCommandBox(t("split.unixLabel"), unixCmd, el, t));
    }

    const auxLinks = [];
    if (split.restoreScriptUrl && isValidReleaseUrl(split.restoreScriptUrl)) {
      auxLinks.push(
        el("a", {
          className: "btn btn-secondary btn-sm",
          href: split.restoreScriptUrl,
          target: "_blank",
          rel: "noopener noreferrer",
          download: split.restoreScriptName || "RESTORE-WINDOWS.bat",
          text: t("split.downloadBat")
        })
      );
    }
    if (split.checksumFileUrl && isValidReleaseUrl(split.checksumFileUrl)) {
      auxLinks.push(
        el("a", {
          className: "btn btn-secondary btn-sm",
          href: split.checksumFileUrl,
          target: "_blank",
          rel: "noopener noreferrer",
          download: split.checksumFileName || "SHA256SUMS.txt",
          text: t("split.downloadSums")
        })
      );
    }
    if (auxLinks.length > 0) {
      children.push(el("div", { className: "split-aux-links" }, auxLinks));
    }

    children.push(el("p", { className: "split-step", text: t("split.stepVerify") }));
    const verifyCmd =
      "# Windows\ncertutil -hashfile " +
      originalFile +
      " SHA256\n\n# macOS\nshasum -a 256 " +
      originalFile +
      "\n\n# Linux\nsha256sum " +
      originalFile;
    children.push(createCommandBox("SHA-256", verifyCmd, el, t));

    if (split.originalSha256) {
      const copyOrigBtn = el("button", {
        type: "button",
        className: "btn btn-secondary btn-sm",
        text: t("download.copySha"),
        onClick: function () {
          copyToClipboard(split.originalSha256, copyOrigBtn, t);
        }
      });
      children.push(
        el("div", { className: "sha-row" }, [
          el("code", {
            className: "sha-code",
            title: split.originalSha256,
            text: t("split.originalShaLabel") + ": " + split.originalSha256
          }),
          copyOrigBtn
        ])
      );
    }

    return el("section", { className: "split-guide", "aria-label": t("split.title") }, children);
  }

  global.KastleDownload = {
    isValidReleaseUrl: isValidReleaseUrl,
    createRowDownloadButton: createRowDownloadButton,
    renderDownloadPanel: renderDownloadPanel,
    renderSplitGuide: renderSplitGuide
  };
})(window);
