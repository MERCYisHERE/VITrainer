/* VISE Manager — GTA VI / vise.website Companion Controller */
(() => {
  "use strict";

  const PAGES = ["play", "mods", "profiles", "config", "logs"];

  const ONBOARDING_STEPS = [
    {
      kicker: "STEP 1 OF 3",
      title: "Connect your GTA VI runner",
      desc: "Select your VIctory/Bogdy, VODKA, Darner, ReVictory, or custom GTA VI runner folder. Existing mods, scripts, and vise.ini stay intact.",
      cta: "Select Runner Folder",
      action: "add",
    },
    {
      kicker: "STEP 2 OF 3",
      title: "One-click verified VISE updates",
      desc: "VISE Manager checks GitHub releases, verifies SHA-256 checksums, backs up existing files, and updates core DLLs safely without touching your mods.",
      cta: "Check Latest Release",
      action: "check",
    },
    {
      kicker: "STEP 3 OF 3",
      title: "Drop mods anywhere & play",
      desc: "Drag any .asi plugin, .luau script, .dgtex texture, XML preset, or .zip archive right onto this window to install it into your active runner.",
      cta: "Select Runner Folder",
      action: "add",
    },
  ];

  const state = {
    data: null,
    page: "play",
    inputMode: "keyboard", // "keyboard" | "xbox" | "ps"
    gpFocused: null,
    onboardingStep: 0,
    mods: { plugins: [], scripts: [], assets: [] },
    modsFilter: "all",
    modsQuery: "",
    modsView: "installed",
    installedScroll: 0,
    hubScroll: 0,
    profilesView: "profiles",
    selectedProfile: "",
    expandedBuilds: new Set(),
    showEmpty: false,
    libraryRequest: 0,
    libraryBusy: false,
    libraryStatusTimer: null,
    libraryBar: null,
    library: { profiles: [], active: "", builds: [], vault: [], warnings: [] },
    modsExpanded: new Set(),
    hub: {
      loading: false,
      error: "",
      updates: {},
      installed: [],
      hubUrl: "https://vise.website",
      items: [],
      page: 1,
      pages: 1,
      total: 0,
      category: "",
      sort: "trending",
      installingSlug: "",
    },
    hubSearchTimer: null,
    presets: { presets: [], conflicts: [] },
    conflictsExpanded: false,
    config: null,
    configSubtab: "guided",
    guidedDraft: {},
    rawDraft: "",
    configDirty: false,
    logs: { exists: false, path: "", lines: [], summary: {} },
    logsLevel: "ALL",
    logsQuery: "",
    logsLive: false,
    logsTimer: null,
    dragDepth: 0,
    uiSounds: localStorage.getItem("vise_ui_sounds") !== "0",
  };

  let audioCtx = null;

  function tickSound(pitch = 500) {
    if (!state.uiSounds) return;
    try {
      const Ctx = window.AudioContext || window.webkitAudioContext;
      if (!Ctx) return;
      if (!audioCtx) audioCtx = new Ctx();
      if (audioCtx.state === "suspended") audioCtx.resume();
      const osc = audioCtx.createOscillator();
      const gain = audioCtx.createGain();
      osc.type = "triangle";
      osc.frequency.setValueAtTime(pitch, audioCtx.currentTime);
      osc.frequency.exponentialRampToValueAtTime(pitch * 0.55, audioCtx.currentTime + 0.022);
      gain.gain.setValueAtTime(0.026, audioCtx.currentTime);
      gain.gain.exponentialRampToValueAtTime(0.0001, audioCtx.currentTime + 0.022);
      osc.connect(gain);
      gain.connect(audioCtx.destination);
      osc.start();
      osc.stop(audioCtx.currentTime + 0.022);
    } catch (_) {}
  }

  const $ = (sel) => document.querySelector(sel);
  const $$ = (sel) => Array.from(document.querySelectorAll(sel));

  function tauriInvoke() {
    return window.__TAURI__ && window.__TAURI__.core && typeof window.__TAURI__.core.invoke === "function"
      ? window.__TAURI__.core.invoke
      : null;
  }

  function api() {
    return window.pywebview && window.pywebview.api ? window.pywebview.api : null;
  }

  async function callApi(method, ...args) {
    const invoke = tauriInvoke();
    if (invoke) {
      try {
        return await invoke("bridge_call", { method, args });
      } catch (err) {
        return { ok: false, error: String(err) };
      }
    }
    const bridge = api();
    if (!bridge || typeof bridge[method] !== "function") {
      return { ok: false, error: "Desktop bridge unavailable" };
    }
    try {
      return await bridge[method](...args);
    } catch (err) {
      return { ok: false, error: String(err) };
    }
  }

  function esc(str) {
    return String(str ?? "")
      .replace(/&/g, "&amp;")
      .replace(/</g, "&lt;")
      .replace(/>/g, "&gt;")
      .replace(/"/g, "&quot;");
  }

  function showToast(message, tone = "info") {
    if (state.page === "profiles" && tone === "success") {
      const status = $("#library-status");
      status.textContent = message;
      clearTimeout(state.libraryStatusTimer);
      state.libraryStatusTimer = setTimeout(() => { status.textContent = ""; }, 3200);
      return;
    }
    const stack = $("#toast-stack");
    const el = document.createElement("div");
    el.className = `toast ${tone}`;
    el.textContent = message;
    stack.appendChild(el);
    const duration = tone === "error" ? 5500 : 3200;
    setTimeout(() => {
      el.style.opacity = "0";
      el.style.transition = "opacity 180ms ease";
      setTimeout(() => el.remove(), 200);
    }, duration);
  }

  function isHub() {
    return state.page === "mods" && state.modsView === "hub";
  }

  function markView(bar, view) {
    if (!bar) return;
    bar.querySelectorAll(".sub-tab").forEach((btn) => {
      const on = btn.dataset.view === view;
      btn.classList.toggle("active", on);
      btn.setAttribute("aria-pressed", on ? "true" : "false");
    });
  }

  function saveModsScroll() {
    if (state.modsView === "hub") {
      const el = $("#hub-list");
      if (el) state.hubScroll = el.scrollTop;
    } else {
      const el = state.modsFilter === "patches" ? $("#preset-groups") : $("#mod-list");
      if (el) state.installedScroll = el.scrollTop;
    }
  }

  function applyModsView(restore) {
    const hub = state.modsView === "hub";
    const installed = $("#installed-panel");
    const hubPanel = $("#hub-panel");
    if (installed) installed.hidden = hub;
    if (hubPanel) hubPanel.hidden = !hub;
    const actions = $("#installed-actions");
    const source = $("#hub-source");
    const sub = $("#mods-sub");
    if (actions) actions.hidden = hub;
    if (source) source.hidden = !hub;
    if (sub) sub.hidden = hub;
    markView($("#mods-view"), state.modsView);
    if (!restore) return;
    const scroller = hub
      ? $("#hub-list")
      : state.modsFilter === "patches"
      ? $("#preset-groups")
      : $("#mod-list");
    if (scroller) scroller.scrollTop = hub ? state.hubScroll : state.installedScroll;
  }

  function setModsView(view) {
    if (view !== "hub" && view !== "installed") return;
    if (state.modsView !== view) saveModsScroll();
    state.modsView = view;
    applyModsView(true);
    syncInputGlyphs();
    clearGamepadFocus();
    if (view === "hub") {
      const h = state.hub;
      const key = JSON.stringify([state.data?.settings?.hub_url || h.hubUrl, activeRunner()?.id]);
      if (!h.items.length || h.updateKey !== key) loadHubCatalog(h.updateKey !== key ? 1 : h.page || 1, h.updateKey !== key);
    }
  }

  function setProfilesView(view) {
    if (view !== "profiles" && view !== "saves") return;
    state.profilesView = view;
    state.libraryBar = null;
    markView($("#profiles-view"), view);
    $("#library-list").scrollTop = 0;
    renderLibrary();
    if (view === "saves") loadLibrary();
  }

  function paintHubBadge() {
    const sup = $("#sup-hub");
    if (!sup) return;
    const n = Object.keys(state.hub.updates || {}).length;
    sup.textContent = String(n);
    sup.hidden = n < 1;
  }

  function activeRunner() {
    if (!state.data || !state.data.installs.length) return null;
    return state.data.installs.find((i) => i.id === state.data.active_id) || state.data.installs[0];
  }

  function splitHeroTitle(install) {
    const title = (install.title || "").trim();
    const verMatch = title.match(/^(.+?)\s+(v\d[\w.-]*)$/i);
    if (verMatch) return { line1: verMatch[1], line2: verMatch[2] };
    const parenMatch = title.match(/^(.+?)\s*\(([^)]+)\)$/);
    if (parenMatch) return { line1: parenMatch[1], line2: parenMatch[2] };
    if (title.toLowerCase() === (install.launcher || "").toLowerCase()) {
      return { line1: title, line2: `GTA VI ${install.target_build || "1.0.2.1"}` };
    }
    return { line1: title, line2: `${install.launcher} Runner` };
  }

  function dotTone(status) {
    if (status === "up_to_date" || status === "installed") return "ok";
    if (status === "update_available") return "warn";
    return "dim";
  }

  function updateNavUnderline() {
    const activeTab = document.querySelector(`.nav-tab[data-page="${state.page}"]`);
    const bar = $("#nav-underline");
    if (!activeTab || !bar) return;
    bar.style.width = `${activeTab.offsetWidth + 12}px`;
    bar.style.transform = `translateX(${activeTab.offsetLeft - 6}px)`;
  }

  function applyTheme(theme) {
    document.documentElement.setAttribute("data-theme", theme === "midnight" ? "midnight" : "vice-dusk");
  }

  // ---------------------------------------------------------------------------
  // Global State Rendering
  // ---------------------------------------------------------------------------

  function renderGlobal() {
    const data = state.data;
    if (!data) return;

    $("#app-version").textContent = data.app.version;
    applyTheme(data.settings.theme);

    // Self-update strip
    const mrel = data.manager_release;
    $("#self-update-banner").hidden = !mrel;
    if (mrel) {
      $("#self-update-text").textContent = `VISE Manager ${mrel.version} is available`;
      $("#btn-apply-self-update").textContent = mrel.is_frozen ? "Update & Restart" : "View Release";
    }

    // Topbar badges
    const active = activeRunner();
    const supMods = $("#sup-mods");
    if (active) {
      const userTotal = (active.user_plugin_count || 0) + (active.script_count || 0) + (active.asset_count || 0);
      supMods.textContent = String(userTotal);
      supMods.hidden = userTotal === 0;
    } else {
      supMods.hidden = true;
    }
    paintHubBadge();
    applyModsView(false);
    $("#dot-conflicts").hidden = !(data.conflict_count > 0);
    $("#dot-dirty").hidden = !state.configDirty;

    // Activity & HUD status
    $("#activity-pulse").hidden = !data.busy;
    $("#status-spinner").hidden = !data.busy;
    $("#drawer-status").textContent = data.busy ? data.busy_label || "Working..." : "Idle";
    if (data.busy) {
      $("#status-text").textContent = data.busy_label || "Working...";
    } else if (data.release) {
      $("#status-text").textContent = `Latest VISE ${data.release.version}`;
    } else {
      $("#status-text").textContent = `${data.installs.length} installation${data.installs.length === 1 ? "" : "s"}`;
    }

    // HUD context prompts & auto-switched keyboard / Xbox / PlayStation glyphs
    syncInputGlyphs();

    renderPlay();
    renderActivity();
  }

  function glyphsFor(mode) {
    if (mode === "ps") {
      return { prev: "L1", next: "R1", primary: "✕", back: "○", check: "△", secondary: "□" };
    }
    if (mode === "xbox") {
      return { prev: "LB", next: "RB", primary: "A", back: "B", check: "Y", secondary: "X" };
    }
    return { prev: "Q", next: "E", primary: "Enter", back: "Esc", check: "F5", secondary: "X" };
  }

  function syncInputGlyphs() {
    const mode = state.inputMode;
    document.documentElement.setAttribute("data-input", mode);
    const g = glyphsFor(mode);
    $("#nav-prev").textContent = g.prev;
    $("#nav-next").textContent = g.next;
    $("#hud-check-key").textContent = g.check;
    $("#hud-primary-key").textContent = g.primary;
    $("#hud-back-key").textContent = g.back;
    $("#hud-secondary-key").textContent = g.secondary;

    const modalOpen = !$("#modal-backdrop").hidden;
    const drawerOpen = $("#activity-drawer").classList.contains("open");
    const active = activeRunner();

    const primaryHint = $("#hud-primary-hint");
    const secondaryHint = $("#hud-secondary-hint");
    const backHint = $("#hud-back-hint");

    backHint.hidden = !(modalOpen || drawerOpen || (mode !== "keyboard" && state.page !== "play"));

    if (modalOpen) {
      primaryHint.hidden = false;
      $("#hud-primary-label").textContent = "Select";
      secondaryHint.hidden = true;
      return;
    }

    if (state.page === "play" && active) {
      primaryHint.hidden = false;
      $("#hud-primary-label").textContent = mode === "keyboard" ? "Play" : "Select";
      const needsUpdate = !active.installed || active.needs_update;
      secondaryHint.hidden = mode === "keyboard";
      $("#hud-secondary-label").textContent = needsUpdate ? "Update" : "Release Notes";
    } else if (state.page === "mods" && state.modsView === "installed") {
      primaryHint.hidden = mode === "keyboard";
      $("#hud-primary-label").textContent = "Toggle";
      secondaryHint.hidden = mode === "keyboard";
      $("#hud-secondary-label").textContent = "Filter";
    } else if (isHub() || state.page === "profiles") {
      primaryHint.hidden = mode === "keyboard";
      $("#hud-primary-label").textContent = isHub() ? "Details" : "Select";
      secondaryHint.hidden = true;
    } else if (state.page === "config") {
      primaryHint.hidden = !state.configDirty && mode === "keyboard";
      $("#hud-primary-label").textContent = state.configDirty ? "Save" : "Toggle";
      secondaryHint.hidden = mode === "keyboard";
      $("#hud-secondary-label").textContent = state.configSubtab === "guided" ? "Raw INI" : "Guided";
    } else if (state.page === "logs") {
      primaryHint.hidden = mode === "keyboard";
      $("#hud-primary-label").textContent = "Export";
      secondaryHint.hidden = mode === "keyboard";
      $("#hud-secondary-label").textContent = "Level";
    } else {
      primaryHint.hidden = true;
      secondaryHint.hidden = true;
    }
  }

  function setInputMode(mode) {
    if (state.inputMode === mode) return;
    state.inputMode = mode;
    if (mode === "keyboard") clearGamepadFocus();
    syncInputGlyphs();
  }

  function clearGamepadFocus() {
    if (state.gpFocused) {
      state.gpFocused.classList.remove("gp-focus");
      state.gpFocused = null;
    }
    $$(".gp-focus").forEach((el) => el.classList.remove("gp-focus"));
  }

  function isVisibleFocusable(el) {
    if (!el || el.disabled || el.hidden || el.closest("[hidden]")) return false;
    const rect = el.getBoundingClientRect();
    return rect.width > 0 && rect.height > 0;
  }

  function getFocusableList() {
    if (!$("#modal-backdrop").hidden) {
      return $$(
        "#modal-backdrop .cfg-row, #modal-backdrop .modal-footer button, #modal-backdrop #modal-close, #modal-body .library-option"
      ).filter(isVisibleFocusable);
    }
    if ($("#activity-drawer").classList.contains("open")) {
      return $$("#activity-drawer button").filter(isVisibleFocusable);
    }
    if (state.page === "play") {
      if (!$("#onboarding-wrap").hidden) {
        return $$("#onboarding-wrap button").filter(isVisibleFocusable);
      }
      return $$(
        "#play-hero .cta-primary, #play-hero .cta-secondary, #launch-mode .active, #play-hero .proxy-strip, #play-hero .hero-util-link, #install-menu .install-item, #btn-update-all, #quick-stats .qstat"
      ).filter(isVisibleFocusable);
    }
    if (state.page === "mods") {
      const view = $("#mods-view .active");
      if (isHub()) {
        return [view, ...$$("#hub-list .hub-card, #hub-list .hub-pager button, #hub-list .hub-empty-actions button"), $("#btn-hub-refresh")].filter(isVisibleFocusable);
      }
      if (state.modsFilter === "patches") {
        return [view, ...$$("#patch-panel .preset-tile, #conflict-toggle, #btn-open-presets-folder")].filter(isVisibleFocusable);
      }
      return [
        view,
        ...$$("#page-mods .mod-row, #page-mods .mod-child-row"),
        $("#btn-browse-mod"),
        $("#btn-open-mods-folder"),
      ].filter(isVisibleFocusable);
    }
    if (state.page === "profiles") {
      return [$("#profiles-view .active"), ...$$("#library-actions button, #library-list button, #library-list input, #library-list select")].filter(isVisibleFocusable);
    }
    if (state.page === "config") {
      if (state.configSubtab === "guided") {
        return $$("#config-guided-groups .cfg-row, #btn-config-save, #btn-config-revert").filter(isVisibleFocusable);
      }
      return $$("#btn-config-save, #btn-config-revert, #btn-open-ini-ext").filter(isVisibleFocusable);
    }
    if (state.page === "logs") {
      return $$("#btn-export-bundle, #btn-reload-logs, #page-logs .inline-switch").filter(isVisibleFocusable);
    }
    return [];
  }

  function focusElement(el) {
    clearGamepadFocus();
    if (!el) return;
    state.gpFocused = el;
    el.classList.add("gp-focus");
    el.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }

  function moveGamepadFocus(dx, dy) {
    const list = getFocusableList();
    if (!list.length) return;

    if (!state.gpFocused || !list.includes(state.gpFocused)) {
      focusElement(list[0]);
      tickSound(480);
      return;
    }

    if (dx && state.gpFocused.closest(".view-switch")) {
      const buttons = state.gpFocused.parentElement.children;
      const next = buttons[dx > 0 ? buttons.length - 1 : 0];
      if (next !== state.gpFocused) next.click();
      focusElement(next);
      return;
    }

    // Special intuitive horizontal jump on Play page: Hero <-> Installations
    if (state.page === "play" && dx !== 0 && $("#modal-backdrop").hidden && !$("#activity-drawer").classList.contains("open")) {
      const inPanel = Boolean(state.gpFocused.closest(".play-panel"));
      if (dx > 0 && !inPanel) {
        const sel = $("#install-menu .install-item.selected") || $("#install-menu .install-item");
        if (sel) {
          focusElement(sel);
          tickSound(520);
          return;
        }
      } else if (dx < 0 && inPanel) {
        const heroPrimary = $("#play-hero .cta-primary");
        if (heroPrimary) {
          focusElement(heroPrimary);
          tickSound(460);
          return;
        }
      }
    }

    // Mods page: D-pad Left/Right collapses/expands focused collapsible group row
    if (
      state.page === "mods" && state.modsView === "installed" &&
      dx !== 0 &&
      state.modsFilter !== "patches" &&
      $("#modal-backdrop").hidden &&
      !$("#activity-drawer").classList.contains("open")
    ) {
      if (state.gpFocused.matches(".mod-group-row")) {
        const key = state.gpFocused.dataset.groupKey;
        if (key) {
          const isOpen = state.modsExpanded.has(key);
          if (dx > 0 && !isOpen) {
            state.modsExpanded.add(key);
            renderMods();
            const restored = document.querySelector(`#mod-list .mod-group-row[data-group-key="${CSS.escape(key)}"]`);
            if (restored) focusElement(restored);
            tickSound(540);
          } else if (dx < 0 && isOpen) {
            state.modsExpanded.delete(key);
            renderMods();
            const restored = document.querySelector(`#mod-list .mod-group-row[data-group-key="${CSS.escape(key)}"]`);
            if (restored) focusElement(restored);
            tickSound(440);
          }
          return;
        }
      } else if (dx < 0 && state.gpFocused.matches(".mod-child-row")) {
        const parentRow = state.gpFocused.closest(".mod-group-wrap")?.querySelector(".mod-group-row");
        if (parentRow) {
          focusElement(parentRow);
          tickSound(440);
          return;
        }
      }
    }

    const idx = list.indexOf(state.gpFocused);
    const step = dy !== 0 ? dy : dx;
    const next = list[(idx + step + list.length) % list.length];
    focusElement(next);
    tickSound(step > 0 ? 510 : 460);
  }

  function activateGamepadFocused() {
    const list = getFocusableList();
    let target = state.gpFocused && list.includes(state.gpFocused) ? state.gpFocused : list[0];
    if (!target) return;
    focusElement(target);

    if (target.matches("#library-list input:not([type=checkbox])")) {
      target.focus();
      target.select();
      return;
    }
    if (target.matches("#library-list select")) {
      target.selectedIndex = (target.selectedIndex + 1) % target.options.length;
      target.dispatchEvent(new Event("change"));
      return;
    }
    if (target.matches(".hub-card")) {
      const btn = target.querySelector(".hub-title");
      if (btn && !btn.disabled) {
        btn.click();
        return;
      }
    }
    if (target.matches(".mod-row, .mod-child-row, .preset-tile, .cfg-row, .proxy-strip, .inline-switch")) {
      const cb = target.querySelector('input[type="checkbox"]');
      if (cb && !cb.disabled) {
        if (cb.indeterminate) {
          cb.indeterminate = false;
          cb.checked = true;
        } else {
          cb.checked = !cb.checked;
        }
        cb.dispatchEvent(new Event("change", { bubbles: true }));
        return;
      }
      const sel = target.querySelector("select");
      if (sel && sel.options.length) {
        sel.selectedIndex = (sel.selectedIndex + 1) % sel.options.length;
        sel.dispatchEvent(new Event("change", { bubbles: true }));
        tickSound(560);
        return;
      }
      const num = target.querySelector('input[type="number"]');
      if (num) {
        const min = Number(num.min || 1);
        const max = Number(num.max || 240);
        const step = max > 100 ? 15 : 8;
        const nextVal = Number(num.value || min) + step;
        num.value = String(nextVal > max ? min : nextVal);
        num.dispatchEvent(new Event("change", { bubbles: true }));
        tickSound(560);
        return;
      }
      const btn = target.querySelector("button");
      if (btn) {
        btn.click();
        return;
      }
    }
    target.click();
  }

  function triggerSecondaryShortcut() {
    if (!$("#modal-backdrop").hidden || $("#activity-drawer").classList.contains("open")) return;
    const active = activeRunner();
    if (state.page === "play" && active) {
      const needsUpdate = !active.installed || active.needs_update;
      if (needsUpdate) runUpdate(active.id, false);
      else showReleaseNotes();
    } else if (state.page === "mods" && state.modsView === "installed") {
      const order = ["all", "user", "script", "assets", "core", "patches"];
      const next = order[(order.indexOf(state.modsFilter) + 1) % order.length];
      const btn = document.querySelector(`#mods-filter .sub-tab[data-filter="${next}"]`);
      if (btn) btn.click();
    } else if (state.page === "config") {
      const next = state.configSubtab === "guided" ? "raw" : "guided";
      const btn = document.querySelector(`#config-mode-tabs .sub-tab[data-subtab="${next}"]`);
      if (btn) btn.click();
    } else if (state.page === "logs") {
      const order = ["ALL", "ERROR", "WARN", "INFO"];
      const next = order[(order.indexOf(state.logsLevel) + 1) % order.length];
      const btn = document.querySelector(`#logs-level-filter .sub-tab[data-level="${next}"]`);
      if (btn) btn.click();
    }
  }

  function triggerGamepadBack() {
    tickSound(410);
    if (!$("#modal-backdrop").hidden) {
      closeModal();
      clearGamepadFocus();
      syncInputGlyphs();
      return;
    }
    if ($("#activity-drawer").classList.contains("open")) {
      toggleDrawer(false);
      clearGamepadFocus();
      syncInputGlyphs();
      return;
    }
    if (state.page === "profiles" && state.libraryBar) {
      if (state.profilesView === "saves") return onSaveAction("cancel-bar");
      state.libraryBar = null;
      renderLibrary();
      return;
    }
    if (state.page !== "play") {
      switchPage("play");
    }
  }

  function scrollActiveRegion(dy) {
    const el =
      (!$("#modal-backdrop").hidden && $("#modal-body")) ||
      ($("#activity-drawer").classList.contains("open") && $("#activity-list")) ||
      (state.page === "logs" && $("#log-terminal")) ||
      $$(`#page-${state.page} .scroll-region`).find(isVisibleFocusable) ||
      (state.page === "play" && $("#install-menu"));
    if (el) el.scrollTop += dy;
  }

  // Native Gamepad API polling loop (zero cost when no controller is connected)
  const gpState = {
    rafId: 0,
    prevButtons: {},
    navDir: null,
    navNextAt: 0,
    windowFocused: typeof document !== "undefined" ? !document.hidden && document.hasFocus() : true,
    focusGraceUntil: 0,
  };

  function setWindowFocused(focused) {
    const next = Boolean(focused);
    if (next && !gpState.windowFocused) {
      gpState.focusGraceUntil = performance.now() + 250;
    }
    gpState.windowFocused = next;
    if (!next) {
      gpState.navDir = null;
      gpState.navNextAt = 0;
    }
  }
  window.addEventListener("blur", () => setWindowFocused(false));
  window.addEventListener("focus", () => setWindowFocused(true));
  document.addEventListener("visibilitychange", () => {
    if (document.hidden) setWindowFocused(false);
  });

  function detectControllerKind(gp) {
    const id = String((gp && gp.id) || "").toLowerCase();
    if (/dualsense|dualshock|playstation|sony|054c|wireless controller/.test(id)) return "ps";
    return "xbox";
  }

  function activeGamepads() {
    if (!navigator.getGamepads) return [];
    return Array.from(navigator.getGamepads()).filter((g) => g && g.connected);
  }

  function pollGamepads(now) {
    const pads = activeGamepads();
    if (!pads.length) {
      gpState.rafId = 0;
      return;
    }

    const gp = pads[0];
    // Ignore controller input while VISE Manager is unfocused/minimized (e.g. while playing GTA VI).
    if (document.hidden || !gpState.windowFocused || !document.hasFocus() || now < gpState.focusGraceUntil) {
      for (let i = 0; i < gp.buttons.length; i++) {
        gpState.prevButtons[i] = Boolean(gp.buttons[i] && gp.buttons[i].pressed);
      }
      gpState.navDir = null;
      gpState.rafId = requestAnimationFrame(pollGamepads);
      return;
    }

    const kind = detectControllerKind(gp);
    const pressed = (idx) => Boolean(gp.buttons[idx] && gp.buttons[idx].pressed);
    const justPressed = (idx) => {
      const cur = pressed(idx);
      const was = Boolean(gpState.prevButtons[idx]);
      gpState.prevButtons[idx] = cur;
      return cur && !was;
    };

    const modalOpen = !$("#modal-backdrop").hidden;
    const drawerOpen = $("#activity-drawer").classList.contains("open");

    // Shoulder bumpers: cycle pages (LB / RB or L1 / R1)
    if (justPressed(4)) {
      setInputMode(kind);
      if (!modalOpen && !drawerOpen) cyclePage(-1);
    }
    if (justPressed(5)) {
      setInputMode(kind);
      if (!modalOpen && !drawerOpen) cyclePage(1);
    }

    // Face buttons: A/Cross (0), B/Circle (1), X/Square (2), Y/Triangle (3)
    if (justPressed(0)) {
      setInputMode(kind);
      if (state.page === "config" && state.configDirty && !modalOpen && !state.gpFocused) {
        saveConfig();
      } else {
        activateGamepadFocused();
      }
    }
    if (justPressed(1)) {
      setInputMode(kind);
      triggerGamepadBack();
    }
    if (justPressed(2)) {
      setInputMode(kind);
      triggerSecondaryShortcut();
    }
    if (justPressed(3)) {
      setInputMode(kind);
      tickSound(560);
      callApi("check_updates");
    }

    // Select (8) -> Activity drawer, Start (9) -> Preferences modal
    if (justPressed(8)) {
      setInputMode(kind);
      tickSound(480);
      toggleDrawer();
      syncInputGlyphs();
    }
    if (justPressed(9)) {
      setInputMode(kind);
      tickSound(500);
      if (modalOpen) closeModal();
      else openPreferencesModal();
      syncInputGlyphs();
    }

    // D-pad (12 up, 13 down, 14 left, 15 right) + Left Stick (axes 0, 1)
    const lx = gp.axes[0] || 0;
    const ly = gp.axes[1] || 0;
    let dx = 0;
    let dy = 0;
    if (pressed(12) || ly < -0.5) dy = -1;
    else if (pressed(13) || ly > 0.5) dy = 1;
    else if (pressed(14) || lx < -0.5) dx = -1;
    else if (pressed(15) || lx > 0.5) dx = 1;

    const dirKey = dx || dy ? `${dx},${dy}` : null;
    if (dirKey) {
      setInputMode(kind);
      if (gpState.navDir !== dirKey) {
        gpState.navDir = dirKey;
        gpState.navNextAt = now + 320;
        moveGamepadFocus(dx, dy);
      } else if (now >= gpState.navNextAt) {
        gpState.navNextAt = now + 110;
        moveGamepadFocus(dx, dy);
      }
    } else {
      gpState.navDir = null;
    }

    // Right Stick Y (axis 3) smooth scroll
    const ry = gp.axes[3] || 0;
    if (Math.abs(ry) > 0.25) {
      setInputMode(kind);
      scrollActiveRegion(ry * 14);
    }

    gpState.rafId = requestAnimationFrame(pollGamepads);
  }

  function startGamepadPolling() {
    if (!gpState.rafId && activeGamepads().length) {
      gpState.rafId = requestAnimationFrame(pollGamepads);
    }
  }

  // ---------------------------------------------------------------------------
  // Page 1: PLAY
  // ---------------------------------------------------------------------------

  function renderOnboarding() {
    const step = ONBOARDING_STEPS[state.onboardingStep] || ONBOARDING_STEPS[0];
    $("#ob-kicker").textContent = step.kicker;
    $("#ob-title").textContent = step.title;
    $("#ob-desc").textContent = step.desc;
    const btn = $("#btn-ob-add");
    btn.textContent = step.cta;
    btn.onclick = () => (step.action === "check" ? callApi("check_updates") : addCustomRunner());
    $("#ob-prev").disabled = state.onboardingStep === 0;
    $("#ob-next").textContent = state.onboardingStep === ONBOARDING_STEPS.length - 1 ? "Select Folder" : "Next";
    $$("#ob-dots .ob-dot").forEach((d, idx) => d.classList.toggle("active", idx === state.onboardingStep));
  }

  function renderPlay() {
    const data = state.data;
    if (!data) return;
    const active = activeRunner();
    const rel = data.release;

    $("#onboarding-wrap").hidden = Boolean(active);
    $("#play-grid").hidden = !active;

    if (!active) {
      renderOnboarding();
      return;
    }

    const { line1, line2 } = splitHeroTitle(active);
    const launcherClean = String(active.launcher || "").replace(/\s+native$/i, "");
    const kickerParts = [`GTA VI ${active.target_build || "1.0.2.1"}`, `${launcherClean} Launcher`];
    if (active.is_native_mode) kickerParts.push("Native Build");
    if (active.is_default) kickerParts.push("Default");
    if (active.is_custom && launcherClean !== "Custom") kickerParts.push("Added manually");

    const needsUpdate = !active.installed || active.needs_update;
    const isRepair = Boolean(active.installed && active.needs_update && rel && active.version === rel.version);

    let statusHtml = "";
    if (!active.installed) {
      statusHtml = `<span class="status-dot dim"></span><span>VISE not installed</span>${
        rel ? `<button type="button" class="ver-action-link" id="hero-rel-link">v${esc(rel.version)} available</button>` : ""
      }`;
    } else if (isRepair && rel) {
      statusHtml = `<span class="status-dot warn"></span><span>VISE ${esc(active.version)}</span><button type="button" class="ver-action-link" id="hero-rel-link">Reinstall ${esc(rel.version)} recommended</button>`;
    } else if (active.needs_update && rel) {
      statusHtml = `<span class="status-dot warn"></span><span>VISE ${esc(active.version)} installed</span><button type="button" class="ver-action-link" id="hero-rel-link">→ ${esc(rel.version)} available</button>`;
    } else {
      statusHtml = `<span class="status-dot ok"></span><span>VISE ${esc(active.version || "installed")} · Up to date</span>`;
    }

    const ctaButtons = needsUpdate
      ? `<button type="button" class="cta-primary is-update" id="hero-update-cta" ${data.busy ? "disabled" : ""}>
           <svg class="ic ic-16" viewBox="0 0 24 24"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><path d="m7 10 5 5 5-5M12 15V3"/></svg>
           ${esc(
             !active.installed
               ? rel
                 ? `Install VISE ${rel.version}`
                 : "Install VISE"
               : isRepair && rel
               ? `Repair VISE ${rel.version}`
               : rel
               ? `Update to ${rel.version}`
               : "Update VISE"
           )}
         </button>
         <button type="button" class="cta-secondary" id="hero-play-cta" ${!active.has_exe ? "disabled" : ""}>
           <svg class="ic ic-15" viewBox="0 0 24 24"><polygon points="6 4 20 12 6 20 6 4" fill="currentColor" stroke="none"/></svg>
           Play
         </button>`
      : `<button type="button" class="cta-primary" id="hero-play-cta" ${!active.has_exe ? "disabled" : ""}>
           <svg class="ic ic-16" viewBox="0 0 24 24"><polygon points="6 4 20 12 6 20 6 4" fill="currentColor" stroke="none"/></svg>
           Play
         </button>`;

    $("#play-hero").innerHTML = `
      <div class="hero-kicker">${esc(kickerParts.join("  ·  "))}</div>
      <div class="hero-title-group">
        <h1 class="hero-line-1">${esc(line1)}</h1>
        <div class="hero-line-2">${esc(line2)}</div>
      </div>

      <div class="hero-status-line">${statusHtml}</div>

      <div class="hero-path-row">
        <button type="button" class="path-copy-btn" id="hero-copy-path" title="Copy installation path">
          <svg class="ic ic-13" viewBox="0 0 24 24"><rect x="9" y="9" width="13" height="13" rx="1"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>
          <span>${esc(active.runner_dir)}</span>
        </button>
        <button type="button" class="icon-btn" id="hero-open-folder" title="Open runner folder">
          <svg class="ic ic-15" viewBox="0 0 24 24"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>
        </button>
      </div>

      ${active.layout_warning ? `<div class="hero-warning">${esc(active.layout_warning)}</div>` : ""}
      ${active.manifest_error && active.installed ? `<div class="hero-warning">${esc(active.manifest_error)}</div>` : ""}
      ${!active.installed && active.existing_mod_count > 0 ? `<div class="hero-note">${esc(active.existing_mod_count)} existing mod / model asset${active.existing_mod_count === 1 ? "" : "s"} detected — preserved${active.legacy_mods_asi_count > 0 ? " & migrated cleanly" : ""} when VISE installs.</div>` : ""}
      ${active.is_script_hook ? `<div class="hero-note">Script hook mode — ${active.installed ? active.launcher === "Kelvaroq" ? "VISE registers the hook in Kelvaroq settings during install and update." : `add <code>vise_kelvaroq_hook.dll</code> in ${esc(active.launcher)}'s Mods tab.` : `installs VISE-Kelvaroq cleanly into its own <code>VISE-Hook</code> folder (never drops <code>xinput1_4.dll</code>).`}</div>` : ""}

      ${!active.is_script_hook && !data.game_dir_valid ? `<div class="hero-warning">GTA VI 1.0.2.1 folder not found yet — set it before launching runners that need it.</div>` : ""}

      <div class="hero-cta-row">${ctaButtons}</div>
      <div class="sub-tabs view-switch" id="launch-mode" role="group" aria-label="Launch mode" hidden></div>

      <div class="hero-utils">
        ${active.is_script_hook ? `<button type="button" class="hero-util-link" id="hero-reveal-hook-btn" ${!active.hook_dll_path ? "disabled" : ""}>Reveal Hook DLL</button>` : `<label class="proxy-strip" title="Toggle xinput1_4.dll proxy">
          <span>VISE Proxy</span>
          <span class="geo-switch">
            <input type="checkbox" id="hero-proxy-toggle" ${active.proxy_enabled ? "checked" : ""} ${!active.has_proxy_files ? "disabled" : ""}>
            <span class="geo-track"></span>
          </span>
        </label>`}
        ${!active.is_script_hook ? `<button type="button" class="hero-util-link" id="hero-game" title="${esc(data.game_dir_valid ? "GTA VI folder: " + data.game_dir : "Select your GTA VI 1.0.2.1 folder")}">${data.game_dir_valid ? "Game Folder" : "Set Game Folder"}</button>` : ""}
        <button type="button" class="hero-util-link" id="hero-notes-btn" ${!rel ? "disabled" : ""}>Release Notes</button>
        <button type="button" class="hero-util-link" id="hero-reinstall-btn" ${!active.installed || data.busy ? "disabled" : ""}>Reinstall</button>
        <button type="button" class="hero-util-link danger" id="hero-uninstall-btn" ${!active.installed || data.busy ? "disabled" : ""}>Uninstall</button>
        ${active.is_custom ? `<button type="button" class="hero-util-link danger" id="hero-remove-btn">Remove Folder</button>` : ""}
      </div>
    `;

    const modes = active.launch_modes || [];
    if (modes.length > 1) {
      const bar = $("#launch-mode");
      bar.hidden = false;
      const labels = { native: "Native", classic: modes.includes("launcher") ? "START.cmd" : "Classic", launcher: "Launcher" };
      const saved = data.settings.launch_mode?.[active.id];
      const selected = modes.includes(saved) ? saved : modes.includes("launcher") ? "classic" : modes[0];
      bar.innerHTML = modes.map(mode => `<button type="button" class="sub-tab" data-view="${esc(mode)}">${esc(labels[mode])}</button>`).join("");
      markView(bar, selected);
      bar.onclick = async e => {
        const mode = e.target.dataset.view;
        if (!mode) return;
        const result = await callApi("set_launch_mode", mode, active.id);
        if (!result.ok) return showToast(result.error, "error");
        (state.data.settings.launch_mode ||= {})[active.id] = mode;
        markView(bar, mode);
      };
    }
    const relLink = $("#hero-rel-link");
    if (relLink) relLink.onclick = showReleaseNotes;
    $("#hero-copy-path").onclick = () => copyPath(active.runner_dir);
    $("#hero-open-folder").onclick = () => callApi("open_path", active.runner_dir);
    const uBtn = $("#hero-update-cta");
    if (uBtn) uBtn.onclick = () => runUpdate(active.id, false);
    const gameBtn = $("#hero-game");
    if (gameBtn) gameBtn.onclick = () => browseGameFolder();
    const pBtn = $("#hero-play-cta");
    if (pBtn) pBtn.onclick = () => runLaunch(active.id);
    const proxyToggle = $("#hero-proxy-toggle");
    if (proxyToggle) {
      proxyToggle.onchange = async (e) => {
        tickSound(e.target.checked ? 620 : 420);
        const res = await callApi("set_proxy_enabled", e.target.checked, active.id);
        if (!res.ok) {
          e.target.checked = !e.target.checked;
          showToast(res.error || "Could not toggle proxy", "error");
        } else {
          state.data = res.state;
          renderGlobal();
          showToast(`VISE proxy ${res.enabled ? "enabled" : "disabled"}`, "success");
        }
      };
    }
    const revealHookBtn = $("#hero-reveal-hook-btn");
    if (revealHookBtn) {
      revealHookBtn.onclick = () => {
        if (active.hook_dll_path) callApi("reveal_file", active.hook_dll_path);
      };
    }
    $("#hero-notes-btn").onclick = showReleaseNotes;
    $("#hero-reinstall-btn").onclick = () => runUpdate(active.id, true);
    $("#hero-uninstall-btn").onclick = () => confirmUninstall(active);
    const rmBtn = $("#hero-remove-btn");
    if (rmBtn) {
      rmBtn.onclick = async () => {
        const res = await callApi("remove_custom_runner", active.id);
        if (res.ok) {
          state.data = res.state;
          renderGlobal();
          showToast("Removed custom folder", "info");
        }
      };
    }

    // Right Panel: Installations list (GTA VI stark white active bar)
    $("#install-menu").innerHTML = data.installs
      .map((inst) => {
        const isSel = inst.id === data.active_id;
        let verLabel = inst.version ? `v${inst.version}` : "Not installed";
        let verCls = "";
        if (inst.needs_update && rel) {
          if (!inst.version) verLabel = `Install ${rel.version}`;
          else if (inst.version === rel.version) verLabel = `Repair ${rel.version}`;
          else verLabel = `${inst.version} → ${rel.version}`;
          verCls = "warn";
        }
        return `
          <button type="button" class="install-item ${isSel ? "selected" : ""}" data-select-runner="${esc(inst.id)}" role="option" aria-selected="${isSel}">
            <div class="inst-left">
              <div class="inst-name">${esc(inst.title)}</div>
              <div class="inst-launcher">${esc(inst.launcher)}${inst.is_default ? " · Default" : ""}</div>
            </div>
            <div class="inst-right">
              <span class="inst-ver ${verCls}">${esc(verLabel)}</span>
              <span class="status-dot ${dotTone(inst.status)}"></span>
            </div>
          </button>`;
      })
      .join("");

    const updAll = $("#btn-update-all");
    updAll.hidden = data.update_count < 2;
    updAll.disabled = data.busy;
    $("#btn-update-all-label").textContent = `Update All Installations (${data.update_count})`;

    const userMods = (active.user_plugin_count || 0) + (active.script_count || 0) + (active.package_count || 0);
    const assets = active.loose_asset_count != null ? active.loose_asset_count : (active.asset_count || 0);
    const conflicts = data.conflict_count || 0;
    $("#quick-stats").innerHTML = `
      <button type="button" class="qstat" data-jump="mods" data-mod-filter="all">
        <strong>${userMods}</strong><span>Mods &amp; Scripts</span>
      </button>
      <button type="button" class="qstat" data-jump="mods" data-mod-filter="assets">
        <strong>${assets}</strong><span>Models &amp; Assets</span>
      </button>
      <button type="button" class="qstat" data-jump="mods" data-mod-filter="patches">
        <strong class="${conflicts > 0 ? "warn" : ""}">${conflicts}</strong><span>Conflicts</span>
      </button>
    `;
  }

  // ---------------------------------------------------------------------------
  // Page 2: MODS (User Mods, Scripts, Models & Assets separated from Core VISE)
  // ---------------------------------------------------------------------------

  async function loadMods() {
    renderMods();
    if (state.modsFilter === "patches") return loadPresets();
    const res = await callApi("get_mods");
    if (res.ok) {
      state.mods = {
        plugins: res.plugins || [],
        scripts: res.scripts || [],
        assets: res.assets || [],
      };
      renderMods();
    }
  }

  const ASSET_CAT_LABELS = {
    model: "MODEL",
    texture: "TEXTURE",
    anim: "ANIM",
    stream: "STREAM",
    package: "PACKAGE",
    override: "VFS",
    patch: "PATCH",
    script: "LUAU",
    plugin: "ASI",
    asset: "ASSET",
  };

  const DOMINANT_CAT_PRIORITY = { model: 5, texture: 4, anim: 3, override: 2, stream: 1 };

  function formatSize(bytes) {
    const n = Number(bytes || 0);
    if (n < 1024) return `${n} B`;
    if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
    return `${(n / (1024 * 1024)).toFixed(1)} MB`;
  }

  function parentFolderPath(filePath, levelsUp) {
    const raw = String(filePath || "");
    if (!raw || levelsUp <= 0) return raw;
    const sep = raw.includes("\\") ? "\\" : "/";
    const parts = raw.split(/[\\/]/);
    if (parts.length <= levelsUp) return raw;
    return parts.slice(0, parts.length - levelsUp).join(sep);
  }

  function looseFolderMeta(item) {
    const rel = String(item.relative || "").replace(/\\/g, "/");
    const parts = rel.split("/").filter(Boolean);
    if (item.category === "override") {
      if (parts.length < 3) return null;
      const mount = parts[0];
      const folder = parts[1];
      return {
        bucketKey: `override:${mount.toLowerCase()}/${folder.toLowerCase()}`,
        groupKey: `dir:override:${mount.toLowerCase()}/${folder.toLowerCase()}`,
        folderName: folder,
        rootTag: `${mount}:/`,
        childRel: parts.slice(2).join("/"),
        depthUp: parts.length - 2,
      };
    }
    if (item.detail === "mods/stream") {
      if (parts.length < 2) return null;
      if (parts[0].toLowerCase() === "addon" && parts.length >= 3) {
        const folder = parts[1];
        return {
          bucketKey: `mods/stream/addon/${folder.toLowerCase()}`,
          groupKey: `dir:mods/stream/addon/${folder.toLowerCase()}`,
          folderName: folder,
          rootTag: "mods/stream/addon",
          childRel: parts.slice(2).join("/"),
          depthUp: parts.length - 2,
        };
      }
      const folder = parts[0];
      return {
        bucketKey: `mods/stream/${folder.toLowerCase()}`,
        groupKey: `dir:mods/stream/${folder.toLowerCase()}`,
        folderName: folder,
        rootTag: "mods/stream",
        childRel: parts.slice(1).join("/"),
        depthUp: parts.length - 1,
      };
    }
    if (item.detail === "mods/textures") {
      if (parts.length < 2) return null;
      const folder = parts[0];
      return {
        bucketKey: `mods/textures/${folder.toLowerCase()}`,
        groupKey: `dir:mods/textures/${folder.toLowerCase()}`,
        folderName: folder,
        rootTag: "mods/textures",
        childRel: parts.slice(1).join("/"),
        depthUp: parts.length - 1,
      };
    }
    return null;
  }

  function groupLooseAssets(looseAssets) {
    const buckets = new Map();
    const standalone = [];

    for (const item of looseAssets || []) {
      const meta = looseFolderMeta(item);
      if (!meta) {
        standalone.push(item);
        continue;
      }
      let bucket = buckets.get(meta.bucketKey);
      if (!bucket) {
        bucket = {
          bucketKey: meta.bucketKey,
          groupKey: meta.groupKey,
          folderName: meta.folderName,
          rootTag: meta.rootTag,
          entries: [],
        };
        buckets.set(meta.bucketKey, bucket);
      }
      bucket.entries.push({ item, childRel: meta.childRel, depthUp: meta.depthUp });
    }

    const result = [];
    for (const bucket of buckets.values()) {
      if (bucket.entries.length < 2) {
        standalone.push(bucket.entries[0].item);
        continue;
      }
      bucket.entries.sort((a, b) => a.childRel.toLowerCase().localeCompare(b.childRel.toLowerCase()));
      const items = bucket.entries.map((e) => ({ ...e.item, _childRel: e.childRel }));
      const totalCount = items.length;
      const enabledCount = items.filter((i) => i.enabled).length;
      const groupState = enabledCount === totalCount ? "on" : enabledCount === 0 ? "off" : "mixed";
      const totalSize = items.reduce((sum, i) => sum + Number(i.size || 0), 0);

      const catCounts = new Map();
      for (const i of items) {
        const c = i.category || "stream";
        catCounts.set(c, (catCounts.get(c) || 0) + 1);
      }
      let dominantCategory = "stream";
      let bestScore = -1;
      for (const [cat, cnt] of catCounts.entries()) {
        const prio = DOMINANT_CAT_PRIORITY[cat] || 0;
        const score = cnt * 10 + prio;
        if (score > bestScore) {
          bestScore = score;
          dominantCategory = cat;
        }
      }

      const activeEntry = bucket.entries.find((e) => e.item.enabled) || bucket.entries[0];
      const folderPath = parentFolderPath(activeEntry.item.path, activeEntry.depthUp);

      result.push({
        kind: "folder_group",
        key: bucket.bucketKey,
        groupKey: bucket.groupKey,
        folderName: bucket.folderName,
        rootTag: bucket.rootTag,
        dominantCategory,
        dominantBadge: ASSET_CAT_LABELS[dominantCategory] || dominantCategory.toUpperCase(),
        items,
        totalSize,
        sizeLabel: formatSize(totalSize),
        enabledCount,
        totalCount,
        groupState,
        folderPath,
      });
    }

    result.sort((a, b) => a.folderName.toLowerCase().localeCompare(b.folderName.toLowerCase()));
    standalone.sort((a, b) => String(a.name || "").toLowerCase().localeCompare(String(b.name || "").toLowerCase()));
    return [...result, ...standalone];
  }

  function formatPackageSummary(contents) {
    const c = (contents && contents.counts) || {};
    const specs = [
      ["scripts", "script", "scripts"],
      ["plugins", "plugin", "plugins"],
      ["models", "model", "models"],
      ["textures", "texture", "textures"],
      ["anims", "anim", "anims"],
      ["stream", "stream", "stream"],
      ["patches", "patch", "patches"],
      ["overrides", "override", "overrides"],
      ["assets", "asset", "assets"],
    ];
    const parts = [];
    for (const [key, singular, plural] of specs) {
      const n = Number(c[key] || 0);
      if (n > 0) parts.push(`${n} ${n === 1 ? singular : plural}`);
    }
    return parts.length ? parts.join(" · ") : "Empty package";
  }

  function childDisplayPath(child) {
    if (["stream", "textures", "patches", "overrides"].includes(child.sub_category)) {
      return `${child.sub_category}/${child.relative}`;
    }
    return child.relative || child.name;
  }

  function packageMatchesFilter(pkg, filter) {
    const c = (pkg.contents && pkg.contents.counts) || {};
    const total = Number(c.total || 0);
    if (filter === "all") return true;
    if (filter === "script") return Number(c.scripts || 0) > 0;
    if (filter === "user") {
      return Number(c.plugins || 0) > 0 || Number(c.scripts || 0) > 0;
    }
    if (filter === "assets") {
      const assetish =
        Number(c.models || 0) +
        Number(c.textures || 0) +
        Number(c.anims || 0) +
        Number(c.stream || 0) +
        Number(c.patches || 0) +
        Number(c.overrides || 0) +
        Number(c.assets || 0);
      return assetish > 0 || total === 0;
    }
    return false;
  }

  function renderPackageRow(item, query) {
    const groupKey = `pkg:${item.relative}`;
    const contents = item.contents || { counts: { total: 0 }, children: [], version: "" };
    const children = contents.children || [];
    const versionTag = contents.version
      ? `v${contents.version}`
      : item.detail && item.detail.startsWith("v")
      ? item.detail
      : "";

    const parentMatch =
      !query ||
      String(item.name || "").toLowerCase().includes(query) ||
      String(item.relative || "").toLowerCase().includes(query) ||
      versionTag.toLowerCase().includes(query) ||
      "package".includes(query);

    const matchingChildren = query
      ? children.filter(
          (ch) =>
            String(ch.name || "").toLowerCase().includes(query) ||
            String(ch.relative || "").toLowerCase().includes(query) ||
            childDisplayPath(ch).toLowerCase().includes(query) ||
            String(ch.badge || "").toLowerCase().includes(query) ||
            String(ch.sub_category || "").toLowerCase().includes(query)
        )
      : [];

    if (query && !parentMatch && !matchingChildren.length) return "";

    const isExpanded = state.modsExpanded.has(groupKey) || (Boolean(query) && matchingChildren.length > 0);
    const visibleChildren = query && !parentMatch && matchingChildren.length > 0 ? matchingChildren : children;
    const hitSet = new Set(matchingChildren);
    const undeclaredCount = children.filter((ch) => ch.undeclared).length;

    const childHtml = isExpanded
      ? `<div class="mod-children ${item.enabled ? "" : "pkg-disabled"}">
          ${
            visibleChildren.length
              ? visibleChildren
                  .map((ch) => {
                    const badge = String(ch.badge || ASSET_CAT_LABELS[ch.category] || "ASSET").toUpperCase();
                    const badgeCls = badge.toLowerCase();
                    const dispPath = childDisplayPath(ch);
                    const sz = ch.size_label || formatSize(ch.size || 0);
                    const isHit = Boolean(query) && hitSet.has(ch);
                    const ctrl = ch.toggleable
                      ? `<label class="geo-switch">
                           <input type="checkbox" data-toggle-kind="pkg-subitem" data-pkg-id="${esc(item.relative)}" data-pkg-subcat="${esc(ch.sub_category)}" data-pkg-subrel="${esc(ch.relative)}" ${ch.enabled ? "checked" : ""}>
                           <span class="geo-track"></span>
                         </label>`
                      : `<span class="mod-pkg-pill" title="Controlled by package master toggle">PKG</span>`;
                    return `
                      <div class="mod-child-row ${ch.enabled ? "" : "disabled"} ${ch.toggleable ? "is-toggleable" : ""} ${isHit ? "search-hit" : ""}">
                        <div class="mod-child-name-wrap">
                          <span class="mod-badge badge-${esc(badgeCls)}">${esc(badge)}</span>
                          <span class="mod-child-path" title="${esc(dispPath)}">${esc(dispPath)}</span>
                          ${ch.undeclared ? `<span class="mod-warn-tag" title="${esc(ch.warning || "Undeclared in manifest")}">Undeclared</span>` : ""}
                        </div>
                        <span class="mod-size">${esc(sz)}</span>
                        <div class="mod-ctrl">
                          <button type="button" class="icon-btn reveal-btn" data-reveal-file="${esc(ch.path)}" title="Reveal in Explorer">
                            <svg class="ic ic-14" viewBox="0 0 24 24"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>
                          </button>
                          ${ctrl}
                        </div>
                      </div>`;
                  })
                  .join("")
              : `<div class="mod-child-empty">No files inside package.</div>`
          }
        </div>`
      : "";

    return `
      <div class="mod-group-wrap ${isExpanded ? "is-expanded" : ""}">
        <div class="mod-row mod-group-row mod-pkg-row ${item.enabled ? "" : "disabled"} ${isExpanded ? "expanded" : ""}" data-group-key="${esc(groupKey)}" aria-expanded="${isExpanded}">
          <div class="mod-name-wrap">
            <button type="button" class="mod-chevron" tabindex="-1" aria-label="${isExpanded ? "Collapse package" : "Expand package"}">
              <svg class="ic ic-13 mod-chev-ic" viewBox="0 0 24 24"><path d="m9 6 6 6-6 6"/></svg>
            </button>
            <div class="mod-title-col">
              <div class="mod-title-line">
                <span class="mod-name">${esc(item.name)}</span>
                ${versionTag ? `<span class="mod-core-mark">${esc(versionTag)}</span>` : ""}
                ${undeclaredCount > 0 ? `<span class="mod-warn-tag" title="${undeclaredCount} undeclared .asi file(s) not listed in vise.mod.json">${undeclaredCount} undeclared</span>` : ""}
              </div>
              <div class="mod-sub-summary">${esc(formatPackageSummary(contents))}</div>
            </div>
          </div>
          <span class="mod-ext">PACKAGE</span>
          <span class="mod-size">${esc(item.size_label)}</span>
          <div class="mod-ctrl">
            <button type="button" class="icon-btn reveal-btn" data-reveal-file="${esc(item.path)}" title="Reveal package folder">
              <svg class="ic ic-14" viewBox="0 0 24 24"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>
            </button>
            <label class="geo-switch">
              <input type="checkbox" data-toggle-kind="asset" data-toggle-category="package" data-toggle-name="${esc(item.relative)}" ${item.enabled ? "checked" : ""}>
              <span class="geo-track"></span>
            </label>
          </div>
        </div>
        ${childHtml}
      </div>`;
  }

  function renderFolderGroupRow(group, query) {
    const groupKey = group.groupKey;
    const parentMatch =
      !query ||
      group.folderName.toLowerCase().includes(query) ||
      group.rootTag.toLowerCase().includes(query) ||
      group.dominantCategory.toLowerCase().includes(query) ||
      group.dominantBadge.toLowerCase().includes(query);

    const matchingItems = query
      ? group.items.filter(
          (i) =>
            String(i.name || "").toLowerCase().includes(query) ||
            String(i.relative || "").toLowerCase().includes(query) ||
            String(i.category || "").toLowerCase().includes(query)
        )
      : [];

    if (query && !parentMatch && !matchingItems.length) return "";

    const isExpanded = state.modsExpanded.has(groupKey) || (Boolean(query) && matchingItems.length > 0);
    const visibleItems = query && !parentMatch && matchingItems.length > 0 ? matchingItems : group.items;
    const hitSet = new Set(matchingItems);
    const isMixed = group.groupState === "mixed";
    const isOff = group.groupState === "off";
    const countLabel = isMixed
      ? `<span class="is-mixed">${group.enabledCount}/${group.totalCount} on</span>`
      : `${group.totalCount} files`;
    const groupPayload = JSON.stringify(group.items.map((i) => [i.category, i.relative]));

    const childHtml = isExpanded
      ? `<div class="mod-children">
          ${visibleItems
            .map((ch) => {
              const badge = ASSET_CAT_LABELS[ch.category] || String(ch.category || "ASSET").toUpperCase();
              const badgeCls = badge.toLowerCase();
              const disp = ch._childRel || ch.name;
              const isHit = Boolean(query) && hitSet.has(ch);
              return `
                <div class="mod-child-row is-toggleable ${ch.enabled ? "" : "disabled"} ${isHit ? "search-hit" : ""}">
                  <div class="mod-child-name-wrap">
                    <span class="mod-badge badge-${esc(badgeCls)}">${esc(badge)}</span>
                    <span class="mod-child-path" title="${esc(ch.name)}">${esc(disp)}</span>
                  </div>
                  <span class="mod-size">${esc(ch.size_label)}</span>
                  <div class="mod-ctrl">
                    <button type="button" class="icon-btn reveal-btn" data-reveal-file="${esc(ch.path)}" title="Reveal in Explorer">
                      <svg class="ic ic-14" viewBox="0 0 24 24"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>
                    </button>
                    <label class="geo-switch">
                      <input type="checkbox" data-toggle-kind="asset" data-toggle-category="${esc(ch.category)}" data-toggle-name="${esc(ch.relative)}" ${ch.enabled ? "checked" : ""}>
                      <span class="geo-track"></span>
                    </label>
                  </div>
                </div>`;
            })
            .join("")}
        </div>`
      : "";

    return `
      <div class="mod-group-wrap ${isExpanded ? "is-expanded" : ""}">
        <div class="mod-row mod-group-row mod-folder-row ${isOff ? "disabled" : ""} ${isExpanded ? "expanded" : ""}" data-group-key="${esc(groupKey)}" aria-expanded="${isExpanded}">
          <div class="mod-name-wrap">
            <button type="button" class="mod-chevron" tabindex="-1" aria-label="${isExpanded ? "Collapse folder" : "Expand folder"}">
              <svg class="ic ic-13 mod-chev-ic" viewBox="0 0 24 24"><path d="m9 6 6 6-6 6"/></svg>
            </button>
            <div class="mod-title-col">
              <div class="mod-title-line">
                <span class="mod-name">${esc(group.folderName)}</span>
                <span class="mod-core-mark">${esc(group.rootTag)}</span>
              </div>
              <div class="mod-sub-summary">${countLabel}</div>
            </div>
          </div>
          <span class="mod-ext">${esc(group.dominantBadge)}</span>
          <span class="mod-size">${esc(group.sizeLabel)}</span>
          <div class="mod-ctrl">
            <button type="button" class="icon-btn reveal-btn" data-reveal-file="${esc(group.folderPath)}" title="Reveal folder">
              <svg class="ic ic-14" viewBox="0 0 24 24"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>
            </button>
            <label class="geo-switch">
              <input type="checkbox" data-toggle-kind="asset-group" data-group-items="${esc(groupPayload)}" ${group.groupState === "on" ? "checked" : ""} ${isMixed ? 'data-indeterminate="1"' : ""}>
              <span class="geo-track"></span>
            </label>
          </div>
        </div>
        ${childHtml}
      </div>`;
  }

  function renderModRow(item) {
    if (item.kind === "asset") {
      const ext = ASSET_CAT_LABELS[item.category] || String(item.category || "ASSET").toUpperCase();
      return `
      <div class="mod-row ${item.enabled ? "" : "disabled"}">
        <div class="mod-name-wrap">
          <span class="mod-name">${esc(item.name)}</span>
          ${item.detail ? `<span class="mod-core-mark">${esc(item.detail)}</span>` : ""}
        </div>
        <span class="mod-ext">${esc(ext)}</span>
        <span class="mod-size">${esc(item.size_label)}</span>
        <div class="mod-ctrl">
          <button type="button" class="icon-btn reveal-btn" data-reveal-file="${esc(item.path)}" title="Reveal in Explorer">
            <svg class="ic ic-14" viewBox="0 0 24 24"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>
          </button>
          <label class="geo-switch">
            <input type="checkbox" data-toggle-kind="asset" data-toggle-category="${esc(item.category)}" data-toggle-name="${esc(item.relative)}" ${item.enabled ? "checked" : ""}>
            <span class="geo-track"></span>
          </label>
        </div>
      </div>`;
    }
    const ext = item.kind === "plugin" ? "ASI" : "LUAU";
    return `
      <div class="mod-row ${item.enabled ? "" : "disabled"}">
        <div class="mod-name-wrap">
          <span class="mod-name">${esc(item.name)}</span>
          ${item.is_core ? `<span class="mod-core-mark">Core</span>` : ""}
        </div>
        <span class="mod-ext">${ext}</span>
        <span class="mod-size">${esc(item.size_label)}</span>
        <div class="mod-ctrl">
          <button type="button" class="icon-btn reveal-btn" data-reveal-file="${esc(item.path)}" title="Reveal in Explorer">
            <svg class="ic ic-14" viewBox="0 0 24 24"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>
          </button>
          <label class="geo-switch">
            <input type="checkbox" data-toggle-kind="${item.kind}" data-toggle-name="${esc(item.name)}" ${item.enabled ? "checked" : ""}>
            <span class="geo-track"></span>
          </label>
        </div>
      </div>`;
  }

  function fmtCompact(n) {
    const v = Number(n || 0);
    if (v >= 1_000_000) return `${(v / 1_000_000).toFixed(1)}M`;
    if (v >= 10_000) return `${(v / 1_000).toFixed(1)}K`;
    return v.toLocaleString("en-US");
  }

  async function loadHubCatalog(page = 1, refreshUpdates = false) {
    const h = state.hub;
    h.hubUrl = state.data.settings.hub_url;
    const request = h.request = (h.request || 0) + 1;
    h.loading = true;
    h.error = "";
    h.items = [];
    const runnerId = activeRunner()?.id;
    const key = JSON.stringify([h.hubUrl, runnerId]);
    if (refreshUpdates || h.updateKey !== key) {
      h.updateKey = key;
      h.updates = {};
      h.installed = [];
      const check = h.check = callApi("check_hub_updates");
      check.then(status => {
        if (h.check !== check) return;
        h.updates = status.updates || {};
        h.installed = status.installed || [];
        if (!status.ok) showToast(status.error, "warn");
        if (!h.loading) renderHubCatalog();
      });
    }
    renderHubCatalog();
    const res = await callApi("browse_hub_mods", $("#hub-search").value, h.category,
      $("#hub-type").value, h.sort, page, 24, runnerId);
    if (request !== h.request) return;
    h.loading = false;
    h.hubUrl = res.hub_url || state.data.settings.hub_url;
    h.error = res.ok ? "" : res.error || "Catalog request failed.";
    h.items = res.items || [];
    h.page = res.page || 1;
    h.pages = res.pages || 1;
    h.total = res.total || 0;
    renderHubCatalog();
  }

  async function installFromHub(slug, release = null) {
    if (!activeRunner()) return showToast("Select an installation on Play first.", "warn");
    if (state.hub.installingSlug) return showToast("Another mod is installing.", "info");
    closeModal();
    state.hub.installingSlug = slug;
    showToast("Downloading and verifying " + (release?.title || slug) + "...", "info");
    renderHubCatalogPreservingScroll();
    const res = await callApi("install_hub_mod", slug, release?.download_url || "",
      release?.sha256 || "", release?.file_name || "", activeRunner().id);
    if (!res.ok) {
      state.hub.installingSlug = "";
      showToast(res.error || "Mod installation failed.", "error");
      renderHubCatalogPreservingScroll();
    }
  }

  function renderHubCatalogPreservingScroll() {
    const scroller = $("#hub-list");
    const prevTop = scroller ? scroller.scrollTop : state.hubScroll;
    renderHubCatalog();
    const next = $("#hub-list");
    if (next && prevTop > 0) {
      state.hubScroll = prevTop;
      requestAnimationFrame(() => {
        next.scrollTop = prevTop;
      });
    }
  }

  function hubEntrySlug(entry) {
    if (typeof entry === "string") return entry;
    return entry && typeof entry.slug === "string" ? entry.slug : "";
  }

  function hubInstalledSlugSet(list) {
    const out = new Set();
    for (const entry of list || []) {
      const s = hubEntrySlug(entry);
      if (s) out.add(s);
    }
    return out;
  }

  function refreshHubStatusInPlace() {
    const h = state.hub;
    const runnerId = activeRunner()?.id;
    h.updateKey = JSON.stringify([h.hubUrl, runnerId]);
    const check = h.check = callApi("check_hub_updates");
    check.then((status) => {
      if (h.check !== check) return;
      if (Array.isArray(status.installed)) {
        h.installed = status.installed;
      }
      if (status.ok && status.updates && typeof status.updates === "object") {
        h.updates = status.updates;
      }
      if (Array.isArray(h.items) && h.items.length) {
        const installedSet = hubInstalledSlugSet(h.installed);
        h.items.forEach((item) => {
          item.installed = installedSet.has(item.slug);
          const hasUpd = Boolean(h.updates && h.updates[item.slug]);
          item.update_available = hasUpd;
          item.has_update = hasUpd;
        });
      }
      if (!h.loading && isHub()) renderHubCatalogPreservingScroll();
      paintHubBadge();
    });
  }

  async function removeHubMod(slug) {
    closeModal();
    const res = await callApi("uninstall_hub_mod", slug, activeRunner()?.id);
    showToast(res.ok ? "Mod uninstalled." : res.error, res.ok ? "success" : "error");
    if (res.ok) {
      state.hub.installed = (state.hub.installed || []).filter((entry) => hubEntrySlug(entry) !== slug);
      delete state.hub.updates[slug];
      (state.hub.items || []).forEach((item) => {
        if (item.slug === slug) {
          item.installed = false;
          item.update_available = false;
          item.has_update = false;
        }
      });
      renderHubCatalogPreservingScroll();
      refreshHubStatusInPlace();
    }
  }

  async function openInstallPrompt(slug) {
    if (!slug) return;
    state.modsView = "hub";
    if (state.page !== "mods") {
      await switchPage("mods", { silent: true });
    } else {
      applyModsView(true);
    }
    await openHubDetail(slug, { fromLink: true });
  }

  async function openHubDetail(slug, { fromLink = false } = {}) {
    openModal(fromLink ? "Install Mod" : "Mod details", "Loading " + esc(slug) + "...");
    const token = $("#modal-body").firstChild;
    const res = await callApi("get_hub_mod", slug);
    if ($("#modal-body").firstChild !== token || $("#modal-backdrop").hidden) return;
    if (!res.ok) {
      openModal("Could not load mod", esc(res.error), [
        { label: "Close", onClick: closeModal },
        { label: "Retry", cls: "btn-white", onClick: () => openHubDetail(slug, { fromLink }) },
      ]);
      return;
    }
    const m = res.item;
    const installs = (state.data && state.data.installs) || [];
    const active = activeRunner();
    const buttons = [{ label: fromLink ? "Cancel" : "Close", onClick: closeModal }];
    if (m.installed) buttons.push({ label: "Uninstall", onClick: () => removeHubMod(slug) });
    if (!m.installed || m.update_available || state.hub.updates?.[slug]) {
      buttons.push({
        label: m.installed ? "Update" : fromLink ? "Install Mod" : "Install",
        cls: "btn-white",
        onClick: () => installFromHub(slug, m),
      });
    }
    const files = m.files || m.file_list || [m.file_name || m.slug];
    const list = Array.isArray(files) ? files.map(f => f?.path || f?.name || f).join("\n") : files;
    const changes = Array.isArray(m.changelog)
      ? m.changelog.map(c => c?.notes || c?.changes || c).join("\n") : m.changelog;
    const targetBar = installs.length > 1
      ? `<div class="hub-target-bar">
           <label for="hub-detail-runner">Install to</label>
           <select class="ctrl-input ctrl-xs" id="hub-detail-runner">${installs
             .map(inst => `<option value="${esc(inst.id)}" ${active && inst.id === active.id ? "selected" : ""}>${esc(inst.title)}</option>`)
             .join("")}</select>
         </div>`
      : active
      ? `<div class="hub-target-bar"><span>Install to</span><strong>${esc(active.title)}</strong></div>`
      : `<div class="hub-target-bar is-warn"><span>No GTA VI installation selected — pick a runner folder on Play first.</span></div>`;
    openModal(fromLink ? `Install ${m.title}` : m.title, `
      <div class="hub-detail">
        <div class="hub-gallery">${[m.cover_url, ...(m.screenshots || [])].filter(Boolean).map(src =>
          '<img alt="" src="' + esc(src) + '">').join("")}</div>
        ${targetBar}
        <strong>${esc(m.author)} ${m.verified_author ? "&#10003;" : ""} / ${esc(m.latest_version)}</strong>
        <p>${esc(m.summary)}</p>
        <h4>Files</h4><pre>${esc(list)}</pre>
        <h4>SHA-256</h4><code>${esc(m.sha256 || "Checked on download")}</code>
        <h4>Changelog</h4><pre>${esc(changes || "No release notes.")}</pre>
      </div>`, buttons);
    const runnerSel = $("#hub-detail-runner");
    if (runnerSel) {
      runnerSel.onchange = async (e) => {
        await selectRunner(e.target.value);
        openHubDetail(slug, { fromLink });
      };
    }
  }

  function renderHubCatalog() {
    const listEl = $("#hub-list");
    const footEl = $("#hub-foot");
    const h = state.hub;
    const source = $("#hub-source");
    if (source) source.textContent = h.hubUrl + "  /  " + (activeRunner()?.title || "Select an installation on Play");
    const typeLabels = { script: "LUAU", plugin: "ASI", preset: "VPATCH", texture: "TEXTURE", pack: "PACK" };

    for (const item of h.items) {
      if (item.update_available) h.updates[item.slug] = item;
    }
    paintHubBadge();
    if (h.loading) {
      listEl.innerHTML = `<div class="empty-block"><strong>Loading catalog...</strong></div>`;
      footEl.innerHTML = `<span>Source: ${esc(h.hubUrl)}</span><span>SHA-256 verified downloads</span>`;
      return;
    }

    if (h.error) {
      listEl.innerHTML = `
        <div class="empty-block">
          <strong>Could not reach ${esc(h.hubUrl)}</strong>
          <div>${esc(h.error)}</div>
          <div class="hub-empty-actions">
            <button type="button" class="btn-white btn-xs" id="btn-hub-retry">Retry</button>
            <button type="button" class="btn-outline btn-xs" id="btn-hub-prefs">Hub URL Settings</button>
            <button type="button" class="btn-outline btn-xs" data-external="${esc(h.hubUrl)}">Open in Browser</button>
          </div>
        </div>`;
      const retry = $("#btn-hub-retry");
      if (retry) retry.onclick = () => loadHubCatalog(1);
      const prefsBtn = $("#btn-hub-prefs");
      if (prefsBtn) prefsBtn.onclick = openPreferencesModal;
      footEl.innerHTML = `<span>Source: ${esc(h.hubUrl)}</span><span>Offline / unreachable</span>`;
      return;
    }

    if (!h.items.length) {
      listEl.innerHTML = `<div class="empty-block"><strong>No mods matched</strong>Try clearing your search or choosing another category.</div>`;
      footEl.innerHTML = `<span>0 mods matched</span><span>Source: ${esc(h.hubUrl)}</span>`;
      return;
    }

    const cards = h.items
      .map((m) => {
        const tLbl = typeLabels[m.mod_type] || String(m.mod_type || "MOD").toUpperCase();
        const isInstalling = h.installingSlug === m.slug;
        const hasNative = Array.isArray(m.risk_flags) && m.risk_flags.includes("native_binary");
        const thumb = m.cover_url
          ? `<img src="${esc(m.cover_url)}" alt="${esc(m.title)}" loading="lazy">`
          : `<div class="hub-thumb-fallback">${esc(tLbl)}</div>`;
        const hasUpdate = m.update_available || h.updates[m.slug];
        const btnText = isInstalling ? "Installing..." : hasUpdate ? "Update" : m.installed ? "Installed" : "Install";
        const btnCls = m.installed ? "btn-outline btn-xs hub-install-btn" : "btn-white btn-xs hub-install-btn";
        return `
          <div class="hub-card" data-hub-slug="${esc(m.slug)}">
            <div class="hub-thumb">
              ${thumb}
              <span class="hub-type-tag ${hasNative ? "is-native" : ""}" title="${hasNative ? "Native C++ ASI plugin" : esc(tLbl)}">${esc(tLbl)}</span>
            </div>
            <div class="hub-info">
              <div class="hub-top">
                <button class="hub-title" title="${esc(m.title)}">${esc(m.title)}</button>
                <span class="hub-ver">${esc(m.latest_version ? "v" + m.latest_version : "")}</span>
              </div>
              <p class="hub-summary">${esc(m.summary)}</p>
              <div class="hub-bottom">
                <div class="hub-meta">
                  <span>${esc(m.author_display || m.author)}${m.verified_author ? ' <span class="hub-verified" title="Verified creator">✓</span>' : ""}</span>
                  <span>↓ ${fmtCompact(m.downloads)}</span>
                  <span>${esc(m.size_label || "")}</span>
                </div>
                <div class="hub-actions">
                  <button type="button" class="${btnCls}" data-hub-install="${esc(m.slug)}" ${isInstalling ? "disabled" : ""}>${btnText}</button>

                </div>
              </div>
            </div>
          </div>`;
      })
      .join("");

    const pager =
      h.pages > 1
        ? `<div class="hub-pager">
             <button type="button" class="btn-outline btn-xs" id="hub-prev" ${h.page <= 1 ? "disabled" : ""}>Prev</button>
             <span class="mono-path">Page ${h.page} / ${h.pages}</span>
             <button type="button" class="btn-outline btn-xs" id="hub-next" ${h.page >= h.pages ? "disabled" : ""}>Next</button>
           </div>`
        : "";

    listEl.innerHTML = `<div class="hub-grid">${cards}</div>${pager}`;
    const prev = $("#hub-prev");
    if (prev) prev.onclick = () => loadHubCatalog(h.page - 1);
    const next = $("#hub-next");
    if (next) next.onclick = () => loadHubCatalog(h.page + 1);

    footEl.innerHTML = `<span>${fmtCompact(h.total)} mod${h.total === 1 ? "" : "s"} on ${esc(h.hubUrl)}</span><span>SHA-256 verified on install</span>`;
  }

  function renderMods() {
    const active = activeRunner();
    const patches = state.modsFilter === "patches";
    $("#patch-panel").hidden = !patches;
    $("#mod-list").hidden = patches;
    $("#mods-foot").hidden = patches;
    $("#mods-search").closest(".search-wrap").hidden = patches;
    const userPlugins = state.mods.plugins.filter((p) => !p.is_core);
    const corePlugins = state.mods.plugins.filter((p) => p.is_core);
    const scripts = state.mods.scripts;
    const assets = state.mods.assets || [];
    const packages = assets.filter((a) => a.category === "package");
    const looseAssets = assets.filter((a) => a.category !== "package");
    const groupedLoose = groupLooseAssets(looseAssets);

    const subParts = [];
    if (active) {
      subParts.push(active.title);
      if (packages.length) subParts.push(`${packages.length} package${packages.length === 1 ? "" : "s"}`);
      subParts.push(`${userPlugins.length} user mod${userPlugins.length === 1 ? "" : "s"}`);
      subParts.push(`${scripts.length} script${scripts.length === 1 ? "" : "s"}`);
      subParts.push(`${groupedLoose.length} asset ${groupedLoose.length === 1 ? "item" : "items"}`);
      subParts.push(`${corePlugins.length} core module${corePlugins.length === 1 ? "" : "s"}`);
    }
    $("#mods-sub").textContent = active
      ? subParts.join("  ·  ")
      : "Select an installation on Play to manage mods.";

    if (patches) return;

    const q = state.modsQuery.trim().toLowerCase();
    const matchesFlat = (item) =>
      !q ||
      item.name.toLowerCase().includes(q) ||
      (item.category && item.category.toLowerCase().includes(q)) ||
      (item.detail && item.detail.toLowerCase().includes(q));

    const renderLooseEntry = (entry) =>
      entry.kind === "folder_group"
        ? renderFolderGroupRow(entry, q)
        : matchesFlat(entry)
        ? renderModRow(entry)
        : "";

    const renderPkgList = (list) => list.map((pkg) => renderPackageRow(pkg, q)).filter(Boolean);
    const renderLooseList = (list) => list.map(renderLooseEntry).filter(Boolean);

    const listEl = $("#mod-list");
    if (!active) {
      listEl.innerHTML = `<div class="empty-block"><strong>No installation selected</strong>Choose a runner folder on the Play page first.</div>`;
      $("#mods-foot").textContent = "";
      return;
    }

    let html = "";
    if (state.modsFilter === "all") {
      const pkgRows = renderPkgList(packages);
      const userGroup = [...userPlugins, ...scripts].filter(matchesFlat);
      const looseRows = renderLooseList(groupedLoose);
      const coreGroup = corePlugins.filter(matchesFlat);
      if (pkgRows.length) {
        html += `<div class="mod-group-head"><span>Mod Packages</span><span>${pkgRows.length}</span></div>`;
        html += pkgRows.join("");
      }
      if (userGroup.length) {
        html += `<div class="mod-group-head"><span>User Mods &amp; Scripts</span><span>${userGroup.length}</span></div>`;
        html += userGroup.map(renderModRow).join("");
      }
      if (looseRows.length) {
        html += `<div class="mod-group-head"><span>Models, Textures &amp; Assets</span><span>${looseRows.length}</span></div>`;
        html += looseRows.join("");
      }
      if (coreGroup.length) {
        html += `<div class="mod-group-head"><span>Core VISE Modules</span><span>${coreGroup.length}</span></div>`;
        html += coreGroup.map(renderModRow).join("");
      }
    } else if (state.modsFilter === "user") {
      const pkgRows = renderPkgList(packages.filter((p) => packageMatchesFilter(p, "user")));
      const pluginRows = userPlugins.filter(matchesFlat).map(renderModRow);
      if (pkgRows.length) {
        html += `<div class="mod-group-head"><span>Mod Packages</span><span>${pkgRows.length}</span></div>`;
        html += pkgRows.join("");
      }
      if (pluginRows.length) {
        if (pkgRows.length) html += `<div class="mod-group-head"><span>User ASI Plugins</span><span>${pluginRows.length}</span></div>`;
        html += pluginRows.join("");
      }
    } else if (state.modsFilter === "script") {
      const pkgRows = renderPkgList(packages.filter((p) => packageMatchesFilter(p, "script")));
      const scriptRows = scripts.filter(matchesFlat).map(renderModRow);
      if (pkgRows.length) {
        html += `<div class="mod-group-head"><span>Script Packages</span><span>${pkgRows.length}</span></div>`;
        html += pkgRows.join("");
      }
      if (scriptRows.length) {
        if (pkgRows.length) html += `<div class="mod-group-head"><span>Standalone Scripts</span><span>${scriptRows.length}</span></div>`;
        html += scriptRows.join("");
      }
    } else if (state.modsFilter === "assets") {
      const pkgRows = renderPkgList(packages.filter((p) => packageMatchesFilter(p, "assets")));
      const looseRows = renderLooseList(groupedLoose);
      if (pkgRows.length) {
        html += `<div class="mod-group-head"><span>Asset &amp; Mod Packages</span><span>${pkgRows.length}</span></div>`;
        html += pkgRows.join("");
      }
      if (looseRows.length) {
        if (pkgRows.length) html += `<div class="mod-group-head"><span>Models, Textures &amp; Overrides</span><span>${looseRows.length}</span></div>`;
        html += looseRows.join("");
      }
    } else if (state.modsFilter === "core") {
      const rows = corePlugins.filter(matchesFlat);
      if (rows.length) html = rows.map(renderModRow).join("");
    }

    if (!html) {
      html = q
        ? `<div class="empty-block"><strong>No matching items</strong>Try clearing your search or switching filters.</div>`
        : `<div class="empty-block"><strong>Nothing installed in this category</strong>Drag and drop any .asi, .luau, .zdr/.zft model, .dgtex texture, .vpatch.json, or .zip onto this window to install.</div>`;
    }
    listEl.innerHTML = html;
    listEl.querySelectorAll('input[data-indeterminate="1"]').forEach((el) => {
      el.indeterminate = true;
    });

    const all = [...state.mods.plugins, ...scripts, ...assets];
    const enabledCount = all.filter((x) => x.enabled).length;
    $("#mods-foot").innerHTML = `<span>${enabledCount} of ${all.length} enabled</span><span>Drag &amp; drop mod files anywhere to install</span>`;
  }

  // ---------------------------------------------------------------------------
  // Mods: XML tuning patches
  // ---------------------------------------------------------------------------

  async function loadPresets() {
    const res = await callApi("get_presets");
    if (res.ok) {
      state.presets = { presets: res.presets || [], conflicts: res.conflicts || [] };
      renderPresets();
    }
  }

  function renderPresets() {
    const { presets, conflicts } = state.presets;
    const card = $("#conflict-card");
    card.hidden = conflicts.length === 0;
    if (conflicts.length > 0) {
      $("#conflict-summary").textContent = `${conflicts.length} overlapping patch conflict${conflicts.length === 1 ? "" : "s"}`;
      $("#conflict-list").hidden = !state.conflictsExpanded;
      $("#btn-toggle-conflicts").textContent = state.conflictsExpanded ? "Hide" : "Inspect";
      $("#conflict-list").innerHTML = conflicts
        .map(
          (c) => `<div class="conflict-item"><strong>${esc(c.target)}</strong> · <code>${esc(c.path)}</code> (${esc(c.field)}) — ${esc(c.mod_a)} vs ${esc(c.mod_b)}</div>`
        )
        .join("");
    }

    const wrap = $("#preset-groups");
    if (!presets.length) {
      wrap.innerHTML = `<div class="empty-block"><strong>No XML tuning presets found</strong>Place preset packs in <code>mods/patches/</code> or drop a preset archive onto this window.</div>`;
      return;
    }

    const groups = new Map();
    presets.forEach((p) => {
      const key = p.group || "__independent__";
      if (!groups.has(key)) groups.set(key, []);
      groups.get(key).push(p);
    });

    wrap.innerHTML = Array.from(groups.entries())
      .map(([group, items]) => {
        const isRadio = group !== "__independent__";
        const tiles = items
          .map(
            (p) => `
            <div class="preset-tile ${p.enabled ? "enabled" : ""}">
              <div class="preset-tile-top">
                <div>
                  <h4>${esc(p.title)}</h4>
                  <p>${esc(p.description || p.relative_dir)}</p>
                </div>
                <label class="geo-switch">
                  <input type="checkbox" data-preset-id="${esc(p.id)}" ${p.enabled ? "checked" : ""}>
                  <span class="geo-track"></span>
                </label>
              </div>
              <div class="preset-meta">
                <span>${p.patch_count} patch${p.patch_count === 1 ? "" : "es"}</span>
                ${p.missing_patches && p.missing_patches.length ? `<span class="warn-text">${p.missing_patches.length} missing</span>` : ""}
              </div>
            </div>`
          )
          .join("");
        return `
          <div class="preset-group">
            <div class="preset-group-head">
              <h3>${esc(isRadio ? group : "Independent Presets")}</h3>
              <span>${isRadio ? "Choose one" : "Mix & match"}</span>
            </div>
            <div class="preset-grid">${tiles}</div>
          </div>`;
      })
      .join("");
  }

  // ---------------------------------------------------------------------------
  // Page 4: CONFIG (vise.ini)
  // ---------------------------------------------------------------------------

  async function loadConfig() {
    const res = await callApi("get_config");
    if (res.ok) {
      state.config = res;
      state.guidedDraft = { ...(res.values || {}) };
      state.rawDraft = res.raw || "";
      state.configDirty = false;
      renderConfig();
    }
  }

  function updateDirtyUI() {
    $("#btn-config-save").hidden = !state.configDirty;
    $("#btn-config-revert").hidden = !state.configDirty;
    $("#dot-dirty").hidden = !state.configDirty;
    renderGlobal();
  }

  function renderConfig() {
    const cfg = state.config;
    $("#btn-config-save").hidden = !state.configDirty;
    $("#btn-config-revert").hidden = !state.configDirty;
    $("#dot-dirty").hidden = !state.configDirty;

    if (!cfg || !cfg.has_runner) {
      $("#config-guided-groups").innerHTML = `<div class="empty-block"><strong>No installation selected</strong>Select a runner folder on Play first.</div>`;
      $("#raw-ini-path").textContent = "vise.ini";
      $("#raw-ini-editor").value = "";
      return;
    }

    $("#raw-ini-path").textContent = cfg.path;
    if ($("#raw-ini-editor").value !== state.rawDraft) {
      $("#raw-ini-editor").value = state.rawDraft;
    }

    const groups = new Map();
    (cfg.fields || []).forEach((f) => {
      if (!groups.has(f.group)) groups.set(f.group, []);
      groups.get(f.group).push(f);
    });

    const groupHtml = (group, fields) => {
      const rows = fields
        .map((f) => {
          const k = `${f.section}.${f.key}`;
          const cur = state.guidedDraft[k] ?? f.default;
          let ctrl = "";
          if (f.kind === "bool") {
            const checked = ["true", "1", "yes", "on"].includes(String(cur).toLowerCase());
            ctrl = `<label class="geo-switch"><input type="checkbox" data-ini-key="${esc(k)}" ${checked ? "checked" : ""}><span class="geo-track"></span></label>`;
          } else if (f.kind === "select") {
            const opts = f.options.includes(cur) ? f.options : [...f.options, cur];
            ctrl = `<select class="ctrl-input" data-ini-key="${esc(k)}">${opts
              .map((o) => `<option value="${esc(o)}" ${o === cur ? "selected" : ""}>${esc(o)}</option>`)
              .join("")}</select>`;
          } else {
            ctrl = `<input type="number" class="ctrl-input" data-ini-key="${esc(k)}" min="${f.min}" max="${f.max}" value="${esc(cur)}">`;
          }
          return `
              <div class="cfg-row">
                <div>
                  <div class="cfg-title">${esc(f.title)}</div>
                  <div class="cfg-desc">${esc(f.description)}</div>
                </div>
                ${ctrl}
              </div>`;
        })
        .join("");
      return `<div class="cfg-group" data-cfg-group="${esc(group)}"><h3>${esc(group)}</h3>${rows}</div>`;
    };

    // Runtime (4) stays left. In-Game (3) and Luau Runtime (2) share the right
    // column so neither side exceeds five compact rows.
    const columnNames = [["Runtime"], ["In-Game", "Luau Runtime"]];
    const placed = new Set();
    const columns = columnNames.map((names) =>
      names
        .filter((name) => groups.has(name))
        .map((name) => {
          placed.add(name);
          return groupHtml(name, groups.get(name));
        })
        .join("")
    );
    for (const [name, fields] of groups) {
      if (placed.has(name)) continue;
      const target = columns[0].length <= columns[1].length ? 0 : 1;
      columns[target] += groupHtml(name, fields);
    }
    $("#config-guided-groups").innerHTML = columns
      .map((html) => `<div class="cfg-col">${html}</div>`)
      .join("");
  }

  async function saveConfig() {
    if (!state.config || !state.config.has_runner) return;
    const res =
      state.configSubtab === "raw"
        ? await callApi("save_config_raw", state.rawDraft)
        : await callApi("save_config_guided", state.guidedDraft);
    if (res.ok) {
      state.config = res.config;
      state.guidedDraft = { ...(res.config.values || {}) };
      state.rawDraft = res.config.raw || "";
      state.configDirty = false;
      renderConfig();
      renderGlobal();
      showToast("Saved vise.ini", "success");
    } else {
      showToast(res.error || "Could not save vise.ini", "error");
    }
  }

  // ---------------------------------------------------------------------------
  // Page 5: LOGS
  // ---------------------------------------------------------------------------

  async function loadLogs() {
    const res = await callApi("get_logs");
    if (res.ok) {
      state.logs = res;
      renderLogs();
    }
  }

  function renderLogs() {
    const term = $("#log-terminal");
    const foot = $("#log-footer");
    if (!state.logs.exists) {
      term.innerHTML = `<div class="empty-block"><strong>No vise.log found</strong>Launch the game once with VISE enabled to generate diagnostic logs.</div>`;
      foot.textContent = state.logs.path || "";
      return;
    }

    const q = state.logsQuery.trim().toLowerCase();
    const lines = (state.logs.lines || []).filter((l) => {
      if (state.logsLevel !== "ALL" && l.level !== state.logsLevel) return false;
      if (q && !l.raw.toLowerCase().includes(q)) return false;
      return true;
    });

    if (!lines.length) {
      term.innerHTML = `<div class="empty-block"><strong>No matching log entries</strong>Clear your search or filter.</div>`;
    } else {
      term.innerHTML = lines
        .map(
          (l) => `
          <div class="log-line ${esc(l.level)}">
            <span class="log-num">${l.number}</span>
            <span class="log-lvl ${esc(l.level)}">${esc(l.level)}</span>
            <span class="log-msg">${l.plugin ? `<span class="log-plugin">[${esc(l.plugin)}]</span>` : ""}${esc(l.message || l.raw)}</span>
          </div>`
        )
        .join("");
      term.scrollTop = term.scrollHeight;
    }

    const s = state.logs.summary || {};
    foot.innerHTML = `<span>${lines.length} shown · ${s.ERROR || 0} errors · ${s.WARN || 0} warnings</span><span class="mono-path">${esc(state.logs.path)}</span>`;
  }

  function setLiveTail(enabled) {
    state.logsLive = Boolean(enabled);
    if (state.logsTimer) {
      clearInterval(state.logsTimer);
      state.logsTimer = null;
    }
    if (state.logsLive && state.page === "logs") {
      state.logsTimer = setInterval(loadLogs, 1500);
    }
  }

  // ---------------------------------------------------------------------------
  // Activity Drawer & Modals
  // ---------------------------------------------------------------------------

  function renderActivity() {
    const list = $("#activity-list");
    const items = (state.data && state.data.activity) || [];
    if (!items.length) {
      list.innerHTML = `<div class="empty-block" style="padding:28px 12px">No activity logged yet.</div>`;
      return;
    }
    list.innerHTML = items
      .slice()
      .reverse()
      .map(
        (e) => `<div class="act-row ${esc(e.level)}"><span class="act-time">${esc(e.time)}</span>${esc(e.message)}</div>`
      )
      .join("");
  }

  function toggleDrawer(forceOpen) {
    const drawer = $("#activity-drawer");
    const backdrop = $("#drawer-backdrop");
    const next = typeof forceOpen === "boolean" ? forceOpen : !drawer.classList.contains("open");
    drawer.classList.toggle("open", next);
    backdrop.hidden = !next;
    clearGamepadFocus();
    syncInputGlyphs();
  }

  function openModal(title, bodyHtml, buttons = []) {
    $("#modal-body").onclick = null;
    $("#modal-title").textContent = title;
    $("#modal-body").innerHTML = bodyHtml;
    const footer = $("#modal-footer");
    footer.innerHTML = "";
    buttons.forEach((b) => {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = b.cls || "btn-outline";
      btn.textContent = b.label;
      btn.onclick = b.onClick;
      footer.appendChild(btn);
    });
    $("#modal-backdrop").hidden = false;
    clearGamepadFocus();
    syncInputGlyphs();
  }

  function closeModal() {
    $("#modal-backdrop").hidden = true;
    clearGamepadFocus();
    syncInputGlyphs();
  }

  function showReleaseNotes() {
    const rel = state.data && state.data.release;
    if (!rel) {
      callApi("check_updates");
      return;
    }
    openModal(`VISE ${rel.tag} Release Notes`, rel.notes_html, [
      { label: "Open on GitHub", cls: "btn-outline", onClick: () => callApi("open_external_url", rel.html_url) },
      { label: "Close", cls: "btn-white", onClick: closeModal },
    ]);
  }

  async function browseGameFolder() {
    const res = await callApi("set_game_dir");
    if (!res.ok) {
      if (!res.cancelled) showToast(res.error || "Could not set Game Folder", "error");
      return false;
    }
    state.data = res.state;
    renderGlobal();
    const label = $("#pref-game-path");
    if (label) label.textContent = res.state.game_dir;
    return true;
  }

  function openPreferencesModal() {
    const curTheme = (state.data && state.data.settings.theme) || "vice-dusk";
    const autoCheck = state.data ? Boolean(state.data.settings.auto_check_updates) : true;
    const hubUrl = (state.data && state.data.settings.hub_url) || "https://vise.website";
    const hasStartMenu = Boolean(state.data?.app?.start_menu_shortcut);
    const hasDesktop = Boolean(state.data?.app?.desktop_shortcut);
    openModal(
      "Preferences",
      `
      <div class="cfg-row" style="padding-top:2px">
        <div>
          <div class="cfg-title">Game Folder</div>
          <div class="cfg-desc" id="pref-game-path" style="overflow-wrap:anywhere">${esc(state.data?.game_dir_valid ? state.data.game_dir : "Optional · Choose the GTA VI 1.0.2.1 folder containing game_scarlett_master.exe.")}</div>
        </div>
        <button type="button" class="btn-white" id="pref-game">Browse…</button>
      </div>
      <div class="cfg-row">
        <div>
          <div class="cfg-title">Theme</div>
          <div class="cfg-desc">Matches vise.website Vice Dusk and Midnight palettes.</div>
        </div>
        <select class="ctrl-input" id="pref-theme">
          <option value="vice-dusk" ${curTheme === "vice-dusk" ? "selected" : ""}>Vice Dusk</option>
          <option value="midnight" ${curTheme === "midnight" ? "selected" : ""}>Midnight</option>
        </select>
      </div>
      <div class="cfg-row">
        <div>
          <div class="cfg-title">Check for updates on startup</div>
          <div class="cfg-desc">Checks GitHub for new VISE and VISE Manager releases automatically.</div>
        </div>
        <label class="geo-switch">
          <input type="checkbox" id="pref-auto" ${autoCheck ? "checked" : ""}>
          <span class="geo-track"></span>
        </label>
      </div>
      <div class="cfg-row">
        <div>
          <div class="cfg-title">Subtle UI click sounds</div>
          <div class="cfg-desc">Soft mechanical click audio on navigation and toggles.</div>
        </div>
        <label class="geo-switch">
          <input type="checkbox" id="pref-sounds" ${state.uiSounds ? "checked" : ""}>
          <span class="geo-track"></span>
        </label>
      </div>
      <div class="cfg-row">
        <div>
          <div class="cfg-title">Mod Hub URL</div>
          <div class="cfg-desc">Catalog server for the Hub tab.</div>
        </div>
        <input type="url" class="ctrl-input" id="pref-hub-url" value="${esc(hubUrl)}" placeholder="https://vise.website" style="min-width:210px">
      </div>
      <div class="cfg-row">
        <div>
          <div class="cfg-title">Open vise:// links in Manager</div>
          <div class="cfg-desc">${state.data && state.data.app && state.data.app.protocol_registered ? "Registered — clicking Install on vise.website opens this app directly." : "Register so clicking Install on vise.website opens this app directly."}</div>
        </div>
        <button class="btn-outline btn-xs" id="pref-register">${state.data && state.data.app && state.data.app.protocol_registered ? "Re-register" : "Register"}</button>
      </div>
      <div class="cfg-row">
        <div>
          <div class="cfg-title">Start Menu shortcut</div>
          <div class="cfg-desc">Add VISE Manager to the Start Menu to find it in Windows search. Re-create it if you moved the app.</div>
        </div>
        <button type="button" class="btn-outline btn-xs" id="pref-shortcut-start">${hasStartMenu ? "Re-create in Start Menu" : "Add to Start Menu"}</button>
      </div>
      <div class="cfg-row">
        <div>
          <div class="cfg-title">Desktop shortcut</div>
          <div class="cfg-desc">Place a VISE Manager shortcut on your desktop. Re-create it if you moved the app.</div>
        </div>
        <button type="button" class="btn-outline btn-xs" id="pref-shortcut-desktop">${hasDesktop ? "Re-create on Desktop" : "Add to Desktop"}</button>
      </div>
      <div class="cfg-row" style="border-bottom:none">
        <div>
          <div class="cfg-title">Settings folder</div>
          <div class="cfg-desc">Open the folder storing manager-settings.json.</div>
        </div>
        <button type="button" class="btn-outline btn-xs" id="pref-open-dir">Open Folder</button>
      </div>
      `,
      [{ label: "Done", cls: "btn-white", onClick: closeModal }]
    );

    $("#pref-game").onclick = browseGameFolder;
    $("#pref-register").onclick = async () => {
      const result = await callApi("register_protocol");
      showToast(result.ok ? "Registered vise:// links." : result.error, result.ok ? "success" : "error");
    };
    const addShortcut = async (btn, place, label, message) => {
      btn.disabled = true;
      const res = await callApi("create_shortcut", place);
      btn.disabled = false;
      if (!res.ok) return showToast(res.error || "Could not create the shortcut", "error");
      state.data = res.state;
      btn.textContent = label;
      showToast(message, "success");
    };
    $("#pref-shortcut-start").onclick = (e) =>
      addShortcut(e.currentTarget, "start_menu", "Re-create in Start Menu", "Added VISE Manager to the Start Menu.");
    $("#pref-shortcut-desktop").onclick = (e) =>
      addShortcut(e.currentTarget, "desktop", "Re-create on Desktop", "Added VISE Manager to the desktop.");
    $("#pref-theme").onchange = async (e) => {
      const res = await callApi("update_preferences", { theme: e.target.value });
      if (res.ok) {
        state.data = res.state;
        renderGlobal();
      }
    };
    $("#pref-auto").onchange = async (e) => {
      const res = await callApi("update_preferences", { auto_check_updates: e.target.checked });
      if (res.ok) state.data = res.state;
    };
    $("#pref-sounds").onchange = (e) => {
      state.uiSounds = e.target.checked;
      localStorage.setItem("vise_ui_sounds", state.uiSounds ? "1" : "0");
      if (state.uiSounds) tickSound(600);
    };
    $("#pref-hub-url").onchange = async (e) => {
      const res = await callApi("update_preferences", { hub_url: e.target.value });
      if (res.ok) {
        state.data = res.state;
        showToast(`Mod Hub set to ${res.state.settings.hub_url}`, "info");
        if (isHub()) loadHubCatalog(1, true);
      } else {
        showToast(res.error || "Invalid Hub URL", "error");
      }
    };
    $("#pref-open-dir").onclick = () => callApi("open_settings_folder");
  }

  function showAntivirusHelp({ message, items, retry }) {
    const rows = items
      .map(
        (item) => `
        <div class="cfg-row">
          <div>
            <div class="cfg-title">${esc(item.kind)}</div>
            <div class="cfg-desc av-path">${esc(item.path)}</div>
          </div>
          <button type="button" class="btn-outline btn-xs" data-copy-path="${esc(item.path)}">Copy</button>
        </div>`
      )
      .join("");
    openModal(
      "Antivirus blocked the update",
      `<p style="margin-top:0">${esc(message)}</p>
       <p>The download matches the checksum published with this release, so this is probably a false positive. If you trust VISE, exclude these locations and try again:</p>
       ${rows}
       <ol class="av-steps">
         <li>Select <strong>Open exclusions</strong> below. You can also get there from Windows Security &gt; Virus &amp; threat protection &gt; Manage settings &gt; Add or remove exclusions.</li>
         <li>Select <strong>Add an exclusion</strong>, choose the type shown above, then paste the path. Do this for each location.</li>
         <li>Come back here and select <strong>Try again</strong>.</li>
       </ol>
       <p class="av-note">Defender stops scanning everything in an excluded folder, including mods you add later. If you use another antivirus, add the exclusions there instead.</p>`,
      [
        { label: "Close", cls: "btn-outline", onClick: closeModal },
        {
          label: "Open exclusions",
          cls: "btn-outline",
          onClick: async () => {
            const res = await callApi("open_av_exclusions");
            if (!res.ok) showToast(res.error, "error");
          },
        },
        {
          label: "Try again",
          cls: "btn-white",
          onClick: async () => {
            closeModal();
            const res = await callApi(...retry);
            if (!res.ok && res.error) showToast(res.error, "error");
          },
        },
      ]
    );
    $("#modal-body").onclick = (e) => {
      const btn = e.target.closest("[data-copy-path]");
      if (btn) copyPath(btn.dataset.copyPath);
    };
  }

  function confirmUninstall(install) {
    openModal(
      "Uninstall VISE",
      `<p style="margin-top:0">Remove VISE runtime DLLs from <strong>${esc(install.title)}</strong>?</p>
       <p>Your <code>vise.ini</code>, user plugins, Luau scripts, and <code>mods/</code> folder remain preserved, and any backed-up <code>xinput1_4.dll</code> will be restored.</p>`,
      [
        { label: "Cancel", cls: "btn-outline", onClick: closeModal },
        {
          label: "Uninstall",
          cls: "btn-danger",
          onClick: async () => {
            closeModal();
            const res = await callApi("uninstall_runner", install.id);
            if (!res.ok && res.error) showToast(res.error, "error");
          },
        },
      ]
    );
  }

  // ---------------------------------------------------------------------------
  // Profiles & Saves
  // ---------------------------------------------------------------------------

  function enabledModCounts() {
    const plugins = (state.mods.plugins || []).filter((p) => p.enabled).length;
    const scripts = (state.mods.scripts || []).filter((s) => s.enabled && !s.is_module).length;
    const assets = (state.mods.assets || []).filter((a) => a.enabled).length;
    const patches = (state.presets.presets || []).filter((p) => p.enabled).length;
    return { plugins, scripts, assets, patches };
  }

  function fmtWhen(iso) {
    if (!iso) return "";
    const d = new Date(iso);
    return Number.isNaN(d.getTime()) ? String(iso) : d.toLocaleString();
  }

  function slotRank(slot) {
    if (slot.name === "Player") return 100;
    if (slot.name === "SettingsProfileSettings") return 101;
    const m = /^SARC(\d+)$/.exec(slot.name || "");
    return m ? Number(m[1]) : 200;
  }


  async function loadLibrary() {
    const runner = activeRunner();
    const request = ++state.libraryRequest;
    const [profiles, saves] = await Promise.all([
      runner ? callApi("get_profiles", runner.id) : { ok: true },
      callApi("get_all_saves"),
    ]);
    if (request !== state.libraryRequest) return;
    if (!profiles.ok) showToast(profiles.error || "Could not load profiles", "error");
    state.library = {
      profiles: profiles.profiles || [],
      active: profiles.active || "",
      builds: saves.builds || [],
      vault: saves.vault || [],
      warnings: saves.ok ? saves.warnings || [] : [saves.error || "Could not load saves"],
    };
    if (!state.library.profiles.some((p) => p.id === state.selectedProfile)) state.selectedProfile = "";
    renderLibrary();
  }

  function renderLibrary() {
    const actions = $("#library-actions");
    const list = $("#library-list");
    const saves = state.profilesView === "saves";
    const focused = state.gpFocused || document.activeElement;
    const action = focused?.dataset.lib;
    const owner = focused?.closest("[data-build], [data-snapshot]");
    const rowId = owner?.dataset.build || owner?.dataset.snapshot;
    const runner = activeRunner();
    const { builds, vault, profiles } = state.library;
    markView($("#profiles-view"), state.profilesView);
    const count = builds.filter((b) => b.has_saves).length;
    $("#profiles-sub").textContent = saves
      ? `${count} build${count === 1 ? "" : "s"} with saves · ${vault.length} shared backup${vault.length === 1 ? "" : "s"}`
      : runner?.title || "Select an installation on Play.";
    if (!saves) {
      const selected = profiles.find((p) => p.id === state.selectedProfile);
      actions.innerHTML = `
        <button type="button" class="btn-outline" data-lib="new">New</button>
        <button type="button" class="btn-outline" data-lib="import">Import</button>
        <button type="button" class="btn-outline" data-lib="collection">Import Collection</button>
        <button type="button" class="btn-white" data-lib="export" ${selected ? "" : "hidden"}>Export</button>`;
      list.innerHTML = renderProfilesBody(runner);
    } else {
      actions.innerHTML = `
        <button type="button" class="btn-outline" data-lib="import-zip">+ Import Zip</button>
        <button type="button" class="btn-white" data-lib="rescan">Rescan Saves</button>`;
      list.innerHTML = renderSavesBody();
      if (focused?.matches("#save-name, #save-target")) {
        libraryFocus(document.getElementById(focused.id));
      } else if (action) {
        const row = rowId ? list.querySelector(`[data-build="${CSS.escape(rowId)}"], [data-snapshot="${CSS.escape(rowId)}"]`) : $("#page-profiles");
        libraryFocus(row?.querySelector(`[data-lib="${action}"]`));
      }
    }
    bindLibrary();
  }

  function renderProfilesBody(runner) {
    if (!runner) {
      return `<div class="empty-block"><strong>No installation selected</strong>Choose a runner on Play first.</div>`;
    }
    const bar = state.libraryBar && state.libraryBar.kind === "new" ? captureBar() : "";
    const rows = state.library.profiles;
    if (!rows.length) {
      return `${bar}<div class="empty-block"><strong>No profiles for this installation.</strong>
        <div class="hub-empty-actions"><button type="button" class="btn-white btn-xs" data-lib="new">New Profile</button></div></div>`;
    }
    const html = rows.map((p) => {
      const on = p.id === state.library.active;
      const linked = state.library.vault.find((v) => v.id === p.save_snapshot_id || v.id === `legacy:${runner.id}:${p.save_snapshot_id}`);
      const sel = p.id === state.selectedProfile ? " selected" : "";
      const renaming = state.libraryBar && state.libraryBar.kind === "rename" && state.libraryBar.id === p.id;
      const duplicating = state.libraryBar && state.libraryBar.kind === "duplicate" && state.libraryBar.id === p.id;
      const name = renaming || duplicating
        ? `<input class="ctrl-input ctrl-xs" id="profile-name" value="${esc(duplicating ? p.name + " copy" : p.name)}" maxlength="48">`
        : `<span class="mod-name">${esc(p.name)}</span>`;
      return `<div class="mod-row profile-row${sel}${on ? " is-active" : ""}" data-profile="${esc(p.id)}">
        <div class="mod-name-wrap">
          ${name}
          ${on ? `<span class="mod-ext">ACTIVE</span>` : ""}
          ${p.has_save ? `<span class="mod-ext" title="${esc(linked?.name || "Backup missing")}">+ SAVE</span>` : ""}
          ${p.has_ini ? `<span class="mod-ext">+ INI</span>` : ""}
        </div>
        <div class="row-actions">
          ${renaming || duplicating ? `<button type="button" class="text-btn" data-lib="commit-name">Save</button>` : `
          <button type="button" class="text-btn" data-lib="switch">Switch</button>
          <button type="button" class="text-btn" data-lib="rename">Rename</button>
          <button type="button" class="text-btn" data-lib="duplicate">Duplicate</button>
          <button type="button" class="text-btn" data-lib="export">Export</button>
          <button type="button" class="text-btn" data-lib="delete">Delete</button>`}
        </div>
      </div>`;
    }).join("");
    return bar + html;
  }

  function captureBar() {
    const c = enabledModCounts();
    return `<form class="inline-bar" id="capture-bar">
      <input class="ctrl-input" id="profile-name" placeholder="Profile name" maxlength="48" autocomplete="off">
      <select class="ctrl-input" id="capture-save" aria-label="Linked save">
        <option value="">No linked save</option>
        <option value="live">Back up current saves</option>
        ${state.library.vault.filter((v) => v.file_count).map((v) => `<option value="${esc(v.id)}">${esc(v.name)} · ${esc(v.source_label)}</option>`).join("")}
      </select>
      <label class="inline-check"><input type="checkbox" id="capture-ini"> Include vise.ini keys</label>
      <span class="library-path">${c.plugins} plugins · ${c.scripts} scripts · ${c.assets} assets · ${c.patches} patches</span>
      <button type="submit" class="btn-white btn-xs">Capture</button>
      <button type="button" class="btn-outline btn-xs" data-lib="cancel-bar">Cancel</button>
    </form>`;
  }


  function saveStats(item) {
    return `${item.slot_count} slot${item.slot_count === 1 ? "" : "s"} · ${formatSize(item.total_bytes)}`;
  }

  function saveButton(action, title, cls = "") {
    return `<button type="button" class="text-btn ${cls}" data-lib="${action}" title="${esc(title)}">${esc(title)}</button>`;
  }

  function saveTargets(exclude) {
    return state.library.builds.filter((b) => b.install_id !== exclude && b.root && !b.error);
  }

  function saveEditor(id) {
    const bar = state.libraryBar;
    if (!bar || bar.id !== id) return "";
    const transfer = bar.kind === "copy" || bar.kind === "restore";
    const labels = { backup: "Backup", rename: "Rename", import: "Import", copy: "Copy", restore: "Restore" };
    const targets = transfer ? saveTargets(bar.kind === "copy" ? id : null) : [];
    const selected = bar.target || targets.find((b) => b.is_active)?.install_id;
    const field = transfer
      ? `<select class="ctrl-input" id="save-target" aria-label="Destination build">
          ${targets.map((b) => `<option value="${esc(b.install_id)}" ${b.install_id === selected ? "selected" : ""}>${esc(b.label)}${b.has_saves ? "" : " · Empty"}</option>`).join("")}
        </select>
        <span class="safety-note">Existing saves are backed up before replacement.</span>`
      : `<input class="ctrl-input" id="save-name" aria-label="Backup name" required maxlength="120" autocomplete="off" value="${esc(bar.name)}">`;
    return `<form class="inline-bar save-editor" id="save-editor">
      ${field}
      <button type="submit" class="btn-white btn-xs">${labels[bar.kind]}</button>
      <button type="button" class="btn-outline btn-xs" data-lib="cancel-bar">Cancel</button>
    </form>`;
  }

  function buildRow(build) {
    const id = build.install_id;
    const expanded = state.expandedBuilds.has(id);
    const details = build.error || (build.has_saves ? saveStats(build) : "No saves yet");
    const slots = [...build.slots].sort((a, b) => slotRank(a) - slotRank(b));
    const accounts = new Set(slots.map((s) => s.id.slice(0, s.id.lastIndexOf("/"))));
    const slotRows = expanded ? slots.map((s) => `
      <div class="save-slot" data-slot="${esc(s.id)}">
        <span class="mod-name">${esc(s.label)}</span>
        <span class="library-path" title="${esc(s.id)}">${esc(accounts.size > 1 ? s.id : s.container)}</span>
        <span class="mod-size">${formatSize(s.size)}</span>
        <time>${esc(fmtWhen(s.modified))}</time>
        ${saveButton("delete-slot", "Delete", "save-danger")}
      </div>`).join("") : "";
    return `<section data-build="${esc(id)}">
      <div class="mod-row save-row ${build.is_active ? "save-active" : ""}">
        <button type="button" class="save-toggle" data-lib="expand" aria-expanded="${expanded}">
          <span class="save-caret" aria-hidden="true">${expanded ? "−" : "+"}</span>
          <span class="mod-name" title="${esc(build.label)}">${esc(build.label)}</span>
          ${build.is_active ? `<span class="mod-core-mark">Active</span>` : ""}
          <span class="save-meta ${build.error ? "save-warning" : ""}" title="${esc(details)}">${esc(details)}</span>
        </button>
        <div class="row-actions">
          ${build.has_saves ? saveButton("backup", "Backup", "accent-link") : ""}
          ${build.has_saves && saveTargets(id).length ? saveButton("copy", "Copy to…") : ""}
          ${build.has_saves ? saveButton("export", "Export") : ""}
          ${build.open_path ? saveButton("open", "Open") : ""}
          ${build.has_saves ? saveButton("delete", "Delete", "save-danger") : ""}
        </div>
      </div>
      ${saveEditor(id)}
      ${expanded ? `<div class="save-details"><div class="library-path" title="${esc(build.root)}">${esc(build.error || build.root)}</div>${slotRows}</div>` : ""}
    </section>`;
  }

  function vaultRow(entry) {
    const targets = saveTargets();
    const active = targets.find((b) => b.is_active);
    const canRestore = entry.file_count > 0;
    const activeName = active?.label.replace(/ \(.*\)$/, "");
    return `<section data-snapshot="${esc(entry.id)}">
      <div class="mod-row save-row vault-row">
        <div class="vault-info">
          <div class="mod-name-wrap">
            <span class="mod-name" title="${esc(entry.name)}">${esc(entry.name)}</span>
            ${entry.is_safety_backup ? `<span class="mod-core-mark">Safety</span>` : ""}
            <span class="mod-ext" title="${esc(entry.source_label)}">${esc(entry.source_label)}</span>
          </div>
          <div class="save-meta">${saveStats(entry)} · ${esc(fmtWhen(entry.created_at))}</div>
        </div>
        <div class="row-actions">
          ${canRestore && active ? saveButton("quick-restore", `Restore to ${activeName}`, "accent-link quick-restore") : ""}
          ${canRestore && targets.length ? saveButton("restore", "Restore to…") : ""}
          ${saveButton("rename", "Rename")}
          ${canRestore ? saveButton("export", "Export") : ""}
          ${saveButton("delete", "Delete", "save-danger")}
        </div>
      </div>
      ${saveEditor(entry.id)}
    </section>`;
  }

  function renderSavesBody() {
    const { builds, vault, warnings } = state.library;
    const visible = builds.filter((b) => b.has_saves || b.is_active || b.error);
    const empty = builds.filter((b) => !b.has_saves && !b.is_active && !b.error);
    return `${saveEditor("import")}
      ${warnings.map((w) => `<p class="safety-note save-warning">${esc(w)}</p>`).join("")}
      <h2 class="mod-group-head">Detected builds with saves
        ${empty.length ? `<button type="button" class="text-btn" data-lib="empty" aria-expanded="${state.showEmpty}">${state.showEmpty ? "Hide" : "Show"} empty builds (${empty.length})</button>` : ""}
      </h2>
      ${visible.map(buildRow).join("")}
      ${!builds.length ? `<p class="safety-note">No builds detected. Add a runner on Play or import a ZIP.</p>` : ""}
      ${state.showEmpty || !visible.length ? empty.map(buildRow).join("") : ""}
      <h2 class="mod-group-head">Named Save Vault <span>${vault.length}</span></h2>
      ${vault.length ? vault.map(vaultRow).join("") : `<p class="safety-note">Back up a build or import a ZIP to save a copy here.</p>`}`;
  }

  function libraryFocus(el) {
    if (!el) return;
    if (state.inputMode === "keyboard") el.focus();
    else focusElement(el);
  }

  function editSave(bar) {
    state.libraryBar = bar;
    renderLibrary();
    const field = $("#save-editor input, #save-editor select");
    libraryFocus(field);
    if (field?.tagName === "INPUT") field.select();
  }

  async function saveOperation(method, args, message) {
    if (state.libraryBusy) return;
    state.libraryBusy = true;
    try {
      const res = await callApi(method, ...args);
      if (!res.ok) return showToast(res.error || "Save operation failed", "error");
      state.libraryBar = null;
      showToast(message + (res.safety_id ? " · Safety backup stored" : ""), "success");
      await loadLibrary();
    } finally {
      state.libraryBusy = false;
    }
  }

  function submitSave(e) {
    e.preventDefault();
    const { kind, id, path } = state.libraryBar;
    const target = $("#save-target")?.value;
    const name = $("#save-name")?.value.trim();
    if (kind === "copy") return saveOperation("copy_saves_between", [id, target], "Saves copied");
    if (kind === "restore") return saveOperation("restore_snapshot_to", [id, target], "Backup restored");
    if (!name) return showToast("Enter a backup name.", "warn");
    if (kind === "backup") return saveOperation("backup_saves_named", [id, name], "Backup stored");
    if (kind === "rename") return saveOperation("rename_snapshot", [id, name], "Backup renamed");
    if (kind === "import") return saveOperation("import_saves_zip_to_vault", [path, name], "Backup imported");
  }

  async function onSaveAction(action, row, slotId) {
    if (state.libraryBusy) return;
    if (action === "rescan") {
      const res = await callApi("refresh_runners");
      if (!res.ok) return showToast(res.error || "Rescan failed", "error");
      state.data = res.state;
      state.libraryBar = null;
      renderGlobal();
      return loadLibrary();
    }
    if (action === "import-zip") {
      const path = await pickLibraryFile("saves", false);
      if (path) editSave({ kind: "import", id: "import", path, name: path.split(/[\\/]/).pop().replace(/\.zip$/i, "") });
      return;
    }
    if (action === "cancel-bar") {
      const { kind, id } = state.libraryBar;
      state.libraryBar = null;
      renderLibrary();
      const source = kind === "import" ? $("#library-actions") : $("#library-list").querySelector(`[data-build="${CSS.escape(id)}"], [data-snapshot="${CSS.escape(id)}"]`);
      libraryFocus(source?.querySelector(`[data-lib="${kind === "import" ? "import-zip" : kind}"]`));
      return;
    }
    if (action === "empty") {
      state.showEmpty = !state.showEmpty;
      renderLibrary();
      return;
    }
    const id = row.dataset.build || row.dataset.snapshot;
    const build = state.library.builds.find((b) => b.install_id === row.dataset.build);
    const entry = state.library.vault.find((v) => v.id === row.dataset.snapshot);
    if (action === "expand") {
      if (state.expandedBuilds.has(id)) state.expandedBuilds.delete(id);
      else state.expandedBuilds.add(id);
      renderLibrary();
      return;
    }
    if (action === "open") {
      const res = await callApi("open_path", build.open_path);
      if (!res.ok) showToast(res.error || "Could not open save folder", "error");
      return;
    }
    if (action === "export") return exportSavesZip(build ? "live" : id, build?.install_id);
    if (action === "backup") return editSave({ kind: action, id, name: `${build.label} — ${new Date().toLocaleDateString()}` });
    if (action === "rename") return editSave({ kind: action, id, name: entry.name });
    if (action === "copy" || action === "restore") return editSave({ kind: action, id });
    if (action === "quick-restore") {
      const active = state.library.builds.find((b) => b.is_active);
      return saveOperation("restore_snapshot_to", [id, active.install_id], "Backup restored");
    }
    if (action === "delete" || action === "delete-slot") {
      const slot = build?.slots.find((s) => s.id === slotId);
      if (action === "delete-slot" && !slot) return;
      const what = entry ? entry.name : `${slot ? slot.label : "All saves"} · ${build.label}`;
      const note = entry ? "This permanently removes the backup. Profiles linked to it will lose access." : "A full safety backup will be stored in the vault first.";
      const container = slot ? `<p class="library-path" title="${esc(slot.id)}">${esc(slot.id)}</p>` : "";
      const method = entry ? "delete_snapshot" : slot ? "delete_live_save_slot" : "delete_live_saves";
      openModal(entry ? "Delete backup" : "Delete live saves", `<p>Delete <strong>${esc(what)}</strong>?</p>${container}<p>${note}</p>`, [
        { label: "Cancel", onClick: closeModal },
        { label: "Delete", cls: "btn-danger", onClick: () => {
          closeModal();
          saveOperation(method, slot ? [id, slot.id] : [id], entry ? "Backup deleted" : "Live saves deleted");
        } },
      ]);
      libraryFocus($("#modal-footer button"));
    }
  }

  function bindLibrary() {
    const editor = $("#save-editor");
    if (editor) {
      editor.onsubmit = submitSave;
      editor.oninput = (e) => {
        if (e.target.id === "save-name") state.libraryBar.name = e.target.value;
      };
      editor.onchange = (e) => {
        if (e.target.id === "save-target") state.libraryBar.target = e.target.value;
      };
    }
    const capture = $("#capture-bar");
    if (capture) {
      capture.onsubmit = async (e) => {
        e.preventDefault();
        const name = $("#profile-name").value.trim();
        if (!name) return showToast("Name the profile first.", "warn");
        const runner = activeRunner();
        const save = $("#capture-save").value;
        const res = await callApi("capture_profile", name, save === "live", $("#capture-ini").checked, runner.id, "", save === "live" ? "" : save);
        if (!res.ok) return showToast(res.error || "Capture failed", "error");
        state.libraryBar = null;
        state.selectedProfile = res.id || "";
        showToast(`Captured ${res.name || name}`, "success");
        await loadLibrary();
      };
    }
  }

  async function onLibraryAction(action, row, slotId) {
    if (state.profilesView === "saves") return onSaveAction(action, row, slotId);
    const runner = activeRunner();
    if (!runner) return showToast("Select an installation on Play first.", "warn");
    const profileId = row?.dataset.profile || state.selectedProfile;
    if (action === "new") {
      state.profilesView = "profiles";
      state.libraryBar = { kind: "new" };
      if (!(state.mods.plugins || []).length) {
        const mods = await callApi("get_mods", runner.id);
        if (mods.ok) state.mods = { plugins: mods.plugins || [], scripts: mods.scripts || [], assets: mods.assets || [] };
      }
      renderLibrary();
      const input = $("#profile-name");
      if (input) input.focus();
      return;
    }
    if (action === "cancel-bar") {
      state.libraryBar = null;
      renderLibrary();
      return;
    }
    if (action === "import") return importProfile(runner.id);
    if (action === "collection") return importCollection(runner.id);
    if (action === "export") return exportProfile(profileId, runner.id);
    if (action === "switch") return applyProfile(profileId, runner.id);
    if (action === "rename") {
      state.libraryBar = { kind: "rename", id: profileId };
      renderLibrary();
      return;
    }
    if (action === "duplicate") {
      state.libraryBar = { kind: "duplicate", id: profileId };
      renderLibrary();
      return;
    }
    if (action === "commit-name") {
      const name = $("#profile-name")?.value.trim();
      if (!name) return showToast("Name the profile first.", "warn");
      const dup = state.libraryBar && state.libraryBar.kind === "duplicate";
      const res = await callApi(dup ? "duplicate_profile" : "rename_profile", profileId, name, runner.id);
      if (!res.ok) return showToast(res.error || "Could not save name", "error");
      state.libraryBar = null;
      state.selectedProfile = res.id || profileId;
      await loadLibrary();
      return;
    }
    if (action === "delete") return confirmDeleteProfile(profileId, runner.id);
  }

  async function applyProfile(id, installId) {
    const res = await callApi("apply_profile", id, installId);
    if (!res.ok) return showToast(res.error || "Could not switch profile", "error");
    const fresh = await callApi("get_state");
    if (fresh && fresh.app) state.data = fresh;
    showToast(`Switched to ${res.name || "profile"}`, "success");
    renderGlobal();
    await loadLibrary();
  }

  function confirmDeleteProfile(id, installId) {
    const profile = state.library.profiles.find((p) => p.id === id);
    openModal("Delete profile", `<p>Delete <strong>${esc(profile?.name || id)}</strong>? Mods and save snapshots stay on disk.</p>`, [
      { label: "Cancel", cls: "btn-outline", onClick: closeModal },
      { label: "Delete", cls: "btn-danger", onClick: async () => {
        closeModal();
        const res = await callApi("delete_profile", id, installId);
        if (!res.ok) return showToast(res.error || "Delete failed", "error");
        if (state.selectedProfile === id) state.selectedProfile = "";
        showToast("Profile deleted", "success");
        await loadLibrary();
      } },
    ]);
  }

  async function pickLibraryFile(kind, save) {
    const picked = await callApi("library_dialog", kind, save);
    if (picked.cancelled) return null;
    if (!picked.ok) {
      showToast(picked.error || "Could not open the file dialog", "error");
      return null;
    }
    return picked.path;
  }

  async function exportProfile(id, installId) {
    if (!id) return showToast("Select a profile first.", "warn");
    const profile = state.library.profiles.find((p) => p.id === id);
    const path = await pickLibraryFile(profile?.has_save ? "linked" : "profile", true);
    if (!path) return;
    const res = await callApi("export_profile", id, path, installId);
    showToast(res.ok ? "Profile exported" : res.error || "Export failed", res.ok ? "success" : "error");
  }

  async function importProfile(installId) {
    const path = await pickLibraryFile("profile", false);
    if (!path) return;
    const res = await callApi("import_profile", path, installId);
    if (!res.ok) return showToast(res.error || "Import failed", "error");
    state.selectedProfile = res.id || "";
    showToast(`Imported ${res.name || "profile"}`, "success");
    await loadLibrary();
  }

  async function importCollection(installId) {
    const path = await pickLibraryFile("collection", false);
    if (!path) return;
    const preview = await callApi("import_hub_collection", path, installId);
    if (!preview.ok) return showToast(preview.error || "Collection unreadable", "error");
    const slugs = preview.slugs || [];
    if (!slugs.length && preview.id) {
      state.selectedProfile = preview.id;
      await loadLibrary();
      return;
    }
    openModal("Import collection", `<p>Install ${slugs.length} Hub mod${slugs.length === 1 ? "" : "s"}, then capture a profile?</p><pre>${esc(slugs.join("\n"))}</pre>`, [
      { label: "Cancel", cls: "btn-outline", onClick: closeModal },
      { label: "Install", cls: "btn-white", onClick: async () => {
        closeModal();
        const res = await callApi("import_hub_collection", path, installId, slugs);
        if (!res.ok) return showToast(res.error || "Collection install failed", "error");
        state.selectedProfile = res.id || "";
        showToast("Collection installed and captured", "success");
        const fresh = await callApi("get_state");
        if (fresh && fresh.app) state.data = fresh;
        renderGlobal();
        await loadLibrary();
      } },
    ]);
  }

  async function exportSavesZip(id, installId) {
    const path = await pickLibraryFile("saves", true);
    if (!path) return;
    const res = await callApi("export_saves_zip", id || "live", path, installId);
    showToast(res.ok ? "Saves exported" : res.error || "Export failed", res.ok ? "success" : "error");
  }

  async function refreshActivePage({ forceHub = false } = {}) {
    if (state.page === "mods") {
      applyModsView(false);
      if (isHub()) {
        const h = state.hub;
        const key = JSON.stringify([state.data?.settings?.hub_url || h.hubUrl, activeRunner()?.id]);
        if (forceHub || !h.items.length || h.updateKey !== key) {
          await loadHubCatalog(h.updateKey !== key ? 1 : (h.page || 1), true);
        } else {
          renderHubCatalog();
        }
      } else {
        await loadMods();
      }
    } else if (state.page === "profiles") await loadLibrary();
    else if (state.page === "config") await loadConfig();
    else if (state.page === "logs") await loadLogs();
  }

  async function switchPage(targetPage, { silent = false } = {}) {
    if (!PAGES.includes(targetPage)) return;
    const prevIdx = PAGES.indexOf(state.page);
    const nextIdx = PAGES.indexOf(targetPage);
    const goingLeft = nextIdx < prevIdx;

    if (!silent && prevIdx !== nextIdx) tickSound(goingLeft ? 460 : 540);
    if (state.page === "mods") saveModsScroll();
    state.page = targetPage;
    clearGamepadFocus();

    $("#app-shell").classList.toggle("inner-mode", targetPage !== "play");
    $$(".nav-tab").forEach((b) => b.classList.toggle("active", b.dataset.page === targetPage));
    $$(".page").forEach((sec) => {
      sec.classList.remove("active", "from-left", "initial-boot");
      if (sec.id === `page-${targetPage}`) {
        if (goingLeft) sec.classList.add("from-left");
        sec.classList.add("active");
      }
    });

    updateNavUnderline();
    renderGlobal();
    await refreshActivePage();
    setLiveTail(targetPage === "logs" && state.logsLive);
  }

  function cyclePage(delta) {
    const idx = PAGES.indexOf(state.page);
    const next = (idx + delta + PAGES.length) % PAGES.length;
    switchPage(PAGES[next]);
  }

  async function selectRunner(id) {
    tickSound(560);
    const keepFocus = state.inputMode !== "keyboard";
    const res = await callApi("select_runner", id);
    if (res.ok) {
      state.data = res.state;
      renderGlobal();
      await refreshActivePage();
      if (keepFocus && state.page === "play") {
        const el = document.querySelector(`#install-menu .install-item[data-select-runner="${CSS.escape(id)}"]`);
        if (el) focusElement(el);
      }
    }
  }

  async function addCustomRunner() {
    const res = await callApi("add_custom_runner_dialog");
    if (res.cancelled) return;
    if (res.ok) {
      state.data = res.state;
      renderGlobal();
      await refreshActivePage();
      showToast("Added runner folder", "success");
    } else if (res.error) {
      showToast(res.error, "error");
    }
  }

  async function runUpdate(runnerId, force = false) {
    tickSound(600);
    const res = await callApi("update_runner", runnerId, force);
    if (!res.ok && res.error) showToast(res.error, "error");
  }

  async function runLaunch(runnerId, retry = true) {
    tickSound(660);
    const res = await callApi("launch_runner", runnerId);
    if (res.ok) showToast(`Launched ${res.exe}`, "success");
    else {
      showToast(res.error || "Could not launch runner", "error");
      if (retry && res.error_code === "no_game_dir" && await browseGameFolder()) {
        await runLaunch(runnerId, false);
      }
    }
  }

  async function copyPath(text) {
    tickSound(580);
    try {
      await navigator.clipboard.writeText(text);
      showToast("Path copied", "info");
    } catch (_) {}
  }

  async function handleDroppedFiles(fileList) {
    if (!activeRunner()) return;
    const files = Array.from(fileList || []);
    if (!files.length) return;
    let total = 0;
    let skipped = 0;
    let lastSuccessName = "";
    let successSources = 0;
    for (const file of files) {
      const b64 = await new Promise((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => {
          const result = String(reader.result || "");
          resolve(result.includes(",") ? result.split(",")[1] : result);
        };
        reader.onerror = reject;
        reader.readAsDataURL(file);
      });
      const res = await callApi("install_mod_upload", file.name, b64, true);
      if (res.ok) {
        total += (res.installed || []).length;
        skipped += Number(res.skipped_count || 0);
        successSources += 1;
        lastSuccessName = file.name.replace(/\.zip$/i, "");
        state.mods = {
          plugins: res.mods.plugins || [],
          scripts: res.mods.scripts || [],
          assets: res.mods.assets || [],
        };
        state.data = res.state;
      } else {
        showToast(`${file.name}: ${res.error || "Install failed"}`, "error");
      }
    }
    if (total > 0) {
      renderGlobal();
      renderMods();
      const unit = total === 1 ? "file" : "files";
      const detail = skipped ? `${total} ${unit}, ${skipped} skipped` : `${total} ${unit}`;
      const label = successSources === 1 && lastSuccessName ? `Installed ${lastSuccessName} (${detail})` : `Installed ${detail}`;
      showToast(label, "success");
    }
  }

  async function handleDroppedPaths(paths) {
    if (!activeRunner()) return;
    const list = Array.from(paths || []).filter(Boolean);
    if (!list.length) return;
    let total = 0;
    let skipped = 0;
    let lastSuccessName = "";
    let successSources = 0;
    for (const fullPath of list) {
      const base = String(fullPath).split(/[\\/]/).pop() || fullPath;
      const res = await callApi("install_mod_path", String(fullPath), true);
      if (res.ok) {
        total += (res.installed || []).length;
        skipped += Number(res.skipped_count || 0);
        successSources += 1;
        lastSuccessName = base.replace(/\.zip$/i, "");
        state.mods = {
          plugins: res.mods.plugins || [],
          scripts: res.mods.scripts || [],
          assets: res.mods.assets || [],
        };
        state.data = res.state;
      } else {
        showToast(`${base}: ${res.error || "Install failed"}`, "error");
      }
    }
    if (total > 0) {
      renderGlobal();
      renderMods();
      const unit = total === 1 ? "file" : "files";
      const detail = skipped ? `${total} ${unit}, ${skipped} skipped` : `${total} ${unit}`;
      const label = successSources === 1 && lastSuccessName ? `Installed ${lastSuccessName} (${detail})` : `Installed ${detail}`;
      showToast(label, "success");
    }
  }

  window.__viseEvent = (event, payload) => {
    if (event === "state" && payload) {
      state.data = payload;
      renderGlobal();
      refreshActivePage();
    } else if (event === "busy" && payload && state.data) {
      state.data.busy = payload.busy;
      state.data.busy_label = payload.label;
      renderGlobal();
    } else if (event === "activity" && payload && state.data) {
      state.data.activity = [...(state.data.activity || []), payload].slice(-250);
      renderActivity();
    } else if (event === "toast" && payload) {
      showToast(payload.message, payload.tone || "info");
    } else if (event === "antivirus_blocked" && payload) {
      showAntivirusHelp(payload);
    } else if (event === "hub_installed" && payload) {
      const slug = payload.slug || state.hub.installingSlug || "";
      state.hub.installingSlug = "";
      if (slug) {
        if (!hubInstalledSlugSet(state.hub.installed).has(slug)) {
          const matched = (state.hub.items || []).find((it) => it.slug === slug);
          state.hub.installed = [
            ...(state.hub.installed || []),
            { slug, title: matched?.title || slug, version: matched?.latest_version || "" },
          ];
        }
        delete state.hub.updates[slug];
        (state.hub.items || []).forEach((item) => {
          if (item.slug === slug) {
            item.installed = true;
            item.update_available = false;
            item.has_update = false;
          }
        });
      }
      if (isHub()) {
        renderHubCatalogPreservingScroll();
        refreshHubStatusInPlace();
      } else if (state.page === "mods") loadMods();
      paintHubBadge();
    } else if (event === "hub_install_failed" && payload) {
      state.hub.installingSlug = "";
      renderHubCatalogPreservingScroll();
    } else if (event === "deep_link" && payload && payload.slug) {
      openInstallPrompt(payload.slug);
    }
  };

  function bindEvents() {
    const topbar = $(".topbar");
    if (topbar) {
      topbar.addEventListener("mousedown", (ev) => {
        if (ev.target && ev.target.closest("button, a, input, select, textarea")) {
          ev.stopPropagation();
          return;
        }
        if (ev.button === 0 && window.__TAURI__?.window?.getCurrentWindow) {
          window.__TAURI__.window.getCurrentWindow().startDragging().catch(() => {});
        }
      });
      topbar.addEventListener("dblclick", (ev) => {
        if (!ev.target || !ev.target.closest("button, a, input, select, textarea")) {
          callApi("window_toggle_maximize");
        }
      });
    }

    $("#win-min").onclick = () => callApi("window_minimize");
    $("#win-max").onclick = () => callApi("window_toggle_maximize");
    $("#win-close").onclick = () => callApi("window_close");

    // Topbar Nav
    $("#nav-prev").onclick = () => cyclePage(-1);
    $("#nav-next").onclick = () => cyclePage(1);
    $$(".nav-tab").forEach((btn) => {
      btn.onclick = () => switchPage(btn.dataset.page);
    });
    $("#btn-activity").onclick = () => {
      tickSound(480);
      toggleDrawer();
    };
    $("#btn-open-prefs").onclick = () => {
      tickSound(500);
      openPreferencesModal();
    };

    // Self-update strip
    $("#btn-apply-self-update").onclick = () => callApi("apply_manager_update");
    $("#btn-dismiss-self-update").onclick = async () => {
      const res = await callApi("dismiss_manager_update");
      if (res.ok) {
        state.data = res.state;
        renderGlobal();
      }
    };

    // Play page controls
    $("#btn-rescan").onclick = async () => {
      tickSound(500);
      const res = await callApi("refresh_runners");
      if (res.ok) {
        state.data = res.state;
        renderGlobal();
      }
    };
    $("#btn-add-folder").onclick = addCustomRunner;
    $("#btn-update-all").onclick = () => callApi("update_all_runners");
    $("#install-menu").onclick = (e) => {
      const item = e.target.closest("[data-select-runner]");
      if (item) selectRunner(item.dataset.selectRunner);
    };
    $("#quick-stats").onclick = async (e) => {
      const btn = e.target.closest("[data-jump]");
      if (!btn) return;
      if (btn.dataset.modFilter) {
        state.modsFilter = btn.dataset.modFilter;
        $$("#mods-filter .sub-tab").forEach((b) => b.classList.toggle("active", b.dataset.filter === state.modsFilter));
      }
      await switchPage(btn.dataset.jump);
    };

    // Onboarding stepper
    $("#ob-prev").onclick = () => {
      if (state.onboardingStep > 0) {
        state.onboardingStep -= 1;
        tickSound(460);
        renderOnboarding();
      }
    };
    $("#ob-next").onclick = () => {
      if (state.onboardingStep < ONBOARDING_STEPS.length - 1) {
        state.onboardingStep += 1;
        tickSound(540);
        renderOnboarding();
      } else {
        addCustomRunner();
      }
    };
    $("#ob-dots").onclick = (e) => {
      const dot = e.target.closest("[data-step]");
      if (!dot) return;
      state.onboardingStep = Number(dot.dataset.step);
      tickSound(520);
      renderOnboarding();
    };

    // Mods page
    $("#btn-open-mods-folder").onclick = () => {
      const act = activeRunner();
      if (act) callApi("open_path", act.runner_dir);
    };
    $("#btn-browse-mod").onclick = async () => {
      const res = await callApi("browse_and_install_mod");
      if (res.cancelled) return;
      if (res.mods) {
        state.mods = {
          plugins: res.mods.plugins || [],
          scripts: res.mods.scripts || [],
          assets: res.mods.assets || [],
        };
      }
      if (res.state) state.data = res.state;
      renderGlobal();
      renderMods();
      if (res.installed && res.installed.length) {
        const count = res.installed.length;
        const unit = count === 1 ? "file" : "files";
        const skip = Number(res.skipped_count || 0);
        const detail = skip ? `${count} ${unit}, ${skip} skipped` : `${count} ${unit}`;
        showToast(`Installed ${detail}`, "success");
      }
      if (res.errors && res.errors.length) showToast(res.errors[0], "error");
    };
    $("#mods-view").onclick = (e) => {
      const btn = e.target.closest("[data-view]");
      if (!btn || btn.classList.contains("active")) return;
      tickSound(500);
      setModsView(btn.dataset.view);
    };
    $("#profiles-view").onclick = (e) => {
      const btn = e.target.closest("[data-view]");
      if (!btn || btn.classList.contains("active")) return;
      tickSound(500);
      setProfilesView(btn.dataset.view);
    };
    $("#library-actions").onclick = (e) => {
      const btn = e.target.closest("[data-lib]");
      if (btn) onLibraryAction(btn.dataset.lib, null);
    };
    $("#library-list").onclick = (e) => {
      const btn = e.target.closest("[data-lib]");
      const row = e.target.closest("[data-profile], [data-build], [data-snapshot]");
      if (btn) {
        onLibraryAction(btn.dataset.lib, row, btn.closest("[data-slot]")?.dataset.slot);
        return;
      }
      if (row?.dataset.profile && !e.target.closest("input")) {
        state.selectedProfile = row.dataset.profile;
        renderLibrary();
      }
    };
    $("#mods-filter").onclick = (e) => {
      const btn = e.target.closest("[data-filter]");
      if (!btn) return;
      tickSound(500);
      state.modsFilter = btn.dataset.filter;
      $$("#mods-filter .sub-tab").forEach((b) => b.classList.toggle("active", b === btn));
      clearGamepadFocus();
      renderMods();
      if (state.modsFilter === "patches") loadPresets();
    };
    $("#hub-type").onchange = () => loadHubCatalog(1);
    $("#hub-search").oninput = () => {
      clearTimeout(state.hubSearchTimer);
      state.hubSearchTimer = setTimeout(() => loadHubCatalog(1), 240);
    };
    $("#hub-list").onclick = e => {
      const card = e.target.closest("[data-hub-slug]");
      if (!card) return;
      const slug = card.dataset.hubSlug;
      const button = e.target.closest("[data-hub-install]");
      const item = state.hub.items.find(m => m.slug === slug);
      if (button && (!item.installed || state.hub.updates[slug] || item.update_available)) installFromHub(slug, item);
      else openHubDetail(slug);
    };
    $("#hub-category").onchange = (e) => {
      state.hub.category = e.target.value;
      loadHubCatalog(1);
    };
    $("#hub-sort").onchange = (e) => {
      state.hub.sort = e.target.value;
      loadHubCatalog(1);
    };
    $("#btn-hub-refresh").onclick = () => {
      tickSound(500);
      loadHubCatalog(1, true);
    };
    $("#mods-search").oninput = (e) => {
      state.modsQuery = e.target.value;
      renderMods();
    };
    $("#mod-list").addEventListener("change", async (e) => {
      const input = e.target.closest("[data-toggle-kind]");
      if (!input) return;
      tickSound(input.checked ? 600 : 420);
      const kind = input.dataset.toggleKind;
      let res;
      if (kind === "asset-group") {
        let items = [];
        try {
          items = JSON.parse(input.dataset.groupItems || "[]");
        } catch (_) {
          items = [];
        }
        res = await callApi("toggle_asset_group", items, input.checked);
      } else if (kind === "pkg-subitem") {
        res = await callApi(
          "toggle_package_subitem",
          input.dataset.pkgId,
          input.dataset.pkgSubcat,
          input.dataset.pkgSubrel,
          input.checked
        );
      } else if (kind === "asset") {
        res = await callApi("toggle_asset", input.dataset.toggleCategory, input.dataset.toggleName, input.checked);
      } else {
        res = await callApi(kind === "plugin" ? "toggle_plugin" : "toggle_script", input.dataset.toggleName, input.checked);
      }
      if (res && res.ok) {
        state.mods = {
          plugins: res.mods.plugins || [],
          scripts: res.mods.scripts || [],
          assets: res.mods.assets || [],
        };
        state.data = res.state;
        renderGlobal();
        renderMods();
      } else {
        renderMods();
        showToast((res && res.error) || "Toggle failed", "error");
      }
    });
    $("#mod-list").addEventListener("click", (e) => {
      const btn = e.target.closest("[data-reveal-file]");
      if (btn) {
        callApi("reveal_file", btn.dataset.revealFile);
        return;
      }
      if (e.target.closest(".mod-ctrl")) return;
      const groupRow = e.target.closest(".mod-group-row");
      if (groupRow && groupRow.dataset.groupKey) {
        const key = groupRow.dataset.groupKey;
        if (state.modsExpanded.has(key)) {
          state.modsExpanded.delete(key);
          tickSound(440);
        } else {
          state.modsExpanded.add(key);
          tickSound(540);
        }
        renderMods();
      }
    });

    // Patches filter
    $("#btn-open-presets-folder").onclick = () => {
      const act = activeRunner();
      if (act) callApi("open_path", `${act.runner_dir}\\mods`);
    };
    $("#conflict-toggle").onclick = () => {
      state.conflictsExpanded = !state.conflictsExpanded;
      renderPresets();
    };
    $("#preset-groups").addEventListener("change", async (e) => {
      const input = e.target.closest("[data-preset-id]");
      if (!input) return;
      tickSound(input.checked ? 600 : 420);
      const res = await callApi("toggle_preset", input.dataset.presetId, input.checked);
      if (res.ok) {
        state.presets = { presets: res.data.presets || [], conflicts: res.data.conflicts || [] };
        state.data = res.state;
        renderGlobal();
        renderPresets();
      } else {
        input.checked = !input.checked;
        showToast(res.error || "Failed to update preset", "error");
      }
    });

    // Config page
    $("#config-mode-tabs").onclick = (e) => {
      const btn = e.target.closest("[data-subtab]");
      if (!btn) return;
      tickSound(500);
      state.configSubtab = btn.dataset.subtab;
      $$("#config-mode-tabs .sub-tab").forEach((b) => b.classList.toggle("active", b === btn));
      $$(".subview").forEach((v) => v.classList.toggle("active", v.id === `subview-${state.configSubtab}`));
    };
    $("#config-guided-groups").addEventListener("change", (e) => {
      const el = e.target.closest("[data-ini-key]");
      if (!el) return;
      state.guidedDraft[el.dataset.iniKey] = el.type === "checkbox" ? (el.checked ? "true" : "false") : el.value;
      state.configDirty = true;
      updateDirtyUI();
    });
    $("#raw-ini-editor").oninput = (e) => {
      state.rawDraft = e.target.value;
      state.configDirty = true;
      updateDirtyUI();
    };
    $("#btn-open-ini-ext").onclick = () => {
      if (state.config && state.config.path) callApi("open_path", state.config.path);
    };
    $("#btn-config-save").onclick = saveConfig;
    $("#btn-config-revert").onclick = () => {
      if (!state.config) return;
      state.guidedDraft = { ...(state.config.values || {}) };
      state.rawDraft = state.config.raw || "";
      state.configDirty = false;
      renderConfig();
      renderGlobal();
    };

    // Logs page
    $("#logs-level-filter").onclick = (e) => {
      const btn = e.target.closest("[data-level]");
      if (!btn) return;
      tickSound(500);
      state.logsLevel = btn.dataset.level;
      $$("#logs-level-filter .sub-tab").forEach((b) => b.classList.toggle("active", b === btn));
      renderLogs();
    };
    $("#logs-search").oninput = (e) => {
      state.logsQuery = e.target.value;
      renderLogs();
    };
    $("#logs-live-toggle").onchange = (e) => setLiveTail(e.target.checked);
    $("#btn-reload-logs").onclick = () => loadLogs();
    $("#btn-export-bundle").onclick = async () => {
      const res = await callApi("export_support_bundle");
      if (res.cancelled) return;
      if (res.ok) showToast(`Exported ${res.filename}`, "success");
      else showToast(res.error || "Export failed", "error");
    };

    // Full-window drag & drop
    const stage = $("#main-stage");
    stage.addEventListener("dragenter", (e) => {
      e.preventDefault();
      state.dragDepth += 1;
      const act = activeRunner();
      if (act) {
        $("#drop-overlay-title").textContent = act.title;
        $("#drop-overlay").hidden = false;
      }
    });
    stage.addEventListener("dragover", (e) => e.preventDefault());
    stage.addEventListener("dragleave", () => {
      state.dragDepth = Math.max(0, state.dragDepth - 1);
      if (state.dragDepth === 0) $("#drop-overlay").hidden = true;
    });
    stage.addEventListener("drop", (e) => {
      e.preventDefault();
      state.dragDepth = 0;
      $("#drop-overlay").hidden = true;
      handleDroppedFiles(e.dataTransfer && e.dataTransfer.files);
    });

    // HUD prompts, Drawer, Modal, External links
    $("#hud-check-updates").onclick = () => callApi("check_updates");
    $("#hud-primary-hint").onclick = () => {
      if (state.page === "play") {
        const act = activeRunner();
        if (act) runLaunch(act.id);
      } else if (state.page === "config" && state.configDirty) {
        saveConfig();
      }
    };
    $("#btn-close-drawer").onclick = () => toggleDrawer(false);
    $("#drawer-backdrop").onclick = () => toggleDrawer(false);
    $("#btn-clear-activity").onclick = async () => {
      await callApi("clear_activity");
      if (state.data) state.data.activity = [];
      renderActivity();
    };
    $("#modal-close").onclick = closeModal;
    $("#modal-backdrop").onclick = (e) => {
      if (e.target === $("#modal-backdrop")) closeModal();
    };

    document.addEventListener("click", (e) => {
      const ext = e.target.closest("[data-external]");
      if (ext) {
        e.preventDefault();
        callApi("open_external_url", ext.dataset.external);
      }
    });

    // Keyboard navigation (authentic Q/E cycling, Enter to launch, Arrow keys on Play)
    let lastMouseX = -1;
    let lastMouseY = -1;
    document.addEventListener("mousemove", (e) => {
      if (state.inputMode !== "keyboard") {
        if (lastMouseX >= 0 && Math.hypot(e.clientX - lastMouseX, e.clientY - lastMouseY) > 6) {
          setInputMode("keyboard");
        }
      }
      lastMouseX = e.clientX;
      lastMouseY = e.clientY;
    });

    window.addEventListener("gamepadconnected", (e) => {
      const kind = detectControllerKind(e.gamepad);
      showToast(`${kind === "ps" ? "PlayStation" : "Controller"} connected — LB/RB or D-pad to navigate`, "info");
      startGamepadPolling();
    });
    window.addEventListener("gamepaddisconnected", () => {
      if (!activeGamepads().length) setInputMode("keyboard");
    });
    // Also detect already-connected controllers on startup
    setInterval(startGamepadPolling, 1500);

    document.addEventListener("keydown", (e) => {
      setInputMode("keyboard");
      const tag = (e.target && e.target.tagName) || "";
      const typing = tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT";

      if (e.key === "Escape") {
        if (state.page === "profiles" && state.libraryBar && $("#modal-backdrop").hidden) {
          if (state.profilesView === "saves") return onSaveAction("cancel-bar");
          state.libraryBar = null;
          renderLibrary();
          return;
        }
        closeModal();
        toggleDrawer(false);
        return;
      }
      if (e.key === "F5") {
        e.preventDefault();
        callApi("check_updates");
        return;
      }
      if (e.ctrlKey && e.key.toLowerCase() === "s" && state.page === "config" && state.configDirty) {
        e.preventDefault();
        saveConfig();
        return;
      }
      if ((e.key === "ArrowLeft" || e.key === "ArrowRight") && e.target.closest && e.target.closest(".view-switch")) {
        e.preventDefault();
        const tabs = [...e.target.closest(".view-switch").querySelectorAll(".sub-tab")];
        const index = tabs.indexOf(e.target);
        const next = tabs[index + (e.key === "ArrowRight" ? 1 : -1)];
        if (next) next.focus(), next.click();
        return;
      }
      if (typing || e.ctrlKey || e.altKey || e.metaKey) return;
      if ((e.key === "ArrowDown" || e.key === "ArrowUp") && (state.page === "mods" || state.page === "profiles") && $("#modal-backdrop").hidden) {
        e.preventDefault();
        if (state.page === "profiles") {
          const list = getFocusableList();
          const index = list.indexOf(document.activeElement);
          const step = e.key === "ArrowDown" ? 1 : -1;
          libraryFocus(list[index < 0 ? 0 : (index + step + list.length) % list.length]);
        } else {
          moveGamepadFocus(0, e.key === "ArrowDown" ? 1 : -1);
        }
        return;
      }

      const low = e.key.toLowerCase();
      if (low === "q") {
        e.preventDefault();
        cyclePage(-1);
      } else if (low === "e") {
        e.preventDefault();
        cyclePage(1);
      } else if (e.key === "Enter" && state.page === "play" && $("#modal-backdrop").hidden && document.activeElement === document.body) {
        const act = activeRunner();
        if (act) runLaunch(act.id);
      } else if ((e.key === "ArrowDown" || e.key === "ArrowUp") && state.page === "play" && $("#modal-backdrop").hidden) {
        const installs = (state.data && state.data.installs) || [];
        if (installs.length > 1) {
          e.preventDefault();
          const idx = installs.findIndex((i) => i.id === state.data.active_id);
          const delta = e.key === "ArrowDown" ? 1 : -1;
          const next = installs[(idx + delta + installs.length) % installs.length];
          if (next) selectRunner(next.id);
        }
      }
    });

    $("#hud-secondary-hint").onclick = triggerSecondaryShortcut;
    $("#hud-back-hint").onclick = triggerGamepadBack;

    // Expose hooks for preview/testing
    window.__viseGroupLooseAssets = groupLooseAssets;
    window.__viseSetInputMode = (mode) => {
      setInputMode(mode);
      if (mode !== "keyboard") {
        const list = getFocusableList();
        if (list.length) focusElement(list[0]);
      }
    };

    window.addEventListener("resize", updateNavUnderline);
  }

  async function setupTauriListeners() {
    const evApi = window.__TAURI__ && window.__TAURI__.event;
    if (!evApi || typeof evApi.listen !== "function") return;
    await evApi.listen("vise-event", (ev) => {
      const p = ev && ev.payload;
      if (p && p.event) window.__viseEvent(p.event, p.payload);
    });
    await evApi.listen("vise-window-focus", (ev) => {
      setWindowFocused(Boolean(ev && ev.payload));
    });
    await evApi.listen("tauri://blur", () => setWindowFocused(false));
    await evApi.listen("tauri://focus", () => setWindowFocused(true));
    await evApi.listen("tauri://drag-enter", () => {
      const act = activeRunner();
      if (act) {
        $("#drop-overlay-title").textContent = act.title;
        $("#drop-overlay").hidden = false;
      }
    });
    await evApi.listen("tauri://drag-leave", () => {
      $("#drop-overlay").hidden = true;
    });
    await evApi.listen("tauri://drag-drop", (ev) => {
      $("#drop-overlay").hidden = true;
      const paths = (ev && ev.payload && ev.payload.paths) || [];
      if (paths.length) handleDroppedPaths(paths);
    });
  }

  async function boot() {
    await setupTauriListeners();
    bindEvents();
    $("#page-play").classList.add("initial-boot");
    const initial = await callApi("get_state");
    if (initial && initial.app) {
      state.data = initial;
      renderGlobal();
    }
    const link = await callApi("take_startup_slug");
    if (link?.slug) {
      openInstallPrompt(link.slug);
    }
    requestAnimationFrame(updateNavUnderline);
    setTimeout(updateNavUnderline, 120);
  }

  if (tauriInvoke()) {
    boot();
  } else if (window.pywebview && window.pywebview.api) {
    boot();
  } else {
    window.addEventListener("pywebviewready", boot, { once: true });
    setTimeout(() => {
      if (!state.data && (tauriInvoke() || (window.pywebview && window.pywebview.api))) boot();
    }, 120);
  }
})();
