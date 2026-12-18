import { useEffect, useCallback, useRef } from "react";
import { getCurrentWindow, LogicalSize, LogicalPosition } from "@tauri-apps/api/window";
import {
  appInit,
  closeDoc,
  ensureSavedOrDiscard,
  flushPendingSettings,
  settingsSet,
} from "@/lib/api";
import { setLang, tr, type Lang } from "@/lib/i18n";
import {
  DEFAULT_LEFT_PANEL_WIDTH,
  DEFAULT_RIGHT_PANEL_WIDTH,
  MAX_ZOOM,
  MIN_ZOOM,
  ALL_TOOLS,
  useAppStore,
} from "@/store/useAppStore";
import { LayersPanel } from "@/components/panels/LayersPanel";
import { PalettePanel } from "@/components/panels/PalettePanel";
import { CanvasArea } from "@/components/canvas/CanvasArea";
import { MenuBar } from "@/components/layout/MenuBar";
import { Toolbar } from "@/components/layout/Toolbar";
import { Home } from "@/pages/Home";
import { ModalLayer } from "./ModalLayer";

const DEFAULT_WINDOW_W = 1280;
const DEFAULT_WINDOW_H = 720;
const MIN_WINDOW_W = 700;
const MIN_WINDOW_H = 500;
const WINDOW_FRAME_W = 16;
const WINDOW_FRAME_H = 56;

async function persistWindowGeometry() {
  const win = getCurrentWindow();
  try {
    const [pos, size, maximized] = await Promise.all([
      win.outerPosition(),
      win.innerSize(),
      win.isMaximized(),
    ]);
    const scale = window.devicePixelRatio || 1;
    const lx = Math.round(pos.x / scale);
    const ly = Math.round(pos.y / scale);
    const lw = Math.round(size.width / scale);
    const lh = Math.round(size.height / scale);
    if (
      ![lx, ly, lw, lh].every(Number.isFinite) ||
      lw <= 0 ||
      lh <= 0 ||
      lx <= -10000 ||
      ly <= -10000
    ) {
      return;
    }
    await Promise.all([
      settingsSet("win.x", String(lx)),
      settingsSet("win.y", String(ly)),
      settingsSet("win.w", String(lw)),
      settingsSet("win.h", String(lh)),
      settingsSet("win.maximized", maximized ? "true" : "false"),
    ]);
  } catch {
    // geometry is best-effort; never block close
  }
}

function screenWorkArea() {
  const scr = window.screen as Screen & { availLeft?: number; availTop?: number };
  return {
    left: Number.isFinite(scr.availLeft) ? (scr.availLeft as number) : 0,
    top: Number.isFinite(scr.availTop) ? (scr.availTop as number) : 0,
    width: scr.availWidth || scr.width || 1280,
    height: scr.availHeight || scr.height || 720,
  };
}

async function restoreWindowGeometry(settings: Record<string, string>) {
  const win = getCurrentWindow();
  const area = screenWorkArea();
  const usableW = Math.max(1, area.width - WINDOW_FRAME_W);
  const usableH = Math.max(1, area.height - WINDOW_FRAME_H);
  const defaultW = Math.min(DEFAULT_WINDOW_W, usableW);
  const defaultH = Math.min(DEFAULT_WINDOW_H, usableH);

  const parseIntSafe = (raw: string | undefined) => {
    const n = Number.parseInt(raw ?? "", 10);
    return Number.isFinite(n) ? n : null;
  };
  const savedW = parseIntSafe(settings["win.w"]);
  const savedH = parseIntSafe(settings["win.h"]);
  const savedX = parseIntSafe(settings["win.x"]);
  const savedY = parseIntSafe(settings["win.y"]);
  const hasSize = savedW !== null && savedH !== null && savedW > 0 && savedH > 0;
  const tooBig = !hasSize || savedW > usableW || savedH > usableH;

  let w: number;
  let h: number;
  if (tooBig) {
    w = defaultW;
    h = defaultH;
  } else {
    w = Math.max(Math.min(MIN_WINDOW_W, usableW), Math.min(savedW, usableW));
    h = Math.max(Math.min(MIN_WINDOW_H, usableH), Math.min(savedH, usableH));
  }

  const maxX = area.left + Math.max(0, area.width - w - WINDOW_FRAME_W);
  const maxY = area.top + Math.max(0, area.height - h - WINDOW_FRAME_H);
  const centerX = area.left + Math.round(Math.max(0, area.width - w) / 2);
  const centerY = area.top + Math.round(Math.max(0, area.height - h) / 2);
  const x = tooBig || savedX === null ? centerX : Math.min(Math.max(savedX, area.left), maxX);
  const y = tooBig || savedY === null ? centerY : Math.min(Math.max(savedY, area.top), maxY);

  try {
    await win.setSize(new LogicalSize(w, h));
    await win.setPosition(new LogicalPosition(x, y));
    if (settings["win.maximized"] === "true") await win.maximize();
  } catch {
    // 窗口几何恢复失败不影响使用
  }
}

function syncTitle() {
  const { doc, filePath } = useAppStore.getState();
  let title = tr("app.title");
  if (filePath) {
    const sep = Math.max(filePath.lastIndexOf("/"), filePath.lastIndexOf("\\"));
    title += " — " + (sep >= 0 ? filePath.slice(sep + 1) : filePath);
  }
  if (doc?.dirty) title += "  — 未保存 *";
  getCurrentWindow().setTitle(title).catch(() => {});
}

function StatusBar() {
  const doc = useAppStore((s) => s.doc);
  const mousePos = useAppStore((s) => s.mousePos);
  const zoom = useAppStore((s) => s.zoom);
  const lang = useAppStore((s) => s.settings.lang) || "zh";
  void lang;
  if (!doc) return null;
  return (
    <div className="status-bar">
      <span>{mousePos ? `X:${mousePos.x} Y:${mousePos.y}` : "X:- Y:-"}</span>
      <span>{`${doc.width}×${doc.height}`}</span>
      <span>{`${tr("status.layers")}: ${doc.layers.length}`}</span>
      <span className={doc.dirty ? "status-dirty" : ""}>
        {doc.dirty ? tr("status.unsaved") : tr("status.saved")}
      </span>
      <span>{zoom < 1 ? `${Math.round(zoom * 100)}%` : `${zoom}x`}</span>
    </div>
  );
}

export function App() {
  const doc = useAppStore((s) => s.doc);
  const filePath = useAppStore((s) => s.filePath);
  const lang = useAppStore((s) => s.settings.lang) || "zh";
  const locked = useAppStore((s) => s.settings["workspace.locked"] === "true");
  const leftPanelWidth = useAppStore((s) => s.leftPanelWidth);
  const rightPanelWidth = useAppStore((s) => s.rightPanelWidth);
  const setPanelWidths = useAppStore((s) => s.setPanelWidths);
  const setSettingsOpen = useAppStore((s) => s.setSettingsOpen);
  const setNewCanvasOpen = useAppStore((s) => s.setNewCanvasOpen);
  const setCanvasDialogOpen = useAppStore((s) => s.setCanvasDialogOpen);
  const closePromptOpen = useRef(false);

  useEffect(() => {
    appInit().then((init) => {
      const s = useAppStore.getState();
      s.setSettings(init.settings);
      s.setPalette(init.palette);
      setLang((init.settings.lang as Lang) || "zh");
      const clampInt = (raw: string | undefined, min: number, max: number, fallback: number) => {
        const n = Number.parseInt(raw ?? "", 10);
        return Number.isFinite(n) ? Math.max(min, Math.min(max, n)) : fallback;
      };
      s.setPanelWidths(
        clampInt(init.settings["panel.width"], 180, 400, DEFAULT_LEFT_PANEL_WIDTH),
        clampInt(init.settings["palette.width"], 240, 460, DEFAULT_RIGHT_PANEL_WIDTH),
      );
      const toolIdx = Number.parseInt(init.settings.tool ?? "", 10);
      const savedTool = Number.isFinite(toolIdx) ? ALL_TOOLS[toolIdx] : undefined;
      if (savedTool) s.setTool(savedTool);
      const savedZoom = Number.parseFloat(init.settings.zoom ?? "");
      if (Number.isFinite(savedZoom)) {
        s.setViewport({ zoom: Math.max(MIN_ZOOM, Math.min(MAX_ZOOM, savedZoom)) });
      }
      const rawColor = Number.parseInt(init.settings["brush.color"] ?? "", 10);
      if (Number.isFinite(rawColor)) {
        const c = rawColor >>> 0;
        s.setFgColor({ r: (c & 0xff0000) >> 16, g: (c & 0xff00) >> 8, b: c & 0xff, a: 255 });
      }
      const slots = { ...s.radiusMap };
      for (const slot of ["brush", "eraser"] as const) {
        const idx = slot === "brush" ? 0 : 1;
        const r = Number.parseInt(init.settings[`brush.radius.${idx}`] ?? "", 10);
        if (Number.isFinite(r)) slots[slot] = Math.max(0, Math.min(32, r));
      }
      s.setRadiusMap(slots);
      const currentRadius = Number.parseInt(init.settings["brush.radius"] ?? "", 10);
      const tool = savedTool ?? "brush";
      const slot = tool === "eraser" ? "eraser" : "brush";
      const r = Number.isFinite(currentRadius)
        ? Math.max(0, Math.min(32, currentRadius))
        : slots[slot];
      s.setRadius(r);
      const savedTol = Number.parseInt(init.settings["wand.tolerance"] ?? "", 10);
      s.setWandTolerance(Number.isFinite(savedTol) ? Math.max(0, Math.min(255, savedTol)) : 0);
      void restoreWindowGeometry(init.settings);
    });
  }, []);

  useEffect(() => {
    syncTitle();
  }, [doc, filePath, lang]);

  // 关闭守卫：dirty 时询问保存/不保存/取消；关闭前 flush 设置与窗口几何
  useEffect(() => {
    const unlisten = getCurrentWindow().onCloseRequested(async (event) => {
      event.preventDefault();
      if (closePromptOpen.current) return;
      closePromptOpen.current = true;
      try {
        if (!(await ensureSavedOrDiscard(tr("msg.unsavedClose")))) return;
        try {
          await flushPendingSettings();
          await persistWindowGeometry();
        } finally {
          await getCurrentWindow().destroy();
        }
      } finally {
        closePromptOpen.current = false;
      }
    });
    return () => {
      unlisten.then((fn) => fn());
    };
  }, []);

  const enterHome = useCallback(async () => {
    const s = useAppStore.getState();
    s.setSettingsOpen(false);
    s.setNewCanvasOpen(false);
    s.setCanvasDialogOpen(false);
    await closeDoc();
  }, []);

  const goHome = useCallback(async () => {
    if (!(await ensureSavedOrDiscard(tr("msg.unsavedHome")))) return;
    await enterHome();
  }, [enterHome]);

  const newFromEditor = useCallback(() => {
    setNewCanvasOpen(true);
  }, [setNewCanvasOpen]);

  useEffect(() => {
    const onMenuNew = () => newFromEditor();
    window.addEventListener("cloudpxl-menu-new", onMenuNew);
    return () => window.removeEventListener("cloudpxl-menu-new", onMenuNew);
  }, [newFromEditor]);

  const startDrag = useCallback(
    (side: "left" | "right") => (e: React.PointerEvent) => {
      if (useAppStore.getState().settings["workspace.locked"] === "true") return;
      e.preventDefault();
      const startX = e.clientX;
      const { leftPanelWidth: lw, rightPanelWidth: rw } = useAppStore.getState();
      const move = (ev: PointerEvent) => {
        const dx = ev.clientX - startX;
        if (side === "left") {
          setPanelWidths(Math.max(180, Math.min(400, lw + dx)), rw);
        } else {
          setPanelWidths(lw, Math.max(240, Math.min(460, rw - dx)));
        }
      };
      const up = () => {
        window.removeEventListener("pointermove", move);
        window.removeEventListener("pointerup", up);
        const s = useAppStore.getState();
        void settingsSet("panel.width", String(s.leftPanelWidth));
        void settingsSet("palette.width", String(s.rightPanelWidth));
      };
      window.addEventListener("pointermove", move);
      window.addEventListener("pointerup", up);
    },
    [setPanelWidths],
  );

  if (!doc) {
    return (
      <div className="app-root">
        <Home onOpenSettings={() => setSettingsOpen(true)} />
        <ModalLayer />
      </div>
    );
  }

  return (
    <div className="app-root">
      <MenuBar
        onHome={() => void goHome()}
        onNewCanvas={newFromEditor}
        onOpenCanvasDialog={() => setCanvasDialogOpen(true)}
        onOpenSettings={() => setSettingsOpen(true)}
      />
      <Toolbar />
      <div className="app-body">
        <div className="panel-wrap" style={{ width: leftPanelWidth }}>
          <LayersPanel />
        </div>
        <div
          className={locked ? "splitter locked" : "splitter"}
          onPointerDown={startDrag("left")}
        />
        <CanvasArea />
        <div
          className={locked ? "splitter locked" : "splitter"}
          onPointerDown={startDrag("right")}
        />
        <div className="panel-wrap" style={{ width: rightPanelWidth }}>
          <PalettePanel />
        </div>
      </div>
      <StatusBar />
      <ModalLayer />
    </div>
  );
}
