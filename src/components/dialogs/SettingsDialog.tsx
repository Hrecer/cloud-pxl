import { useEffect, useState } from "react";
import { openWallpaperDialog, settingsSet } from "@/lib/api";
import { setLang, tr, type Lang } from "@/lib/i18n";
import { useAppStore } from "@/store/useAppStore";

/// 设置对话框：
/// 工作区[锁定/壁纸导入更换/壁纸移除] + 界面语言 + 确定/取消
export function SettingsDialog({ onClose }: { onClose: () => void }) {
  const settings = useAppStore((s) => s.settings);
  const locked = settings["workspace.locked"] === "true";
  const [lang, setLangUi] = useState<Lang>(((settings.lang as Lang) || "zh"));
  const [lock, setLockUi] = useState(locked);
  const [wall, setWallUi] = useState(settings["wallpaper.path"] || "");
  const [dirtyUi, setDirtyUi] = useState(false);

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

  const mark = () => setDirtyUi(true);

  const pickWall = async () => {
    const p = await openWallpaperDialog();
    if (p) {
      setWallUi(p);
      mark();
    }
  };

  const ok = async () => {
    if (!dirtyUi) {
      onClose();
      return;
    }
    if (lock !== locked) {
      await settingsSet("workspace.locked", lock ? "true" : "false");
    }
    if (wall !== (settings["wallpaper.path"] || "")) {
      await settingsSet("wallpaper.path", wall);
    }
    if (lang !== ((settings.lang as Lang) || "zh")) {
      setLang(lang);
      await settingsSet("lang", lang);
    }
    onClose();
  };

  return (
    <div className="dialog-overlay" onPointerDown={(e) => { if (e.target === e.currentTarget) onClose(); }}>
      <div className="dialog">
        <div className="dialog-title">{tr("settings.title")}</div>
        <div className="settings-body">
          <div className="settings-section">{tr("settings.workspace")}</div>
          <label className="settings-row">
            <input
              type="checkbox"
              checked={lock}
              onChange={(e) => {
                setLockUi(e.target.checked);
                mark();
              }}
            />
            {tr("settings.lock")}
          </label>
          <button
            className="settings-btn"
            onClick={() => {
              pickWall().catch((e) => useAppStore.getState().showToast(String(e), "error"));
            }}
          >
            {tr("settings.importWall")}
          </button>
          {wall && (
            <>
              <div className="settings-wall-path" title={wall}>
                {wall}
              </div>
              <button
                className="settings-btn"
                onClick={() => {
                  setWallUi("");
                  mark();
                }}
              >
                {tr("settings.removeWall")}
              </button>
            </>
          )}
          <div className="settings-section">{tr("settings.langLabel")}</div>
          <div className="settings-row">
            <label>
              <input
                type="radio"
                name="lang"
                checked={lang === "zh"}
                onChange={() => {
                  setLangUi("zh");
                  mark();
                }}
              />
              {tr("lang.zh")}
            </label>
            <label>
              <input
                type="radio"
                name="lang"
                checked={lang === "en"}
                onChange={() => {
                  setLangUi("en");
                  mark();
                }}
              />
              {tr("lang.en")}
            </label>
          </div>
        </div>
        <div className="dialog-actions">
          <button onClick={onClose}>{tr("dlg.cancel")}</button>
          <button className="primary" onClick={() => void ok()}>{tr("dlg.ok")}</button>
        </div>
      </div>
    </div>
  );
}
