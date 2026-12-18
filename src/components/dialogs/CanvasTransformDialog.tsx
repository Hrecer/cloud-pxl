import { useEffect, useState } from "react";
import { FlipHorizontal2, FlipVertical2, RotateCcw, RotateCw, Crop } from "lucide-react";
import { canvasCropSelection, canvasResize, canvasTransform } from "@/lib/api";
import { tr } from "@/lib/i18n";
import { useAppStore } from "@/store/useAppStore";

const MAX_DIM = 4096;

const parseDim = (text: string, fallback: number) => {
  const n = Number.parseInt(text, 10);
  return Number.isFinite(n) ? Math.max(1, Math.min(MAX_DIM, n)) : fallback;
};

export function CanvasTransformDialog({ onClose }: { onClose: () => void }) {
  const doc = useAppStore((s) => s.doc);
  const [wText, setWText] = useState(() => String(doc?.width ?? 16));
  const [hText, setHText] = useState(() => String(doc?.height ?? 16));
  const [anchorX, setAnchorX] = useState(0);
  const [anchorY, setAnchorY] = useState(0);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);

  if (!doc) return null;
  const w = parseDim(wText, doc.width);
  const h = parseDim(hText, doc.height);

  const applyResize = async () => {
    await canvasResize(w, h, anchorX, anchorY);
    onClose();
  };

  const applyCrop = async () => {
    await canvasCropSelection();
    onClose();
  };

  const applyTransform = async (
    op: "flip_h" | "flip_v" | "rotate_cw" | "rotate_ccw" | "rotate_180",
  ) => {
    await canvasTransform(op);
    onClose();
  };

  return (
    <div
      className="dialog-overlay"
      onPointerDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="dialog" role="dialog" aria-modal="true">
        <div className="dialog-title">{tr("canvasDlg.title")}</div>
        <div className="settings-section">{tr("canvasDlg.resize")}</div>
        <div className="size-grid">
          <label className="dim-field">
            <span>{tr("home.width")}</span>
            <input
              className="dim-input"
              type="number"
              min={1}
              max={MAX_DIM}
              value={wText}
              onChange={(e) => setWText(e.target.value)}
              onBlur={() => setWText(String(w))}
            />
          </label>
          <span className="dim-x">×</span>
          <label className="dim-field">
            <span>{tr("home.height")}</span>
            <input
              className="dim-input"
              type="number"
              min={1}
              max={MAX_DIM}
              value={hText}
              onChange={(e) => setHText(e.target.value)}
              onBlur={() => setHText(String(h))}
            />
          </label>
        </div>

        <div className="anchor-wrap">
          <span className="preset-label">{tr("canvasDlg.anchor")}</span>
          <div className="anchor-grid">
            {[-1, 0, 1].map((ay) =>
              [-1, 0, 1].map((ax) => (
                <button
                  key={`${ax},${ay}`}
                  type="button"
                  className={anchorX === ax && anchorY === ay ? "anchor-cell active" : "anchor-cell"}
                  onClick={() => {
                    setAnchorX(ax);
                    setAnchorY(ay);
                  }}
                />
              )),
            )}
          </div>
          <button
            className="settings-btn"
            disabled={w === doc.width && h === doc.height}
            onClick={() => void applyResize()}
          >
            {tr("canvasDlg.applyResize")}
          </button>
        </div>

        <div className="settings-section">{tr("canvasDlg.transform")}</div>
        <div className="transform-grid">
          <button className="settings-btn" onClick={() => void applyTransform("flip_h")}>
            <FlipHorizontal2 size={14} /> {tr("canvasDlg.flipH")}
          </button>
          <button className="settings-btn" onClick={() => void applyTransform("flip_v")}>
            <FlipVertical2 size={14} /> {tr("canvasDlg.flipV")}
          </button>
          <button className="settings-btn" onClick={() => void applyTransform("rotate_cw")}>
            <RotateCw size={14} /> {tr("canvasDlg.rotCW")}
          </button>
          <button className="settings-btn" onClick={() => void applyTransform("rotate_ccw")}>
            <RotateCcw size={14} /> {tr("canvasDlg.rotCCW")}
          </button>
          <button className="settings-btn" onClick={() => void applyTransform("rotate_180")}>
            {tr("canvasDlg.rot180")}
          </button>
          <button
            className="settings-btn"
            disabled={!doc.selection}
            onClick={() => void applyCrop()}
          >
            <Crop size={14} /> {tr("canvasDlg.crop")}
          </button>
        </div>

        <div className="dialog-actions">
          <button onClick={onClose}>{tr("dlg.cancel")}</button>
        </div>
      </div>
    </div>
  );
}
