import { useCallback, useEffect, useRef, useState } from "react";
import { ArrowLeftRight, Check, Pipette, Plus, Trash2 } from "lucide-react";
import {
  paletteAdd,
  paletteExport,
  paletteExtractFromCanvas,
  paletteImport,
  paletteRemove,
  paletteResetDefault,
  paletteSort,
  recolorBegin,
  recolorCancel,
  recolorCommit,
  recolorUpdate,
  setFgColorPref,
} from "@/lib/api";
import { tr } from "@/lib/i18n";
import { useAppStore } from "@/store/useAppStore";
import type { PaletteSwatch } from "@/lib/types";

function unpack(c: number): PaletteSwatch {
  // 0x00BBGGRR
  return { r: c & 0xff, g: (c >> 8) & 0xff, b: (c >> 16) & 0xff };
}

function rgbToHsv(r: number, g: number, b: number): [number, number, number] {
  const rn = r / 255;
  const gn = g / 255;
  const bn = b / 255;
  const max = Math.max(rn, gn, bn);
  const min = Math.min(rn, gn, bn);
  const d = max - min;
  let h = 0;
  if (d > 0) {
    if (max === rn) h = ((gn - bn) / d) % 6;
    else if (max === gn) h = (bn - rn) / d + 2;
    else h = (rn - gn) / d + 4;
    h *= 60;
    if (h < 0) h += 360;
  }
  return [h, max === 0 ? 0 : d / max, max];
}

function hsvToRgb(h: number, s: number, v: number): { r: number; g: number; b: number } {
  const c = v * s;
  const x = c * (1 - Math.abs(((h / 60) % 2) - 1));
  const m = v - c;
  let r = 0;
  let g = 0;
  let b = 0;
  if (h < 60) [r, g, b] = [c, x, 0];
  else if (h < 120) [r, g, b] = [x, c, 0];
  else if (h < 180) [r, g, b] = [0, c, x];
  else if (h < 240) [r, g, b] = [0, x, c];
  else if (h < 300) [r, g, b] = [x, 0, c];
  else [r, g, b] = [c, 0, x];
  return {
    r: Math.round((r + m) * 255),
    g: Math.round((g + m) * 255),
    b: Math.round((b + m) * 255),
  };
}

export function PalettePanel() {
  const setFgColor = useAppStore((s) => s.setFgColor);
  const fgColor = useAppStore((s) => s.fgColor);
  const bgColor = useAppStore((s) => s.bgColor);
  const swapColors = useAppStore((s) => s.swapColors);
  const palette = useAppStore((s) => s.palette);
  const setPalette = useAppStore((s) => s.setPalette);
  const recolor = useAppStore((s) => s.recolor);
  const setRecolor = useAppStore((s) => s.setRecolor);
  const swatches = palette.map(unpack);

  const add = async () => {
    const list = await paletteAdd(fgColor.r, fgColor.g, fgColor.b);
    if (list) setPalette(list);
  };

  const remove = async (i: number) => {
    const list = await paletteRemove(i);
    if (list) setPalette(list);
  };

  // 右键菜单：重着色 / 删除该色块
  const [ctx, setCtx] = useState<{ x: number; y: number; index: number } | null>(null);
  useEffect(() => {
    if (!ctx) return;
    const close = () => setCtx(null);
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        close();
      }
    };
    document.addEventListener("pointerdown", close);
    window.addEventListener("keydown", onKey, true);
    return () => {
      document.removeEventListener("pointerdown", close);
      window.removeEventListener("keydown", onKey, true);
    };
  }, [ctx]);

  const doSort = async () => {
    const sorted = await paletteSort();
    setPalette(sorted);
  };

  const startRecolor = async (index: number) => {
    const s = swatches[index];
    if (!s) return;
    setCtx(null);
    setFgColor({ ...s, a: fgColor.a });
    setRecolor({ index, ...s });
    await recolorBegin(s.r, s.g, s.b);
  };

  const changeRecolor = async (color: { r: number; g: number; b: number }) => {
    const cur = useAppStore.getState().recolor;
    if (!cur) return;
    setRecolor({ ...cur, ...color });
    setFgColor({ ...color, a: useAppStore.getState().fgColor.a });
    await recolorUpdate(color.r, color.g, color.b);
  };

  const endRecolor = useCallback(async () => {
    if (!useAppStore.getState().recolor) return;
    await recolorCommit();
  }, []);

  const cancelRecolor = useCallback(async () => {
    if (!useAppStore.getState().recolor) return;
    await recolorCancel();
  }, []);

  const [hsv, setHsv] = useState<[number, number, number]>(() => rgbToHsv(fgColor.r, fgColor.g, fgColor.b));
  const hsvRef = useRef<[number, number, number]>(hsv);
  const selfDrivenRgb = useRef<string | null>(null);

  useEffect(() => {
    const key = `${fgColor.r},${fgColor.g},${fgColor.b}`;
    if (selfDrivenRgb.current === key) {
      selfDrivenRgb.current = null;
      return;
    }
    const next = rgbToHsv(fgColor.r, fgColor.g, fgColor.b);
    const preservedHue = next[1] === 0 || next[2] === 0 ? hsvRef.current[0] : next[0];
    const merged: [number, number, number] = [preservedHue, next[1], next[2]];
    hsvRef.current = merged;
    setHsv(merged);
  }, [fgColor.r, fgColor.g, fgColor.b]);

  const applyHsv = useCallback(async (h: number, s: number, v: number) => {
    const c = hsvToRgb(h, s, v);
    selfDrivenRgb.current = `${c.r},${c.g},${c.b}`;
    const alpha = useAppStore.getState().fgColor.a;
    await setFgColorPref({ ...c, a: alpha });
    const cur = useAppStore.getState().recolor;
    if (cur) {
      useAppStore.getState().setRecolor({ ...cur, ...c });
      await recolorUpdate(c.r, c.g, c.b);
    }
  }, []);

  const hsvRectRef = useRef<HTMLDivElement>(null);
  const barRef = useRef<HTMLDivElement>(null);
  const dragging = useRef<"rect" | "bar" | null>(null);

  const updateFromRect = useCallback(
    (clientX: number, clientY: number) => {
      const el = hsvRectRef.current;
      if (!el) return;
      const r = el.getBoundingClientRect();
      const s = Math.max(0, Math.min(1, (clientX - r.left) / r.width));
      const v = Math.max(0, Math.min(1, 1 - (clientY - r.top) / r.height));
      const h = hsvRef.current[0];
      const next: [number, number, number] = [h, s, v];
      hsvRef.current = next;
      setHsv(next);
      void applyHsv(h, s, v);
    },
    [applyHsv],
  );

  const updateFromBar = useCallback(
    (clientX: number) => {
      const el = barRef.current;
      if (!el) return;
      const r = el.getBoundingClientRect();
      const h = Math.max(0, Math.min(360, ((clientX - r.left) / r.width) * 360));
      const [, s, v] = hsvRef.current;
      const next: [number, number, number] = [h, s, v];
      hsvRef.current = next;
      setHsv(next);
      void applyHsv(h, s, v);
    },
    [applyHsv],
  );

  useEffect(() => {
    const move = (e: PointerEvent) => {
      if (dragging.current === "rect") updateFromRect(e.clientX, e.clientY);
      else if (dragging.current === "bar") updateFromBar(e.clientX);
    };
    const up = () => {
      dragging.current = null;
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
    return () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
  }, [updateFromRect, updateFromBar]);

  useEffect(() => {
    if (!recolor) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        void cancelRecolor();
      } else if (e.key === "Enter") {
        e.preventDefault();
        e.stopPropagation();
        void endRecolor();
      }
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [recolor, cancelRecolor, endRecolor]);

  return (
    <div className="panel palette-panel">
      <div className="panel-title">
        {tr("panel.palette")} {swatches.length}/90
      </div>
      <div className="hsv-picker">
        <div
          ref={hsvRectRef}
          className="hsv-rect"
          style={{
            background: `linear-gradient(to top, #000, transparent), linear-gradient(to right, #fff, hsl(${Math.round(hsv[0])} 100% 50%))`,
          }}
          title={tr("palette.chooseColor")}
          onPointerDown={(e) => {
            dragging.current = "rect";
            updateFromRect(e.clientX, e.clientY);
          }}
        >
          <span
            className="hsv-cursor"
            style={{ left: `${hsv[1] * 100}%`, top: `${(1 - hsv[2]) * 100}%` }}
          />
        </div>
        <div
          ref={barRef}
          className="hsv-bar"
          title={tr("palette.chooseColor")}
          onPointerDown={(e) => {
            dragging.current = "bar";
            updateFromBar(e.clientX);
          }}
        >
          <span className="hsv-bar-cursor" style={{ left: `${(hsv[0] / 360) * 100}%` }} />
        </div>
        <label className="alpha-row">
          <span>{tr("palette.alpha")}</span>
          <input
            type="range"
            min={0}
            max={255}
            value={fgColor.a}
            onChange={(e) => setFgColor({ ...fgColor, a: Number(e.target.value) })}
          />
          <span className="alpha-val">{fgColor.a}</span>
        </label>
      </div>
      <div className="swatch-grid">
        {swatches.map((s, i) => (
          <button
            key={`${i}-${s.r}-${s.g}-${s.b}`}
            className="swatch"
            title={`${s.r},${s.g},${s.b}`}
            style={{ background: `rgb(${s.r},${s.g},${s.b})` }}
            onClick={() => {
              void setFgColorPref({ ...s, a: fgColor.a });
              if (recolor) void changeRecolor(s);
            }}
            onContextMenu={(e) => {
              e.preventDefault();
              setCtx({ x: e.clientX, y: e.clientY, index: i });
            }}
          />
        ))}
        {swatches.length < 90 && (
          <button
            className="swatch swatch-add"
            title={tr("palette.add")}
            onClick={() => void add()}
          >
            <Plus size={14} />
          </button>
        )}
      </div>
      <div className="palette-actions">
        <button onClick={() => void add()} disabled={palette.length >= 90} title={palette.length >= 90 ? tr("palette.full") : tr("palette.add")}>
          {tr("palette.add")}
        </button>
        <button onClick={() => void paletteExtractFromCanvas()} title={tr("palette.extractTip")}>
          <Pipette size={11} /> {tr("palette.extract")}
        </button>
        <button onClick={() => void paletteImport()} title={tr("palette.importTip")}>
          {tr("palette.import")}
        </button>
        <button onClick={() => void paletteExport()} title={tr("palette.exportTip")}>
          {tr("palette.export")}
        </button>
        <button onClick={() => void doSort()} title={tr("palette.sortTip")}>
          {tr("palette.sort")}
        </button>
        <button onClick={() => void paletteResetDefault()} title={tr("palette.resetDefaultTip")}>
          {tr("palette.resetDefault")}
        </button>
      </div>
      {ctx && (
        <div className="ctx-menu" style={{ left: ctx.x, top: ctx.y }}>
          <button
            className="ctx-item"
            onPointerDown={(e) => e.stopPropagation()}
            onClick={() => void startRecolor(ctx.index)}
          >
            {tr("palette.recolor")}
          </button>
          <button
            className="ctx-item"
            onPointerDown={(e) => e.stopPropagation()}
            onClick={() => {
              setCtx(null);
              void remove(ctx.index);
            }}
          >
            {tr("palette.deleteSwatch")}
          </button>
        </div>
      )}
      {recolor && (
        <div className="recolor-dialog">
          <div className="recolor-title">
            <span>{tr("palette.recolor")} #{recolor.index + 1}</span>
            <input
              type="color"
              value={`#${[recolor.r, recolor.g, recolor.b].map((v) => v.toString(16).padStart(2, "0")).join("")}`}
              onChange={(e) => {
                const v = e.target.value;
                void changeRecolor({
                  r: parseInt(v.slice(1, 3), 16),
                  g: parseInt(v.slice(3, 5), 16),
                  b: parseInt(v.slice(5, 7), 16),
                });
              }}
            />
            <span className="recolor-hint">{recolor.r},{recolor.g},{recolor.b}</span>
          </div>
          <div className="recolor-actions">
            <button className="recolor-btn" onClick={() => void cancelRecolor()}>
              {tr("dlg.cancel")}
            </button>
            <button className="recolor-btn primary" onClick={() => void endRecolor()}>
              <Check size={12} /> {tr("dlg.apply")}
            </button>
          </div>
        </div>
      )}
      <div className="current-color">
        <label className="current-color-picker" title={tr("tool.fgColor")}>
          <span
            className="color-box"
            style={{
              background: `rgba(${fgColor.r},${fgColor.g},${fgColor.b},${fgColor.a / 255})`,
            }}
          />
          <input
            type="color"
            aria-label={tr("palette.chooseColor")}
            value={`#${[fgColor.r, fgColor.g, fgColor.b].map((v) => v.toString(16).padStart(2, "0")).join("")}`}
            onChange={(e) => {
              const v = e.target.value;
              const rgb = {
                r: parseInt(v.slice(1, 3), 16),
                g: parseInt(v.slice(3, 5), 16),
                b: parseInt(v.slice(5, 7), 16),
              };
              void setFgColorPref({ ...rgb, a: fgColor.a });
              if (recolor) void changeRecolor(rgb);
            }}
          />
        </label>
        <button
          className="icon-btn"
          title={tr("tool.swapColor")}
          onClick={() => {
            swapColors();
            void setFgColorPref(useAppStore.getState().fgColor);
          }}
        >
          <ArrowLeftRight size={12} />
        </button>
        <span
          className="color-box bg-swatch-preview"
          title={tr("tool.bgColor")}
          style={{
            background: `rgba(${bgColor.r},${bgColor.g},${bgColor.b},${bgColor.a / 255})`,
          }}
        />
        <span className="hex-readout">
          #{hex(fgColor.r)}{hex(fgColor.g)}{hex(fgColor.b)}
        </span>
        <button
          className="icon-btn palette-clear"
          title={tr("palette.removeLast")}
          onClick={() => swatches.length > 0 && void remove(swatches.length - 1)}
          disabled={swatches.length === 0}
        >
          <Trash2 size={12} />
        </button>
      </div>
    </div>
  );
}

function hex(n: number): string {
  return n.toString(16).toUpperCase().padStart(2, "0");
}
