import { useCallback, useEffect, useRef, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { FolderOpen, LogOut, Settings, X } from "lucide-react";
import { checkPathsExist, newDoc, openDoc, openFileDialog, settingsSet } from "@/lib/api";
import { forgetRecentFile, loadRecentFiles, loadSettings } from "@/lib/persist";
import { tr } from "@/lib/i18n";
import { clampCanvasDim } from "@/store/useAppStore";

const PRESETS = [16, 32, 64, 128] as const;
const MAX_DIM = 4096;
const PREVIEW_MAX_W = 240;
const PREVIEW_MAX_H = 132;

const PIXEL_MARK: number[][] = [
  [0, 3, 0, 1, 0],
  [3, 1, 1, 0, 1],
  [0, 1, 2, 1, 0],
  [1, 0, 1, 1, 1],
  [0, 1, 0, 3, 0],
];

interface HomeProps {
  onOpenSettings: () => void;
}

const parseDim = (text: string, fallback: number) => {
  const n = Number.parseInt(text, 10);
  return Number.isFinite(n) ? Math.max(1, Math.min(MAX_DIM, n)) : fallback;
};

const fileName = (path: string) => {
  const sep = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return sep >= 0 ? path.slice(sep + 1) : path;
};

const dirName = (path: string) => {
  const sep = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return sep > 0 ? path.slice(0, sep) : "";
};

function PixelMark() {
  return (
    <span className="pixel-mark" aria-hidden>
      {PIXEL_MARK.flat().map((v, i) => (
        <span key={i} className={v === 3 ? "px cool" : v === 2 ? "px warm" : v === 1 ? "px on" : "px"} />
      ))}
    </span>
  );
}

export function Home({ onOpenSettings }: HomeProps) {
  const [wText, setWText] = useState(() => String(clampCanvasDim(loadSettings()["canvas.w"], 16)));
  const [hText, setHText] = useState(() => String(clampCanvasDim(loadSettings()["canvas.h"], 16)));
  const [recent, setRecent] = useState<string[]>(() => loadRecentFiles());
  const [missingSet, setMissingSet] = useState<Set<string>>(() => new Set());
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<"create" | "open" | null>(null);
  const wRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    if (recent.length === 0) return;
    let alive = true;
    void checkPathsExist(recent).then((flags) => {
      if (!alive) return;
      const missing = new Set<string>();
      recent.forEach((p, idx) => {
        if (!flags[idx]) missing.add(p);
      });
      setMissingSet(missing);
    });
    return () => {
      alive = false;
    };
  }, [recent]);

  const cleanMissing = () => {
    let next = recent;
    for (const p of missingSet) {
      next = forgetRecentFile(p);
    }
    setRecent(next);
    setMissingSet(new Set());
  };

  const w = parseDim(wText, 16);
  const h = parseDim(hText, 16);

  const create = useCallback(async () => {
    if (busy) return;
    setBusy("create");
    setError(null);
    try {
      const cw = parseDim(wText, 16);
      const ch = parseDim(hText, 16);
      await Promise.all([
        settingsSet("canvas.w", String(cw)),
        settingsSet("canvas.h", String(ch)),
      ]);
      await newDoc(cw, ch);
    } catch (e) {
      setError(tr("msg.createFail") + String(e));
    } finally {
      setBusy(null);
    }
  }, [busy, wText, hText]);

  const openPath = useCallback(
    async (path: string) => {
      if (busy) return;
      setBusy("open");
      setError(null);
      try {
        await openDoc(path);
      } catch (e) {
        setError(tr("msg.pngImportFail") + String(e));
      } finally {
        setBusy(null);
      }
    },
    [busy],
  );

  const browse = async () => {
    if (busy) return;
    setError(null);
    try {
      const picked = await openFileDialog();
      if (picked) await openPath(picked);
    } catch (e) {
      setError(tr("msg.pngImportFail") + String(e));
    }
  };

  const onDimKey = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Enter") {
      e.preventDefault();
      void create();
    }
  };

  const scale = Math.min(PREVIEW_MAX_W / w, PREVIEW_MAX_H / h);
  const previewW = Math.max(2, Math.round(w * scale));
  const previewH = Math.max(2, Math.round(h * scale));

  return (
    <div className="home-root">
      <header className="home-header">
        <div className="home-brand">
          <PixelMark />
          <div className="home-brand-text">
            <span className="home-brand-name">{tr("app.title")}</span>
            <span className="home-brand-sub">CLOUD PXL / PIXEL EDITOR</span>
          </div>
        </div>
        <div className="home-header-actions">
          <button className="ghost-btn" onClick={onOpenSettings} title={tr("menu.settingsTip")}>
            <Settings size={14} /> {tr("settings.title")}
          </button>
          <button
            className="ghost-btn"
            onClick={() => getCurrentWindow().close().catch(() => {})}
            title={tr("file.exit")}
          >
            <LogOut size={14} /> {tr("file.exit")}
          </button>
        </div>
      </header>

      <div className="home-scroll">
        <main className="home-main">
          <section className="home-hero">
            <div className="home-kicker">
              <span className="kicker-blocks" aria-hidden />
              {tr("home.kicker")}
            </div>
            <h1 className="home-headline">{tr("home.headline")}</h1>
            <p className="home-sub">{tr("home.sub")}</p>
          </section>

          {error && (
            <div className="home-error" role="alert">
              <span>{error}</span>
              <button onClick={() => setError(null)} aria-label={tr("dlg.cancel")}>
                <X size={14} />
              </button>
            </div>
          )}

          <div className="home-grid">
            <section className="home-card new-card" aria-labelledby="home-new-title">
              <div className="card-head">
                <span className="card-index">01</span>
                <h2 id="home-new-title" className="card-title">
                  {tr("home.newTitle")}
                </h2>
              </div>

              <div className="size-grid">
                <label className="dim-field">
                  <span>{tr("home.width")}</span>
                  <input
                    ref={wRef}
                    className="dim-input"
                    type="number"
                    min={1}
                    max={MAX_DIM}
                    inputMode="numeric"
                    value={wText}
                    onChange={(e) => setWText(e.target.value)}
                    onBlur={() => setWText(String(w))}
                    onKeyDown={onDimKey}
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
                    inputMode="numeric"
                    value={hText}
                    onChange={(e) => setHText(e.target.value)}
                    onBlur={() => setHText(String(h))}
                    onKeyDown={onDimKey}
                  />
                </label>
              </div>

              <div className="preset-row" role="group" aria-label={tr("home.presets")}>
                <span className="preset-label">{tr("home.presets")}</span>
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

              <div className="preview-row">
                <div className="preview-stage">
                  <div
                    className="preview-canvas"
                    style={{ width: previewW, height: previewH }}
                    aria-hidden
                  />
                </div>
                <div className="preview-meta">
                  <span className="preview-size">
                    {w} × {h}
                  </span>
                  <span className="preview-unit">{tr("home.pixelUnit")}</span>
                  <span className="preview-caption">{tr("home.preview")}</span>
                </div>
              </div>

              <button
                className="home-primary"
                onClick={() => void create()}
                disabled={busy !== null}
              >
                {busy === "create" ? (
                  tr("home.creating")
                ) : (
                  <>
                    {tr("home.create")}
                    <span className="primary-arrow" aria-hidden>
                      →
                    </span>
                  </>
                )}
              </button>
            </section>

            <div className="home-side">
              <section className="home-card open-card" aria-labelledby="home-open-title">
                <div className="card-head">
                  <span className="card-index">02</span>
                  <h2 id="home-open-title" className="card-title">
                    {tr("home.openTitle")}
                  </h2>
                </div>
                <button
                  className="home-secondary"
                  onClick={() => void browse()}
                  disabled={busy !== null}
                >
                  <FolderOpen size={16} /> {tr("home.openBtn")}
                </button>
                <p className="home-hint">{tr("home.openHint")}</p>
              </section>

              <section className="home-card recent-card" aria-labelledby="home-recent-title">
                <div className="card-head">
                  <span className="card-index">03</span>
                  <h2 id="home-recent-title" className="card-title">
                    {tr("home.recent")}
                  </h2>
                  {missingSet.size > 0 && (
                    <button className="recent-clean-btn" onClick={cleanMissing}>
                      {tr("home.cleanMissing")}
                    </button>
                  )}
                </div>
                {recent.length === 0 ? (
                  <p className="home-hint recent-empty">{tr("home.recentEmpty")}</p>
                ) : (
                  <ul className="recent-list">
                    {recent.map((path) => {
                      const isMissing = missingSet.has(path);
                      const isProj = path.toLowerCase().endsWith(".cpxl");
                      return (
                        <li className={isMissing ? "recent-row missing" : "recent-row"} key={path}>
                          <button
                            className="recent-item"
                            onClick={() => void openPath(path)}
                            disabled={busy !== null}
                            title={path}
                          >
                            <span className={isProj ? "recent-badge proj" : "recent-badge"}>
                              {isProj ? tr("home.typeProj") : tr("home.typePng")}
                            </span>
                            <span className="recent-text">
                              <span className="recent-name">
                                {fileName(path)}
                                {isMissing && <em className="recent-missing-tag"> · {tr("home.missing")}</em>}
                              </span>
                              <span className="recent-dir">{dirName(path)}</span>
                            </span>
                          </button>
                          <button
                            className="recent-remove"
                            aria-label={tr("home.removeRecent")}
                            title={tr("home.removeRecent")}
                            onClick={() => setRecent(forgetRecentFile(path))}
                          >
                            <X size={12} />
                          </button>
                        </li>
                      );
                    })}
                  </ul>
                )}
              </section>
            </div>
          </div>

          <footer className="home-tips">{tr("home.tips")}</footer>
        </main>
      </div>
    </div>
  );
}
