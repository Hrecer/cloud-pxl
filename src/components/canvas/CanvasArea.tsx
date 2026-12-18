import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { MAX_ZOOM, MIN_ZOOM, useAppStore, ZOOM_LEVELS } from "@/store/useAppStore";
import {
  fillAt,
  pickColor,
  scheduleRefresh,
  selectLasso,
  selectRect,
  selectWand,
  selectionClear,
  selectionFloatMove,
  setCurrentRadius,
  setFgColorPref,
  shapeCommit,
  strokeBegin,
  strokeEnd,
  strokeStamp,
} from "@/lib/api";
import { useCanvasInteractions } from "@/hooks/useCanvasInteractions";
import { tr } from "@/lib/i18n";
import type { ShapeKind } from "@/lib/types";

const wallpaperCache = new Map<string, string>();

async function wallpaperToUrl(path: string): Promise<string> {
  let url = wallpaperCache.get(path);
  if (!url) {
    url = await invoke<string>("read_file_base64", { path });
    if (wallpaperCache.size > 8) wallpaperCache.clear();
    wallpaperCache.set(path, url);
  }
  return url;
}

function decodeMaskBase64(b64: string): Uint8Array {
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out;
}

function buildMaskBoundaryPath(
  mask: Uint8Array,
  docW: number,
  docH: number,
  rx: number,
  ry: number,
  rw: number,
  rh: number,
): string {
  if (mask.length !== docW * docH || rw === 0 || rh === 0) return "";
  const parts: string[] = [];
  const xEnd = Math.min(docW, rx + rw);
  const yEnd = Math.min(docH, ry + rh);
  for (let y = Math.max(0, ry); y < yEnd; y++) {
    const row = y * docW;
    for (let x = Math.max(0, rx); x < xEnd; x++) {
      if (mask[row + x] === 0) continue;
      if (y === 0 || mask[(y - 1) * docW + x] === 0) parts.push(`M${x} ${y}h1`);
      if (y === docH - 1 || mask[(y + 1) * docW + x] === 0) parts.push(`M${x} ${y + 1}h1`);
      if (x === 0 || mask[row + x - 1] === 0) parts.push(`M${x} ${y}v1`);
      if (x === docW - 1 || mask[row + x + 1] === 0) parts.push(`M${x + 1} ${y}v1`);
    }
  }
  return parts.join("");
}

function buildBrushOutlinePath(cx: number, cy: number, radius: number, docW: number, docH: number): string {
  const r2 = radius * radius;
  const x0 = Math.max(0, cx - radius);
  const x1 = Math.min(docW - 1, cx + radius);
  const y0 = Math.max(0, cy - radius);
  const y1 = Math.min(docH - 1, cy + radius);
  if (x0 > x1 || y0 > y1) return "";
  const inside = (x: number, y: number) => {
    if (x < x0 || x > x1 || y < y0 || y > y1) return false;
    const dx = x - cx;
    const dy = y - cy;
    return dx * dx + dy * dy <= r2;
  };
  const parts: string[] = [];
  for (let y = y0; y <= y1; y++) {
    for (let x = x0; x <= x1; x++) {
      if (!inside(x, y)) continue;
      if (!inside(x, y - 1)) parts.push(`M${x} ${y}h1`);
      if (!inside(x, y + 1)) parts.push(`M${x} ${y + 1}h1`);
      if (!inside(x - 1, y)) parts.push(`M${x} ${y}v1`);
      if (!inside(x + 1, y)) parts.push(`M${x + 1} ${y}v1`);
    }
  }
  return parts.join("");
}

function constrainShapeEnd(
  kind: ShapeKind,
  x0: number,
  y0: number,
  x1: number,
  y1: number,
  shift: boolean,
): { x1: number; y1: number } {
  if (!shift) return { x1, y1 };
  const dx = x1 - x0;
  const dy = y1 - y0;
  if (kind === "line") {
    const angle = Math.atan2(dy, dx);
    const snapped = Math.round(angle / (Math.PI / 4)) * (Math.PI / 4);
    const dist = Math.hypot(dx, dy);
    return {
      x1: Math.round(x0 + Math.cos(snapped) * dist),
      y1: Math.round(y0 + Math.sin(snapped) * dist),
    };
  }
  const side = Math.max(Math.abs(dx), Math.abs(dy));
  return {
    x1: x0 + (dx >= 0 ? side : -side),
    y1: y0 + (dy >= 0 ? side : -side),
  };
}

/** 独立订阅鼠标坐标与镜像参考线，避免指针移动触发主 CanvasArea 全量重渲染。 */
function BrushCursorOverlay({ width, height, zoom }: { width: number; height: number; zoom: number }) {
  const mousePos = useAppStore((s) => s.mousePos);
  const tool = useAppStore((s) => s.tool);
  const radius = useAppStore((s) => s.radius);
  const mirrorX = useAppStore((s) => s.mirrorX);
  const mirrorY = useAppStore((s) => s.mirrorY);
  const moveSel = useAppStore((s) => s.moveSel);
  const spaceDown = useAppStore((s) => s.spaceDown);
  const floating = useAppStore((s) => Boolean(s.doc?.floating));

  const outline = useMemo(() => {
    if (!mousePos || moveSel || floating || spaceDown) return "";
    if (tool !== "brush" && tool !== "eraser" && tool !== "line" && tool !== "rect" && tool !== "ellipse") {
      return "";
    }
    const pts: [number, number][] = [[mousePos.x, mousePos.y]];
    const mx = width - 1 - mousePos.x;
    const my = height - 1 - mousePos.y;
    if (mirrorX && mx !== mousePos.x) pts.push([mx, mousePos.y]);
    if (mirrorY && my !== mousePos.y) {
      pts.push([mousePos.x, my]);
      if (mirrorX && mx !== mousePos.x) pts.push([mx, my]);
    }
    return pts.map(([px, py]) => buildBrushOutlinePath(px, py, radius, width, height)).join("");
  }, [mousePos, moveSel, floating, spaceDown, tool, radius, mirrorX, mirrorY, width, height]);

  if (!outline && !mirrorX && !mirrorY) return null;

  return (
    <svg
      className="selection-svg"
      width={width * zoom}
      height={height * zoom}
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="none"
    >
      {mirrorX && (
        <line
          x1={width / 2}
          y1={0}
          x2={width / 2}
          y2={height}
          stroke="rgba(79, 140, 255, 0.55)"
          strokeWidth={1}
          strokeDasharray="4 4"
          vectorEffect="non-scaling-stroke"
        />
      )}
      {mirrorY && (
        <line
          x1={0}
          y1={height / 2}
          x2={width}
          y2={height / 2}
          stroke="rgba(79, 140, 255, 0.55)"
          strokeWidth={1}
          strokeDasharray="4 4"
          vectorEffect="non-scaling-stroke"
        />
      )}
      {outline && (
        <path
          d={outline}
          fill="none"
          stroke={tool === "eraser" ? "#ff8d8d" : "#ffffff"}
          strokeOpacity={0.85}
          strokeWidth={1}
          vectorEffect="non-scaling-stroke"
        />
      )}
    </svg>
  );
}

export function CanvasArea() {
  const doc = useAppStore((s) => s.doc);
  const render = useAppStore((s) => s.render);
  const zoom = useAppStore((s) => s.zoom);
  const panX = useAppStore((s) => s.panX);
  const panY = useAppStore((s) => s.panY);
  const tool = useAppStore((s) => s.tool);
  const shapeFilled = useAppStore((s) => s.shapeFilled);
  const spaceDown = useAppStore((s) => s.spaceDown);
  const pendingFit = useAppStore((s) => s.pendingFit);
  const wallpaper = useAppStore((s) => s.settings["wallpaper.path"]) || "";
  const view = useAppStore((s) => s.view);
  const moveSelOn = useAppStore((s) => s.moveSel);
  const [wallpaperUrl, setWallpaperUrl] = useState<string | null>(null);
  const viewportRef = useRef<HTMLDivElement>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const { zoomAt } = useCanvasInteractions(viewportRef);

  const zoomFromCenter = (delta: number) => {
    const el = viewportRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    zoomAt(rect.left + rect.width / 2, rect.top + rect.height / 2, delta);
  };

  useEffect(() => {
    if (!wallpaper) {
      setWallpaperUrl(null);
      return;
    }
    wallpaperToUrl(wallpaper).then(setWallpaperUrl).catch((e) => {
      setWallpaperUrl(null);
      useAppStore.getState().showToast(`壁纸加载失败: ${String(e)}`, "warn");
    });
  }, [wallpaper]);

  const fitCanvas = useCallback(() => {
    const el = viewportRef.current;
    const d = useAppStore.getState().doc;
    if (!el || !d || d.width === 0) return;
    const rect = el.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) return;
    const fitScale = Math.min((rect.width - 40) / d.width, (rect.height - 40) / d.height);
    let chosen = ZOOM_LEVELS[0];
    for (const z of ZOOM_LEVELS) {
      if (z <= fitScale) chosen = z;
      else break;
    }
    useAppStore.getState().setViewport({ zoom: chosen, panX: 0, panY: 0 });
  }, []);

  useEffect(() => {
    if (!pendingFit || !doc || doc.width === 0) return;
    fitCanvas();
    useAppStore.getState().setPendingFit(false);
  }, [pendingFit, doc, fitCanvas]);

  useEffect(() => {
    window.addEventListener("cloudpxl-fit-canvas", fitCanvas);
    return () => window.removeEventListener("cloudpxl-fit-canvas", fitCanvas);
  }, [fitCanvas]);

  // 二进制 RGBA 裸像素直接写入 <canvas>，零 PNG 解码延迟
  useEffect(() => {
    const cv = canvasRef.current;
    if (!cv) return;
    const ctx = cv.getContext("2d");
    if (!ctx) return;
    if (!render || render.w === 0 || render.h === 0) {
      cv.width = 0;
      cv.height = 0;
      return;
    }
    cv.width = render.w;
    cv.height = render.h;
    const imgData = new ImageData(render.pixels, render.w, render.h);
    ctx.putImageData(imgData, 0, 0);
  }, [render]);

  const toDoc = (e: React.PointerEvent) => {
    const cv = canvasRef.current!;
    const rect = cv.getBoundingClientRect();
    const rawX = Math.floor((e.clientX - rect.left) / zoom);
    const rawY = Math.floor((e.clientY - rect.top) / zoom);
    const curDoc = useAppStore.getState().doc;
    const docW = curDoc && curDoc.width > 0 ? curDoc.width : cv.width;
    const docH = curDoc && curDoc.height > 0 ? curDoc.height : cv.height;
    const maxX = Math.max(0, docW - 1);
    const maxY = Math.max(0, docH - 1);
    return {
      x: Math.max(0, Math.min(maxX, rawX)),
      y: Math.max(0, Math.min(maxY, rawY)),
    };
  };

  const drawing = useRef(false);
  const lastStrokePt = useRef<{ x: number; y: number } | null>(null);
  const altRadiusDrag = useRef<{ startX: number; base: number } | null>(null);
  const rectDrag = useRef<{ x0: number; y0: number; moved: boolean } | null>(null);
  const shapeDrag = useRef<{ kind: ShapeKind; x0: number; y0: number } | null>(null);
  const floatDrag = useRef<{ startX: number; startY: number; baseDx: number; baseDy: number } | null>(null);
  const lassoDrag = useRef<{ active: boolean; dragged: boolean }>({ active: false, dragged: false });
  const stampRaf = useRef<number | null>(null);
  const pendingStamp = useRef<{ x: number; y: number } | null>(null);
  const [marquee, setMarquee] = useState<{ x0: number; y0: number; x1: number; y1: number } | null>(
    null,
  );
  const [shapePreview, setShapePreview] = useState<{
    kind: ShapeKind;
    x0: number;
    y0: number;
    x1: number;
    y1: number;
  } | null>(null);
  const [lassoPts, setLassoPts] = useState<[number, number][]>([]);
  const lassoPtsRef = useRef<[number, number][]>([]);
  lassoPtsRef.current = lassoPts;

  useEffect(() => {
    setLassoPts([]);
    setShapePreview(null);
    shapeDrag.current = null;
    lassoDrag.current = { active: false, dragged: false };
    lastStrokePt.current = null;
  }, [tool, doc?.activeLayer, doc?.width, doc?.height]);

  const activeLayerDrawable = (): boolean => {
    const s = useAppStore.getState();
    const layer = s.doc?.layers[s.doc.activeLayer];
    if (!layer) return false;
    if (!layer.visible || layer.opacity === 0) {
      s.showToast(tr("msg.hiddenLayer"), "warn");
      return false;
    }
    return true;
  };

  const onPointerDown = (e: React.PointerEvent) => {
    const s = useAppStore.getState();
    if (s.spaceDown || e.button !== 0 || !doc || doc.width === 0) return;
    if (e.altKey) {
      altRadiusDrag.current = { startX: e.clientX, base: s.radius };
      try { (e.target as HTMLElement).setPointerCapture(e.pointerId); } catch { /* 忽略 */ }
      e.preventDefault();
      return;
    }
    const { x, y } = toDoc(e);
    if ((s.moveSel || s.doc?.floating) && s.doc?.selection) {
      floatDrag.current = {
        startX: x,
        startY: y,
        baseDx: s.doc.selection.dx ?? 0,
        baseDy: s.doc.selection.dy ?? 0,
      };
      try { (e.target as HTMLElement).setPointerCapture(e.pointerId); } catch { /* 忽略 */ }
      return;
    }
    if (s.tool === "fill") {
      if (!activeLayerDrawable()) return;
      void fillAt(x, y, s.fgColor).then(scheduleRefresh);
    } else if (s.tool === "picker") {
      void pickColor(x, y).then((c) => {
        if (c) void setFgColorPref(c);
      });
    } else if (s.tool === "wand") {
      void selectWand(x, y, s.wandTolerance);
    } else if (s.tool === "select") {
      rectDrag.current = { x0: x, y0: y, moved: false };
      setMarquee({ x0: x, y0: y, x1: x, y1: y });
      try { (e.target as HTMLElement).setPointerCapture(e.pointerId); } catch { /* 忽略 */ }
    } else if (s.tool === "lasso") {
      lassoDrag.current = { active: true, dragged: false };
      setLassoPts((pts) => {
        const last = pts[pts.length - 1];
        if (last && last[0] === x && last[1] === y) return pts;
        return [...pts, [x, y]];
      });
      try { (e.target as HTMLElement).setPointerCapture(e.pointerId); } catch { /* 忽略 */ }
    } else if (s.tool === "line" || s.tool === "rect" || s.tool === "ellipse") {
      if (!activeLayerDrawable()) return;
      shapeDrag.current = { kind: s.tool, x0: x, y0: y };
      setShapePreview({ kind: s.tool, x0: x, y0: y, x1: x, y1: y });
      try { (e.target as HTMLElement).setPointerCapture(e.pointerId); } catch { /* 忽略 */ }
    } else if (s.tool === "brush" || s.tool === "eraser") {
      if (!activeLayerDrawable()) return;
      const r = s.radius;
      const isErase = s.tool === "eraser";
      // Shift+点击：从上一落笔点直连直线
      if (e.shiftKey && lastStrokePt.current) {
        const prev = lastStrokePt.current;
        lastStrokePt.current = { x, y };
        void strokeBegin()
          .then(() => strokeStamp(prev.x, prev.y, r, s.fgColor, isErase))
          .then(() => strokeStamp(x, y, r, s.fgColor, isErase))
          .then(() => strokeEnd())
          .then(scheduleRefresh);
        return;
      }
      drawing.current = true;
      pendingStamp.current = null;
      lastStrokePt.current = { x, y };
      void strokeBegin()
        .then(() => strokeStamp(x, y, r, s.fgColor, isErase))
        .then(scheduleRefresh);
      try { (e.target as HTMLElement).setPointerCapture(e.pointerId); } catch { /* 忽略 */ }
    }
  };

  const queueStamp = (x: number, y: number) => {
    pendingStamp.current = { x, y };
    if (stampRaf.current != null) return;
    stampRaf.current = window.requestAnimationFrame(() => {
      stampRaf.current = null;
      const p = pendingStamp.current;
      pendingStamp.current = null;
      if (!p) return;
      const st = useAppStore.getState();
      void strokeStamp(p.x, p.y, st.radius, st.fgColor, st.tool === "eraser").then(scheduleRefresh);
    });
  };

  const onPointerMove = (e: React.PointerEvent) => {
    const s = useAppStore.getState();
    const pos = toDoc(e);
    s.setMousePos(pos);
    if (altRadiusDrag.current) {
      const d = altRadiusDrag.current;
      const delta = d.startX - e.clientX;
      const step = Math.trunc((delta + (delta < 0 ? 3 : 0)) / 4);
      const r = Math.max(0, Math.min(32, step + d.base));
      void setCurrentRadius(r);
      return;
    }
    if (floatDrag.current) {
      const fd = floatDrag.current;
      const dx = fd.baseDx + (pos.x - fd.startX);
      const dy = fd.baseDy + (pos.y - fd.startY);
      void selectionFloatMove(dx, dy);
      return;
    }
    if (shapeDrag.current) {
      const sd = shapeDrag.current;
      const { x1, y1 } = constrainShapeEnd(sd.kind, sd.x0, sd.y0, pos.x, pos.y, e.shiftKey);
      setShapePreview({ kind: sd.kind, x0: sd.x0, y0: sd.y0, x1, y1 });
      return;
    }
    if (rectDrag.current) {
      if (pos.x !== rectDrag.current.x0 || pos.y !== rectDrag.current.y0) {
        rectDrag.current.moved = true;
      }
      setMarquee({ x0: rectDrag.current.x0, y0: rectDrag.current.y0, x1: pos.x, y1: pos.y });
      return;
    }
    if (lassoDrag.current.active) {
      setLassoPts((pts) => {
        const last = pts[pts.length - 1];
        if (last && last[0] === pos.x && last[1] === pos.y) return pts;
        if (pts.length >= 2) lassoDrag.current.dragged = true;
        return [...pts, [pos.x, pos.y]];
      });
      return;
    }
    if (!drawing.current) return;
    lastStrokePt.current = pos;
    queueStamp(pos.x, pos.y);
  };

  const onPointerLeave = () => {
    useAppStore.getState().setMousePos(null);
  };

  const onPointerUp = (e: React.PointerEvent) => {
    if (altRadiusDrag.current) {
      altRadiusDrag.current = null;
      try { (e.target as HTMLElement).releasePointerCapture(e.pointerId); } catch { /* 忽略 */ }
      return;
    }
    if (floatDrag.current) {
      floatDrag.current = null;
      try { (e.target as HTMLElement).releasePointerCapture(e.pointerId); } catch { /* 忽略 */ }
      return;
    }
    if (shapeDrag.current) {
      const sd = shapeDrag.current;
      shapeDrag.current = null;
      setShapePreview(null);
      try { (e.target as HTMLElement).releasePointerCapture(e.pointerId); } catch { /* 忽略 */ }
      const pos = toDoc(e);
      const { x1, y1 } = constrainShapeEnd(sd.kind, sd.x0, sd.y0, pos.x, pos.y, e.shiftKey);
      const filled = sd.kind !== "line" && useAppStore.getState().shapeFilled;
      void shapeCommit(sd.kind, sd.x0, sd.y0, x1, y1, filled).then(scheduleRefresh);
      return;
    }
    if (rectDrag.current) {
      const d = rectDrag.current;
      rectDrag.current = null;
      setMarquee(null);
      try { (e.target as HTMLElement).releasePointerCapture(e.pointerId); } catch { /* 忽略 */ }
      const { x, y } = toDoc(e);
      if (!d.moved && d.x0 === x && d.y0 === y && useAppStore.getState().doc?.selection) {
        void selectionClear();
      } else {
        void selectRect(d.x0, d.y0, x, y);
      }
      return;
    }
    if (lassoDrag.current.active) {
      const wasDragged = lassoDrag.current.dragged;
      lassoDrag.current = { active: false, dragged: false };
      try { (e.target as HTMLElement).releasePointerCapture(e.pointerId); } catch { /* 忽略 */ }
      if (wasDragged && lassoPtsRef.current.length > 2) {
        void selectLasso(lassoPtsRef.current);
        setLassoPts([]);
      }
      return;
    }
    if (!drawing.current) return;
    drawing.current = false;
    try { (e.target as HTMLElement).releasePointerCapture(e.pointerId); } catch { /* 忽略 */ }
    if (stampRaf.current != null) {
      window.cancelAnimationFrame(stampRaf.current);
      stampRaf.current = null;
    }
    pendingStamp.current = null;
    const up = toDoc(e);
    lastStrokePt.current = up;
    const st = useAppStore.getState();
    void strokeStamp(up.x, up.y, st.radius, st.fgColor, st.tool === "eraser")
      .then(() => strokeEnd())
      .then(scheduleRefresh);
  };

  const commitLasso = useCallback(() => {
    const pts = lassoPtsRef.current;
    if (pts.length > 2) void selectLasso(pts);
    setLassoPts([]);
  }, []);

  useEffect(() => {
    const commit = () => commitLasso();
    const cancel = () => {
      lassoDrag.current = { active: false, dragged: false };
      setLassoPts([]);
    };
    window.addEventListener("cloudpxl-lasso-commit", commit);
    window.addEventListener("cloudpxl-lasso-cancel", cancel);
    return () => {
      window.removeEventListener("cloudpxl-lasso-commit", commit);
      window.removeEventListener("cloudpxl-lasso-cancel", cancel);
    };
  }, [commitLasso]);

  const empty = !doc || doc.width === 0;
  const showGrid = zoom >= 8 && view.gridOn && !empty;
  const sel = doc?.selection ?? null;

  const selectionPath = useMemo(() => {
    if (!doc || !sel || doc.width === 0 || doc.height === 0) return "";
    const mask = decodeMaskBase64(sel.mask);
    return buildMaskBoundaryPath(mask, doc.width, doc.height, sel.x, sel.y, sel.w, sel.h);
  }, [doc, sel]);

  const mq = marquee
    ? {
        left: Math.min(marquee.x0, marquee.x1) * zoom,
        top: Math.min(marquee.y0, marquee.y1) * zoom,
        width: (Math.abs(marquee.x1 - marquee.x0) + 1) * zoom,
        height: (Math.abs(marquee.y1 - marquee.y0) + 1) * zoom,
      }
    : null;

  const cursorStyle = spaceDown ? "grab" : moveSelOn ? "move" : "crosshair";

  return (
    <div className="canvas-viewport" ref={viewportRef} style={{ cursor: spaceDown ? "grab" : undefined }}>
      {wallpaperUrl && <img className="canvas-wallpaper" src={wallpaperUrl} alt="" />}
      <div
        className="canvas-stage"
        style={{
          transform: `translate(calc(-50% + ${panX}px), calc(-50% + ${panY}px))`,
        }}
      >
        {empty ? (
          <div className="canvas-empty">{tr("canvas.empty")}</div>
        ) : (
          <div
            className={view.borderOn ? "canvas-frame canvas-bordered" : "canvas-frame"}
            style={{ width: doc.width * zoom, height: doc.height * zoom }}
          >
            <div
              className="canvas-checker"
              style={{
                width: doc.width * zoom,
                height: doc.height * zoom,
                backgroundSize: `${Math.max(4, zoom * 2)}px ${Math.max(4, zoom * 2)}px`,
                opacity: view.checkerOn ? 1 : 0,
              }}
            />
            <canvas
              ref={canvasRef}
              className="canvas-pixels"
              style={{
                width: doc.width * zoom,
                height: doc.height * zoom,
                imageRendering: zoom < 1 ? "auto" : "pixelated",
                cursor: cursorStyle,
              }}
              onPointerDown={onPointerDown}
              onPointerMove={onPointerMove}
              onPointerUp={onPointerUp}
              onPointerLeave={onPointerLeave}
              onDoubleClick={commitLasso}
            />
            {showGrid && (
              <div
                className="canvas-grid"
                style={{
                  width: doc.width * zoom,
                  height: doc.height * zoom,
                  backgroundSize: `${zoom}px ${zoom}px`,
                }}
              />
            )}
            {selectionPath && (
              <svg
                className="selection-svg"
                width={doc.width * zoom}
                height={doc.height * zoom}
                viewBox={`0 0 ${doc.width} ${doc.height}`}
                preserveAspectRatio="none"
              >
                <path
                  d={selectionPath}
                  fill="none"
                  stroke="#ffffff"
                  strokeWidth={1.5}
                  vectorEffect="non-scaling-stroke"
                />
                <path
                  d={selectionPath}
                  fill="none"
                  stroke="#4f8cff"
                  strokeWidth={1.5}
                  strokeDasharray="4 3"
                  vectorEffect="non-scaling-stroke"
                />
              </svg>
            )}
            <BrushCursorOverlay width={doc.width} height={doc.height} zoom={zoom} />
            {shapePreview && (
              <svg
                className="selection-svg"
                width={doc.width * zoom}
                height={doc.height * zoom}
                viewBox={`0 0 ${doc.width} ${doc.height}`}
                preserveAspectRatio="none"
              >
                {shapePreview.kind === "line" && (
                  <line
                    x1={shapePreview.x0 + 0.5}
                    y1={shapePreview.y0 + 0.5}
                    x2={shapePreview.x1 + 0.5}
                    y2={shapePreview.y1 + 0.5}
                    stroke="#4f8cff"
                    strokeWidth={1.5}
                    vectorEffect="non-scaling-stroke"
                  />
                )}
                {shapePreview.kind === "rect" && (
                  <rect
                    x={Math.min(shapePreview.x0, shapePreview.x1)}
                    y={Math.min(shapePreview.y0, shapePreview.y1)}
                    width={Math.abs(shapePreview.x1 - shapePreview.x0) + 1}
                    height={Math.abs(shapePreview.y1 - shapePreview.y0) + 1}
                    fill={shapeFilled ? "rgba(79, 140, 255, 0.25)" : "none"}
                    stroke="#4f8cff"
                    strokeWidth={1.5}
                    vectorEffect="non-scaling-stroke"
                  />
                )}
                {shapePreview.kind === "ellipse" && (
                  <ellipse
                    cx={(shapePreview.x0 + shapePreview.x1 + 1) / 2}
                    cy={(shapePreview.y0 + shapePreview.y1 + 1) / 2}
                    rx={(Math.abs(shapePreview.x1 - shapePreview.x0) + 1) / 2}
                    ry={(Math.abs(shapePreview.y1 - shapePreview.y0) + 1) / 2}
                    fill={shapeFilled ? "rgba(79, 140, 255, 0.25)" : "none"}
                    stroke="#4f8cff"
                    strokeWidth={1.5}
                    vectorEffect="non-scaling-stroke"
                  />
                )}
              </svg>
            )}
            {mq && <div className="selection-box marquee" style={mq} />}
            {lassoPts.length > 0 && (
              <svg
                className="lasso-overlay"
                width={doc.width * zoom}
                height={doc.height * zoom}
              >
                <polygon
                  points={lassoPts.map(([x, y]) => `${x * zoom + zoom / 2},${y * zoom + zoom / 2}`).join(" ")}
                  fill="rgba(79, 140, 255, 0.1)"
                  stroke="#4f8cff"
                  strokeDasharray="4 3"
                />
                {lassoPts.map(([x, y], i) => (
                  <circle key={i} cx={x * zoom + zoom / 2} cy={y * zoom + zoom / 2} r={2} fill="#4f8cff" />
                ))}
              </svg>
            )}
          </div>
        )}
      </div>
      {!empty && (lassoPts.length > 0 || moveSelOn || doc?.floating) && (
        <div className="canvas-banner-hint">
          {lassoPts.length > 0 ? tr("canvas.lassoHint") : tr("canvas.moveHint")}
        </div>
      )}
      {!empty && (
        <div className="zoom-controls">
          <button onClick={() => zoomFromCenter(-1)}>−</button>
          <span>
            {zoom < 1 ? `${Math.round(zoom * 100)}%` : `${zoom}x`} ({MIN_ZOOM}–{MAX_ZOOM})
          </span>
          <button onClick={() => zoomFromCenter(1)}>+</button>
        </div>
      )}
    </div>
  );
}
