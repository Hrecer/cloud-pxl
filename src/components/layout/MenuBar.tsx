import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  FileOutput,
  FilePlus2,
  FolderOpen,
  ImageDown,
  LogOut,
  Redo2,
  Save,
  Scaling,
  Settings,
  SquareDashedMousePointer,
  Undo2,
} from "lucide-react";
import {
  exportPngDialogAction,
  openDocDialog,
  redo,
  saveDocAsDialog,
  saveDocSmart,
  selectionClear,
  undo,
} from "@/lib/api";
import { tr } from "@/lib/i18n";
import { useAppStore } from "@/store/useAppStore";

interface MenuBarProps {
  onHome: () => void;
  onNewCanvas: () => void;
  onOpenCanvasDialog: () => void;
  onOpenSettings: () => void;
}

export function MenuBar({ onHome, onNewCanvas, onOpenCanvasDialog, onOpenSettings }: MenuBarProps) {
  const view = useAppStore((s) => s.view);
  const doc = useAppStore((s) => s.doc);
  const setViewFlag = useAppStore((s) => s.setViewFlag);

  return (
    <div className="menu-bar">
      <span className="app-title">{tr("app.title")}</span>
      <button title={tr("menu.homeTip")} onClick={onHome}>
        {tr("menu.home")}
      </button>
      <span className="menu-sep" />
      <button title="Ctrl+N" onClick={onNewCanvas}>
        <FilePlus2 size={13} /> {tr("file.new")}
      </button>
      <button title="Ctrl+O" onClick={() => void openDocDialog()}>
        <FolderOpen size={13} /> {tr("file.open")}
      </button>
      <button title="Ctrl+S" onClick={() => void saveDocSmart()}>
        <Save size={13} /> {tr("file.save")}
      </button>
      <button title="Ctrl+Shift+S" onClick={() => void saveDocAsDialog()}>
        <FileOutput size={13} /> {tr("file.saveAs")}
      </button>
      <button onClick={() => void exportPngDialogAction()}>
        <ImageDown size={13} /> {tr("file.exportPng")}
      </button>
      <span className="menu-sep" />
      <button
        title={`${tr("edit.undo")} (Ctrl+Z)`}
        disabled={!doc?.canUndo}
        onClick={() => void undo()}
      >
        <Undo2 size={13} /> {tr("edit.undo")}
      </button>
      <button
        title={`${tr("edit.redo")} (Ctrl+Y)`}
        disabled={!doc?.canRedo}
        onClick={() => void redo()}
      >
        <Redo2 size={13} /> {tr("edit.redo")}
      </button>
      <button title={tr("menu.canvasTip")} onClick={onOpenCanvasDialog}>
        <Scaling size={13} /> {tr("menu.canvas")}
      </button>
      {doc?.selection && (
        <button
          title={`${tr("edit.deselect")} (Esc)`}
          onClick={() => void selectionClear()}
        >
          <SquareDashedMousePointer size={13} /> {tr("edit.deselect")}
        </button>
      )}
      <span className="menu-sep" />
      <button
        title={tr("view.zoomfit")}
        onClick={() => window.dispatchEvent(new CustomEvent("cloudpxl-fit-canvas"))}
      >
        {tr("view.zoomfit")}
      </button>
      <button
        title={tr("view.grid")}
        className={view.gridOn ? "toggle-on" : ""}
        onClick={() => setViewFlag("gridOn", !view.gridOn)}
      >
        {tr("view.gridShort")}
      </button>
      <button
        title={tr("view.checker")}
        className={view.checkerOn ? "toggle-on" : ""}
        onClick={() => setViewFlag("checkerOn", !view.checkerOn)}
      >
        {tr("view.checkerShort")}
      </button>
      <button
        title={tr("view.border")}
        className={view.borderOn ? "toggle-on" : ""}
        onClick={() => setViewFlag("borderOn", !view.borderOn)}
      >
        {tr("view.borderShort")}
      </button>
      <span className="spacer" />
      <button title={tr("menu.settingsTip")} onClick={onOpenSettings}>
        <Settings size={13} /> {tr("settings.title")}
      </button>
      <button title={tr("file.exit")} onClick={() => getCurrentWindow().close().catch(() => {})}>
        <LogOut size={13} /> {tr("file.exit")}
      </button>
    </div>
  );
}
