import { useCallback, useEffect } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { MAX_ZOOM, MIN_ZOOM, stepZoomLevel, useAppStore, ZOOM_LEVELS } from "@/store/useAppStore";
import {
  layerAdd,
  layerMove,
  openDocDialog,
  redo,
  saveDocAsDialog,
  saveDocSmart,
  setCurrentRadius,
  setFgColorPref,
  setToolPref,
  setViewportPref,
  selectionClear,
  selectionClearPixels,
  selectionCopy,
  selectionCut,
  selectionFloatBegin,
  selectionFloatCancel,
  selectionFloatCommit,
  selectionMove,
  selectionPaste,
  undo,
} from "@/lib/api";
import type { ToolName } from "@/lib/types";

// 工具快捷键：B/E/F(G)/K/R/O/I/V(S)/M(W)/U(L)
const TOOL_KEYS: Record<string, ToolName> = {
  b: "brush",
  e: "eraser",
  f: "fill",
  g: "fill",
  i: "picker",
  k: "line",
  r: "rect",
  o: "ellipse",
  v: "select",
  s: "select",
  m: "wand",
  w: "wand",
  u: "lasso",
  l: "lasso",
};

export const RADIUS_MIN = 0;
export const RADIUS_MAX = 32;

export function clampPan(
  panX: number,
  panY: number,
  viewportW: number,
  viewportH: number,
  docW: number,
  docH: number,
  zoom: number,
): { panX: number; panY: number } {
  const margin = 32;
  const maxX = Math.max(margin, viewportW / 2 + (docW * zoom) / 2 - margin);
  const maxY = Math.max(margin, viewportH / 2 + (docH * zoom) / 2 - margin);
  return {
    panX: Math.max(-maxX, Math.min(maxX, panX)),
    panY: Math.max(-maxY, Math.min(maxY, panY)),
  };
}

export function useCanvasInteractions(
  viewportRef: React.RefObject<HTMLDivElement | null>,
) {
  const zoom = useAppStore((s) => s.zoom);

  const zoomTo = useCallback(
    (clientX: number, clientY: number, next: number) => {
      const el = viewportRef.current;
      if (!el) return;
      const s = useAppStore.getState();
      const clampedZoom = Math.min(MAX_ZOOM, Math.max(MIN_ZOOM, next));
      if (clampedZoom === s.zoom) return;
      const rect = el.getBoundingClientRect();
      const cx = clientX - rect.left - rect.width / 2;
      const cy = clientY - rect.top - rect.height / 2;
      const rawPanX = cx - ((cx - s.panX) / s.zoom) * clampedZoom;
      const rawPanY = cy - ((cy - s.panY) / s.zoom) * clampedZoom;
      const clamped = s.doc
        ? clampPan(rawPanX, rawPanY, rect.width, rect.height, s.doc.width, s.doc.height, clampedZoom)
        : { panX: rawPanX, panY: rawPanY };
      void setViewportPref({
        zoom: clampedZoom,
        panX: clamped.panX,
        panY: clamped.panY,
      });
    },
    [viewportRef],
  );

  const zoomAt = useCallback(
    (clientX: number, clientY: number, deltaSteps: number) => {
      const s = useAppStore.getState();
      const next = stepZoomLevel(s.zoom, deltaSteps);
      zoomTo(clientX, clientY, next);
    },
    [zoomTo],
  );

  // 中心锚点缩放（+/- 键，×2/÷2 并贴合 ZOOM_LEVELS）
  const zoomMul = useCallback(
    (m: number) => {
      const el = viewportRef.current;
      if (!el) return;
      const s = useAppStore.getState();
      const target = s.zoom * m;
      let next = ZOOM_LEVELS[0];
      let best = Infinity;
      for (const z of ZOOM_LEVELS) {
        const d = Math.abs(z - target);
        if (d < best) {
          best = d;
          next = z;
        }
      }
      const rect = el.getBoundingClientRect();
      zoomTo(rect.left + rect.width / 2, rect.top + rect.height / 2, next);
    },
    [viewportRef, zoomTo],
  );

  // wheel 缩放（按当前缩放分档步进）；Alt+滚轮调半径
  useEffect(() => {
    const el = viewportRef.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const s = useAppStore.getState();
      if (e.altKey) {
        const r = s.radius + (e.deltaY < 0 ? 1 : -1);
        void setCurrentRadius(Math.max(RADIUS_MIN, Math.min(RADIUS_MAX, r)));
        return;
      }
      const dir = e.deltaY < 0 ? 1 : -1;
      const mag = s.zoom < 8 ? 1 : s.zoom < 24 ? 2 : 4;
      const step = dir < 0 && s.zoom <= 8 ? -1 : dir * mag;
      zoomAt(e.clientX, e.clientY, step);
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, [zoomAt, viewportRef]);

  // 右键 / 中键 / Space+左键 拖拽平移
  useEffect(() => {
    const el = viewportRef.current;
    if (!el) return;
    let panning = false;
    let sx = 0,
      sy = 0,
      ox = 0,
      oy = 0;

    const down = (e: PointerEvent) => {
      const space = useAppStore.getState().spaceDown;
      if (e.button === 2 || e.button === 1 || (e.button === 0 && space)) {
        panning = true;
        sx = e.clientX;
        sy = e.clientY;
        const s = useAppStore.getState();
        ox = s.panX;
        oy = s.panY;
        try {
          el.setPointerCapture(e.pointerId);
        } catch {
          // 忽略
        }
        e.preventDefault();
      }
    };
    const move = (e: PointerEvent) => {
      if (!panning) return;
      const s = useAppStore.getState();
      const rawX = ox + e.clientX - sx;
      const rawY = oy + e.clientY - sy;
      const clamped = s.doc
        ? clampPan(rawX, rawY, el.clientWidth, el.clientHeight, s.doc.width, s.doc.height, s.zoom)
        : { panX: rawX, panY: rawY };
      void setViewportPref(clamped);
    };
    const up = (e: PointerEvent) => {
      if (!panning) return;
      panning = false;
      try {
        el.releasePointerCapture(e.pointerId);
      } catch {
        // 忽略
      }
    };
    const ctx = (e: MouseEvent) => e.preventDefault();

    el.addEventListener("pointerdown", down);
    el.addEventListener("pointermove", move);
    el.addEventListener("pointerup", up);
    el.addEventListener("contextmenu", ctx);
    return () => {
      el.removeEventListener("pointerdown", down);
      el.removeEventListener("pointermove", move);
      el.removeEventListener("pointerup", up);
      el.removeEventListener("contextmenu", ctx);
    };
  }, [viewportRef]);

  // 空格平移状态监听
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.code !== "Space" || e.repeat) return;
      const s = useAppStore.getState();
      if (s.settingsOpen || s.newCanvasOpen || s.canvasDialogOpen || s.unsavedPrompt || s.pngSavePrompt || s.recolor) {
        return;
      }
      const el = e.target as HTMLElement | null;
      const tag = el?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || el?.isContentEditable) return;
      e.preventDefault();
      s.setSpaceDown(true);
    };
    const onKeyUp = (e: KeyboardEvent) => {
      if (e.code === "Space") {
        useAppStore.getState().setSpaceDown(false);
      }
    };
    const onBlur = () => useAppStore.getState().setSpaceDown(false);
    window.addEventListener("keydown", onKeyDown);
    window.addEventListener("keyup", onKeyUp);
    window.addEventListener("blur", onBlur);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      window.removeEventListener("keyup", onKeyUp);
      window.removeEventListener("blur", onBlur);
    };
  }, []);

  // 快捷键全集（模态框或重着色开启时隔离后台画布快捷键）
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const s = useAppStore.getState();
      if (
        s.settingsOpen ||
        s.newCanvasOpen ||
        s.canvasDialogOpen ||
        s.unsavedPrompt ||
        s.pngSavePrompt ||
        s.recolor
      ) {
        return;
      }
      const el = e.target as HTMLElement | null;
      const tag = el?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || el?.isContentEditable) return;

      if (e.ctrlKey || e.metaKey) {
        const k = e.key.toLowerCase();
        if (k === "z") {
          e.preventDefault();
          if (e.shiftKey) void redo();
          else void undo();
        } else if (k === "y") {
          e.preventDefault();
          void redo();
        } else if (k === "c") {
          e.preventDefault();
          void selectionCopy();
        } else if (k === "x") {
          e.preventDefault();
          void selectionCut();
        } else if (k === "v") {
          e.preventDefault();
          const sel = s.doc?.selection;
          const x = s.mousePos?.x ?? sel?.x ?? 0;
          const y = s.mousePos?.y ?? sel?.y ?? 0;
          void selectionPaste(x, y);
        } else if (e.key === "ArrowUp" || e.key === "ArrowDown") {
          e.preventDefault();
          const doc = s.doc;
          if (doc && doc.width > 0) {
            const up = e.key === "ArrowUp";
            if (up ? doc.activeLayer < doc.layers.length - 1 : doc.activeLayer > 0) {
              void layerMove(doc.activeLayer, up ? 1 : -1);
            }
          }
        } else if (k === "n") {
          e.preventDefault();
          window.dispatchEvent(new CustomEvent("cloudpxl-menu-new"));
        } else if (k === "o") {
          e.preventDefault();
          void openDocDialog();
        } else if (k === "s") {
          e.preventDefault();
          if (e.shiftKey) void saveDocAsDialog();
          else void saveDocSmart();
        } else if (k === "t") {
          e.preventDefault();
          if (s.moveSel || s.doc?.floating) void selectionFloatCommit();
          else if (s.doc?.selection) void selectionFloatBegin();
        }
        return;
      }

      if (e.key === "Delete" || e.key === "Backspace") {
        if (s.doc?.selection) {
          e.preventDefault();
          void selectionClearPixels();
        }
        return;
      }
      if (e.key.startsWith("Arrow") && s.doc?.selection) {
        e.preventDefault();
        const d =
          e.key === "ArrowLeft"
            ? [-1, 0]
            : e.key === "ArrowRight"
              ? [1, 0]
              : e.key === "ArrowUp"
                ? [0, -1]
                : [0, 1];
        void selectionMove(d[0], d[1]);
        return;
      }
      if (e.key === "Escape") {
        if (s.moveSel || s.doc?.floating) {
          void selectionFloatCancel();
        } else if (s.doc?.selection) {
          void selectionClear();
        }
        window.dispatchEvent(new CustomEvent("cloudpxl-lasso-cancel"));
        return;
      }
      if (e.key === "Enter") {
        if (s.moveSel || s.doc?.floating) {
          e.preventDefault();
          void selectionFloatCommit();
          return;
        }
        window.dispatchEvent(new CustomEvent("cloudpxl-lasso-commit"));
        return;
      }
      if (e.key === "[" || e.key === "]") {
        e.preventDefault();
        const delta = e.key === "]" ? 1 : -1;
        const r = s.radius + delta;
        void setCurrentRadius(Math.max(RADIUS_MIN, Math.min(RADIUS_MAX, r)));
        return;
      }
      if (e.key === "+" || e.key === "=") {
        e.preventDefault();
        zoomMul(2);
        return;
      }
      if (e.key === "-" || e.key === "_") {
        e.preventDefault();
        zoomMul(0.5);
        return;
      }
      if (e.key === "0") {
        e.preventDefault();
        window.dispatchEvent(new CustomEvent("cloudpxl-fit-canvas"));
        return;
      }
      if (e.key.toLowerCase() === "x") {
        e.preventDefault();
        s.swapColors();
        void setFgColorPref(useAppStore.getState().fgColor);
        return;
      }
      if (e.key.toLowerCase() === "n" && s.doc && s.doc.width > 0) {
        e.preventDefault();
        void layerAdd();
        return;
      }
      if (e.key === "F2") {
        e.preventDefault();
        window.dispatchEvent(new CustomEvent("cloudpxl-layer-rename"));
        return;
      }
      if (e.key === "F3") {
        e.preventDefault();
        s.setViewFlag("gridOn", !s.view.gridOn);
        return;
      }
      if (e.key === "F4") {
        e.preventDefault();
        s.setViewFlag("checkerOn", !s.view.checkerOn);
        return;
      }
      if (e.key === "F11") {
        e.preventDefault();
        const win = getCurrentWindow();
        win.isFullscreen().then((fs) => win.setFullscreen(!fs)).catch(() => {});
        return;
      }
      if (e.key.toLowerCase() === "c") {
        e.preventDefault();
        const inp = document.createElement("input");
        inp.type = "color";
        const { r, g, b, a } = s.fgColor;
        inp.value =
          "#" +
          [r, g, b].map((v) => v.toString(16).padStart(2, "0")).join("");
        inp.addEventListener("change", () => {
          const m = inp.value.match(/^#(..)(..)(..)$/);
          if (m) {
            void setFgColorPref({
              r: parseInt(m[1], 16),
              g: parseInt(m[2], 16),
              b: parseInt(m[3], 16),
              a,
            });
          }
        });
        inp.click();
        return;
      }
      const t = TOOL_KEYS[e.key.toLowerCase()];
      if (t) void setToolPref(t);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [zoomMul]);

  return { zoom, zoomAt };
}
