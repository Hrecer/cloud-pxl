import { useEffect } from "react";
import { tr } from "@/lib/i18n";
import { useAppStore } from "@/store/useAppStore";
import { SettingsDialog } from "@/components/dialogs/SettingsDialog";
import { NewCanvasDialog } from "@/components/dialogs/NewCanvasDialog";
import { CanvasTransformDialog } from "@/components/dialogs/CanvasTransformDialog";

export function ModalLayer() {
  const settingsOpen = useAppStore((s) => s.settingsOpen);
  const setSettingsOpen = useAppStore((s) => s.setSettingsOpen);
  const newCanvasOpen = useAppStore((s) => s.newCanvasOpen);
  const setNewCanvasOpen = useAppStore((s) => s.setNewCanvasOpen);
  const canvasDialogOpen = useAppStore((s) => s.canvasDialogOpen);
  const setCanvasDialogOpen = useAppStore((s) => s.setCanvasDialogOpen);
  const unsavedPrompt = useAppStore((s) => s.unsavedPrompt);
  const pngSavePrompt = useAppStore((s) => s.pngSavePrompt);
  const toast = useAppStore((s) => s.toast);
  const clearToast = useAppStore((s) => s.clearToast);

  useEffect(() => {
    if (!unsavedPrompt) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        unsavedPrompt.resolve("cancel");
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [unsavedPrompt]);

  useEffect(() => {
    if (!pngSavePrompt) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        pngSavePrompt.resolve("cancel");
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [pngSavePrompt]);

  return (
    <>
      {settingsOpen && <SettingsDialog onClose={() => setSettingsOpen(false)} />}
      {newCanvasOpen && <NewCanvasDialog onClose={() => setNewCanvasOpen(false)} />}
      {canvasDialogOpen && <CanvasTransformDialog onClose={() => setCanvasDialogOpen(false)} />}
      {unsavedPrompt && (
        <div
          className="dialog-overlay"
          onPointerDown={(e) => {
            if (e.target === e.currentTarget) unsavedPrompt.resolve("cancel");
          }}
        >
          <div className="dialog" role="alertdialog" aria-modal="true">
            <div className="dialog-title">{tr("app.title")}</div>
            <div className="dialog-message">{unsavedPrompt.message}</div>
            <div className="dialog-actions">
              <button onClick={() => unsavedPrompt.resolve("cancel")}>{tr("dlg.cancel")}</button>
              <button className="danger" onClick={() => unsavedPrompt.resolve("discard")}>
                {tr("dlg.discard")}
              </button>
              <button className="primary" onClick={() => unsavedPrompt.resolve("save")}>
                {tr("dlg.save")}
              </button>
            </div>
          </div>
        </div>
      )}
      {pngSavePrompt && (
        <div
          className="dialog-overlay"
          onPointerDown={(e) => {
            if (e.target === e.currentTarget) pngSavePrompt.resolve("cancel");
          }}
        >
          <div className="dialog" role="alertdialog" aria-modal="true">
            <div className="dialog-title">{tr("msg.pngFlattenTitle")}</div>
            <div className="dialog-message">{tr("msg.pngFlattenWarn")}</div>
            <div className="dialog-actions">
              <button onClick={() => pngSavePrompt.resolve("cancel")}>{tr("dlg.cancel")}</button>
              <button onClick={() => pngSavePrompt.resolve("flatten")}>
                {tr("dlg.overwritePng")}
              </button>
              <button className="primary" onClick={() => pngSavePrompt.resolve("project")}>
                {tr("dlg.saveProject")}
              </button>
            </div>
          </div>
        </div>
      )}
      {toast && (
        <div className={`app-toast toast-${toast.kind}`} role="status" onClick={clearToast}>
          {toast.text}
        </div>
      )}
    </>
  );
}
