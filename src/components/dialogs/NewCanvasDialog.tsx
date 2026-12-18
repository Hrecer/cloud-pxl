import { useEffect, useRef, useState } from "react";
import { ensureSavedOrDiscard, newDoc, settingsSet } from "@/lib/api";
import { tr } from "@/lib/i18n";
import { clampCanvasDim } from "@/store/useAppStore";
import { loadSettings } from "@/lib/persist";

const PRESETS = [16, 32, 64, 128, 256] as const;
const MAX_DIM = 4096;

const parseDim = (text: string, fallback: number) => {
  const n = Number.parseInt(text, 10);
  return Number.isFinite(n) ? Math.max(1, Math.min(MAX_DIM, n)) : fallback;
};

export function NewCanvasDialog({ onClose }: { onClose: () => void }) {
  const [wText, setWText] = useState(() => String(clampCanvasDim(loadSettings()["canvas.w"], 16)));
  const [hText, setHText] = useState(() => String(clampCanvasDim(loadSettings()["canvas.h"], 16)));
  const [busy, setBusy] = useState(false);
  const wRef = useRef<HTMLInputElement>(null);

  const w = parseDim(wText, 16);
  const h = parseDim(hText, 16);

  useEffect(() => {
    wRef.current?.focus();
    wRef.current?.select();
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

  const submit = async () => {
    if (busy) return;
    setBusy(true);
    try {
      if (!(await ensureSavedOrDiscard(tr("msg.unsavedNew")))) return;
      await Promise.all([
        settingsSet("canvas.w", String(w)),
        settingsSet("canvas.h", String(h)),
      ]);
      await newDoc(w, h);
      onClose();
    } finally {
      setBusy(false);
    }
  };

  return (
    <div
      className="dialog-overlay"
      onPointerDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="dialog" role="dialog" aria-modal="true">
        <div className="dialog-title">{tr("dlg.newCanvasTitle")}</div>
        <div className="size-grid">
          <label className="dim-field">
            <span>{tr("home.width")}</span>
            <input
              ref={wRef}
              className="dim-input"
              type="number"
              min={1}
              max={MAX_DIM}
              value={wText}
              onChange={(e) => setWText(e.target.value)}
              onBlur={() => setWText(String(w))}
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  void submit();
                }
              }}
            />
          </label>
          <span className="dim-x" aria-hidden>
            ×
          </span>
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
              onKeyDown={(e) => {
                if (e.key === "Enter") {
                  e.preventDefault();
                  void submit();
                }
              }}
            />
          </label>
        </div>
        <div className="preset-row">
          {PRESETS.map((n) => (
            <button
              key={n}
              type="button"
              className={w === n && h === n ? "preset-chip active" : "preset-chip"}
              onClick={() => {
                setWText(String(n));
                setHText(String(n));
              }}
            >
              {n}×{n}
            </button>
          ))}
        </div>
        <div className="dialog-actions">
          <button onClick={onClose}>{tr("dlg.cancel")}</button>
          <button className="primary" disabled={busy} onClick={() => void submit()}>
            {busy ? tr("home.creating") : tr("dlg.create")}
          </button>
        </div>
      </div>
    </div>
  );
}
