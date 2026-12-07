(() => {
  "use strict";

  const REPO = "neko233-com/wang";
  const API = `https://api.github.com/repos/${REPO}/releases?per_page=30`;
  const CACHE_KEY = "wang.releases.v1";
  const MIRROR_KEY = "wang.mirror.v1";
  const FALLBACK_VERSION = "v1.0.0";

  const TARGETS = {
    windows: {
      x64: "x86_64-pc-windows-msvc",
      arm64: "aarch64-pc-windows-msvc",
    },
    macos: {
      x64: "x86_64-apple-darwin",
      arm64: "aarch64-apple-darwin",
    },
    linux: {
      x64: "x86_64-unknown-linux-musl",
      arm64: "aarch64-unknown-linux-musl",
    },
  };
  const PLATFORM_LABEL = { windows: "Windows", macos: "macOS", linux: "Linux" };
  const MIRRORS = {
    github: { label: "GitHub 直连", prefix: "" },
    ghfast: { label: "ghfast.top", prefix: "https://ghfast.top/" },
    ghproxy: { label: "gh-proxy.com", prefix: "https://gh-proxy.com/" },
  };

  const initialOS = detectOS();
  const state = {
    os: initialOS,
    arch: detectArch(initialOS),
    version: FALLBACK_VERSION,
    releases: [],
    release: null,
    asset: null,
    mirror: localStorage.getItem(MIRROR_KEY) || "auto",
    resolvedMirror: "github",
    probeToken: 0,
    loading: true,
  };

  const $ = (sel) => document.querySelector(sel);
  const $$ = (sel) => Array.from(document.querySelectorAll(sel));
  const fmtBytes = (n) => {
    if (!Number.isFinite(n) || n <= 0) return "—";
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
    return `${(n / 1024 / 1024).toFixed(1)} MB`;
  };
  const normalizeVersion = (tag) => String(tag || "").replace(/^v/, "");
  const displayVersion = (tag) => `v${normalizeVersion(tag)}`;

  function detectOS() {
    const ua = navigator.userAgent || "";
    const platform = (navigator.userAgentData && navigator.userAgentData.platform) || navigator.platform || "";
    if (/Win/i.test(platform) || /Windows/i.test(ua)) return "windows";
    if (/Mac/i.test(platform) || /Mac OS X/i.test(ua)) return "macos";
    return "linux";
  }

  function detectArch(os = detectOS()) {
    const ua = navigator.userAgent || "";
    const arch = (navigator.userAgentData && navigator.userAgentData.architecture) || "";
    if (/arm64|aarch64/i.test(arch) || /ARM64|aarch64/i.test(ua)) return "arm64";
    if (os === "macos") return "arm64";
    return "x64";
  }

  function releaseAssets(release) {
    return (release.assets || []).map((asset) => {
      const m = /^wang-(v?\d+\.\d+\.\d+)-(.+?)\.(msi|zip|tar\.gz)$/.exec(asset.name);
      if (!m) return null;
      return { ...asset, version: `v${normalizeVersion(m[1])}`, target: m[2], ext: m[3] };
    }).filter(Boolean);
  }

  function assetFor(os, arch, release) {
    if (!release) return null;
    const target = TARGETS[os] && TARGETS[os][arch];
    if (!target) return null;
    return releaseAssets(release).find((asset) => asset.target === target) || null;
  }

  function hasAssetFor(os, arch) {
    return Boolean(assetFor(os, arch, state.release));
  }

  function preferredArch(os, desired) {
    if (hasAssetFor(os, desired)) return desired;
    if (hasAssetFor(os, "x64")) return "x64";
    return desired;
  }

  function releaseFor(tag) {
    return state.releases.find((r) => r.tag_name === tag || r.tag === tag) || null;
  }

  function currentAssetUrl(asset, mirrorKey = state.resolvedMirror) {
    if (!asset) return "";
    const m = MIRRORS[mirrorKey] || MIRRORS.github;
    return `${m.prefix}${asset.browser_download_url}`;
  }

  function setMirrorStatus(message, kind = "") {
    const el = $("#mirrorStatus");
    if (!el) return;
    el.textContent = message;
    el.className = `mirror-status ${kind}`.trim();
  }

  function normalizeReleases(data) {
    return (Array.isArray(data) ? data : [])
      .filter((r) => !r.draft)
      .map((r) => ({ ...r, version: displayVersion(r.tag_name) }))
      .filter((r) => releaseAssets(r).length > 0 || r.tag_name);
  }

  async function fetchStaticReleases() {
    const res = await fetch("releases.json", { cache: "no-store" });
    if (!res.ok) throw new Error(`releases.json ${res.status}`);
    return normalizeReleases(await res.json());
  }

  async function loadReleases() {
    const cached = readCache();
    if (cached) {
      state.releases = cached;
      state.loading = false;
      hydrateVersions();
    }
    try {
      const res = await fetch(API, { headers: { Accept: "application/vnd.github+json" } });
      if (!res.ok) throw new Error(`GitHub API ${res.status}`);
      const data = await res.json();
      const releases = normalizeReleases(data);
      if (!releases.length) throw new Error("no releases");
      state.releases = releases;
      state.loading = false;
      writeCache(releases);
      hydrateVersions();
    } catch (err) {
      try {
        const releases = await fetchStaticReleases();
        if (releases.length) {
          state.releases = releases;
          state.loading = false;
          writeCache(releases);
          hydrateVersions();
          setMirrorStatus("GitHub API 不可读，使用站点缓存的版本列表", "warn");
          return;
        }
      } catch { /* no static manifest either */ }
      state.loading = false;
      if (!state.releases.length) {
        state.releases = [{ tag_name: FALLBACK_VERSION, version: FALLBACK_VERSION, assets: [], fallback: true }];
        hydrateVersions();
        setMirrorStatus("Release 列表暂不可读，发布后自动出现", "err");
      }
    }
  }

  function readCache() {
    try {
      const raw = localStorage.getItem(CACHE_KEY);
      if (!raw) return null;
      const parsed = JSON.parse(raw);
      if (!parsed || !Array.isArray(parsed.releases) || Date.now() - parsed.at > 10 * 60 * 1000) return null;
      return parsed.releases;
    } catch { return null; }
  }

  function writeCache(releases) {
    try { localStorage.setItem(CACHE_KEY, JSON.stringify({ at: Date.now(), releases })); } catch { /* ignore */ }
  }

  function hydrateVersions() {
    const select = $("#versionSelect");
    const tags = state.releases.map((r) => r.tag_name);
    const latest = state.releases[0] ? state.releases[0].tag_name : FALLBACK_VERSION;
    state.version = tags.includes(state.version) ? state.version : latest;
    if (select) {
      select.innerHTML = tags.map((tag) => {
        const r = state.releases.find((x) => x.tag_name === tag);
        const suffix = r && r.fallback ? " · 待发布" : (r && r.tag_name === latest ? " · latest" : "");
        return `<option value="${escapeAttr(tag)}">${escapeHtml(displayVersion(tag))}${suffix}</option>`;
      }).join("");
      select.value = state.version;
    }
    const header = $("#headerVersion");
    if (header) header.innerHTML = `<span class="dot"></span> ${escapeHtml(displayVersion(state.version))}`;
    const footer = $("#footerVersion");
    if (footer) footer.textContent = displayVersion(state.version);
    syncRelease();
  }

  function syncRelease() {
    state.release = releaseFor(state.version) || state.releases[0] || null;
    state.arch = preferredArch(state.os, state.arch);
    state.asset = assetFor(state.os, state.arch, state.release);
    syncArchControls();
    renderDownload();
    renderHero();
    renderAssets();
    scheduleProbe();
  }

  function syncArchControls() {
    $$(".arch").forEach((btn) => btn.classList.toggle("active", btn.dataset.arch === state.arch));
    const archSelect = $("#archSelect");
    if (archSelect) {
      Array.from(archSelect.options).forEach((opt) => {
        opt.disabled = opt.value === "arm64" && !hasAssetFor(state.os, "arm64");
      });
      archSelect.value = state.arch;
    }
  }

  function renderDownload() {
    const osLabel = PLATFORM_LABEL[state.os];
    const archLabel = state.arch;
    const release = state.release;
    const asset = state.asset;
    const title = $("#dlTitle");
    const meta = $("#dlMeta");
    const kicker = $("#dlKicker");
    const btn = $("#downloadBtn");

    if (kicker) kicker.textContent = `${osLabel.toUpperCase()} · ${archLabel.toUpperCase()}`;
    if (title) title.textContent = `wang ${displayVersion(state.version)}`;

    if (!release || release.fallback || !asset) {
      if (meta) {
        meta.textContent = release && release.fallback
          ? "第一个公开版本正在走发布门禁；发布后这里会自动出现下载。"
          : `${osLabel} ${archLabel} 暂无对应产物，请选择其他架构或从 Releases 获取。`;
      }
      if (btn) {
        btn.classList.add("disabled");
        btn.href = `https://github.com/${REPO}/releases`;
        btn.target = "_blank";
        btn.rel = "noreferrer";
        btn.querySelector("span").textContent = "查看 Releases";
      }
      return;
    }

    if (meta) {
      meta.textContent = `${fmtBytes(asset.size)} · ${asset.name} · SHA256SUMS 随 Release 提供`;
    }
    if (btn) {
      btn.classList.remove("disabled");
      btn.href = currentAssetUrl(asset);
      btn.target = "_blank";
      btn.rel = "noreferrer";
      btn.querySelector("span").textContent = "下载";
    }
    setMirrorStatus(state.mirror === "auto" ? "自动测速中…" : `手动 · ${MIRRORS[state.mirror].label}`);
  }

  function renderHero() {
    const meta = $("#heroDownloadMeta");
    const btn = $("#heroDownloadBtn");
    const install = $("#heroInstall");
    if (meta) meta.textContent = `${PLATFORM_LABEL[state.os]} · ${state.arch}`;
    if (btn) {
      if (state.asset) {
        btn.href = currentAssetUrl(state.asset);
        btn.target = "_blank";
        btn.rel = "noreferrer";
        btn.querySelector(".btn-label").textContent = "下载 Wang";
      } else {
        btn.href = "#download";
        btn.removeAttribute("target");
        btn.removeAttribute("rel");
        btn.querySelector(".btn-label").textContent = "查看下载";
      }
    }
    if (install) {
      install.textContent = state.os === "windows"
        ? 'powershell -NoProfile -ExecutionPolicy Bypass -Command "irm https://wang.neko233.com/install.ps1 -OutFile install.ps1; .\\install.ps1"'
        : "curl -fsSL https://wang.neko233.com/install.sh | sh";
    }
  }

  function renderAssets() {
    const list = $("#assetList");
    if (!list) return;
    const filter = ($("#assetFilter") && $("#assetFilter").value) || "all";
    const rows = [];
    for (const release of state.releases) {
      for (const asset of releaseAssets(release)) {
        const platform = Object.entries(TARGETS).find(([, map]) => Object.values(map).includes(asset.target));
        const platformKey = platform ? platform[0] : "wasm";
        if (filter !== "all" && filter !== platformKey) continue;
        rows.push({ release, asset, platform: platformKey });
      }
    }
    if (!rows.length) {
      list.innerHTML = `<p class="asset-empty">${state.loading ? "正在读取 Release 列表…" : "暂无可列出的产物。发布完成后会自动出现。"}</p>`;
      return;
    }
    list.innerHTML = rows.map(({ release, asset, platform }) => {
      const url = currentAssetUrl(asset);
      return `<div class="asset-row">
        <span class="platform">${escapeHtml(displayVersion(release.tag_name))} · ${platform === "wasm" ? "Wasm" : PLATFORM_LABEL[platform]}</span>
        <span class="size">${fmtBytes(asset.size)}</span>
        <span class="kind">${escapeHtml(asset.name.split(".").pop())}</span>
        <a href="${escapeAttr(url)}" target="_blank" rel="noreferrer">下载 ↗</a>
      </div>`;
    }).join("");
  }

  function scheduleProbe() {
    const token = ++state.probeToken;
    if (state.mirror !== "auto" || !state.asset) {
      state.resolvedMirror = state.mirror === "auto" ? "github" : state.mirror;
      if (state.asset) {
        const btn = $("#downloadBtn");
        if (btn) btn.href = currentAssetUrl(state.asset);
        const hero = $("#heroDownloadBtn");
        if (hero && hero.querySelector(".btn-label").textContent === "下载 Wang") hero.href = currentAssetUrl(state.asset);
      }
      if (state.asset) setMirrorStatus(`手动 · ${MIRRORS[state.mirror].label}`, "ok");
      return;
    }
    setMirrorStatus("自动测速中…");
    const url = state.asset.browser_download_url;
    const keys = ["github", "ghfast", "ghproxy"];
    Promise.all(keys.map(async (key) => {
      const started = performance.now();
      await probe(`${MIRRORS[key].prefix}${url}`, 3600);
      return { key, ms: Math.round(performance.now() - started) };
    })).then((results) => {
      if (token !== state.probeToken) return;
      results.sort((a, b) => a.ms - b.ms);
      state.resolvedMirror = results[0].key;
      localStorage.setItem(MIRROR_KEY, state.mirror);
      const btn = $("#downloadBtn");
      if (btn && state.asset) btn.href = currentAssetUrl(state.asset);
      const hero = $("#heroDownloadBtn");
      if (hero && state.asset && hero.querySelector(".btn-label").textContent === "下载 Wang") {
        hero.href = currentAssetUrl(state.asset);
      }
      setMirrorStatus(`自动 · ${MIRRORS[state.resolvedMirror].label} · ${results[0].ms}ms`, "ok");
    }).catch(() => {
      if (token !== state.probeToken) return;
      state.resolvedMirror = "github";
      setMirrorStatus("自动 · GitHub 直连（镜像探测超时）", "err");
    });
  }

  function probe(url, timeout) {
    return new Promise((resolve, reject) => {
      const ctrl = new AbortController();
      const timer = setTimeout(() => { ctrl.abort(); reject(new Error("timeout")); }, timeout);
      fetch(url, { method: "HEAD", mode: "no-cors", cache: "no-store", signal: ctrl.signal })
        .then(() => { clearTimeout(timer); resolve(); })
        .catch((err) => { clearTimeout(timer); reject(err); });
    });
  }

  function selectOS(os, source) {
    if (!TARGETS[os]) return;
    state.os = os;
    state.arch = preferredArch(os, state.arch);
    $$(".os-tab").forEach((tab) => {
      const active = tab.dataset.os === os;
      tab.classList.toggle("active", active);
      tab.setAttribute("aria-selected", active ? "true" : "false");
    });
    syncArchControls();
    syncRelease();
    if (source === "hero") {
      // Keep hero and download panel in lockstep.
    }
  }

  function selectArch(arch) {
    state.arch = arch;
    $$(".arch").forEach((btn) => btn.classList.toggle("active", btn.dataset.arch === arch));
    const archSelect = $("#archSelect");
    if (archSelect) archSelect.value = arch;
    syncRelease();
  }

  function bindUI() {
    $$(".os-tab").forEach((tab) => tab.addEventListener("click", () => selectOS(tab.dataset.os, tab.closest("#heroDownload") ? "hero" : "panel")));
    $$(".arch").forEach((btn) => btn.addEventListener("click", () => selectArch(btn.dataset.arch)));

    const archSelect = $("#archSelect");
    if (archSelect) archSelect.addEventListener("change", () => selectArch(archSelect.value));

    const versionSelect = $("#versionSelect");
    if (versionSelect) versionSelect.addEventListener("change", () => {
      state.version = versionSelect.value;
      syncRelease();
    });

    const mirrorSelect = $("#mirrorSelect");
    if (mirrorSelect) {
      mirrorSelect.value = state.mirror;
      mirrorSelect.addEventListener("change", () => {
        state.mirror = mirrorSelect.value;
        localStorage.setItem(MIRROR_KEY, state.mirror);
        scheduleProbe();
      });
    }

    const filter = $("#assetFilter");
    if (filter) filter.addEventListener("change", renderAssets);

    const navToggle = $("#navToggle");
    const nav = $(".nav");
    if (navToggle && nav) navToggle.addEventListener("click", () => {
      const open = nav.classList.toggle("open");
      navToggle.setAttribute("aria-expanded", open ? "true" : "false");
    });
    $$(".nav a").forEach((a) => a.addEventListener("click", () => nav && nav.classList.remove("open")));

    const header = $(".site-header");
    const onScroll = () => header && header.classList.toggle("scrolled", window.scrollY > 16);
    onScroll();
    window.addEventListener("scroll", onScroll, { passive: true });

    $$(".copy-btn").forEach((btn) => btn.addEventListener("click", async () => {
      const target = $(btn.dataset.copy);
      if (!target) return;
      const text = target.textContent.trim();
      try {
        await navigator.clipboard.writeText(text);
      } catch {
        const ta = document.createElement("textarea");
        ta.value = text; document.body.appendChild(ta); ta.select();
        document.execCommand("copy"); ta.remove();
      }
      const old = btn.textContent;
      btn.textContent = "已复制";
      setTimeout(() => { btn.textContent = old; }, 1600);
    }));

    // Code tabs
    $$(".file-tab").forEach((tab) => tab.addEventListener("click", () => {
      $$(".file-tab").forEach((t) => t.classList.remove("active"));
      tab.classList.add("active");
      const which = tab.dataset.file;
      $("#codePlayer").classList.toggle("hidden", which !== "player");
      $("#codeServer").classList.toggle("hidden", which !== "server");
      const term = $("#terminalLines");
      if (!term) return;
      if (which === "server") {
        term.innerHTML = `<span class="t-dim">[wang] watching 2 module(s)</span>
<span class="t-out">room=lobby gen=1</span>
<span class="t-out">room=lobby gen=1</span>
<span class="t-hot">[wanglib] unload old + install new: app v0.2.0 (2 module(s)) in 1 ms</span>
<span class="t-out">room=boss-room gen=1</span>
<span class="t-cursor">▊</span>`;
      } else {
        term.innerHTML = `<span class="t-dim">[wang] watching 1 module(s)</span>
<span class="t-out">buff -> 200</span>
<span class="t-out">kind class = type</span>
<span class="t-out">method command = buff</span>
<span class="t-cursor">▊</span>`;
      }
    }));

    // Reveal on scroll
    if ("IntersectionObserver" in window) {
      const io = new IntersectionObserver((entries) => {
        entries.forEach((entry) => {
          if (entry.isIntersecting) { entry.target.classList.add("in"); io.unobserve(entry.target); }
        });
      }, { threshold: .12, rootMargin: "0px 0px -40px 0px" });
      $$(".reveal").forEach((el) => io.observe(el));
    } else {
      $$(".reveal").forEach((el) => el.classList.add("in"));
    }
  }

  function escapeHtml(s) {
    return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  }
  function escapeAttr(s) { return escapeHtml(s); }

  async function init() {
    bindUI();
    selectOS(state.os, "init");
    await loadReleases();
    // loadReleases hydrates and syncs; run again after bind in case cache path skipped.
    if (!state.version) hydrateVersions();
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", init);
  else init();
})();
