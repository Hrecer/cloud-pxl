import { create } from "zustand";
import type {
  DocumentState,
  LayerInfo,
  PngSaveChoice,
  RadiusSlot,
  ToastKind,
  ToastMessage,
  ToolName,
  UnsavedChoice,
} from "@/lib/types";

const DEFAULT_RADII: Record<RadiusSlot, number> = {
  brush: 0,
  eraser: 0,
};

export interface RenderData {
  w: number;
  h: number;
  pixels: Uint8ClampedArray<ArrayBuffer>;
}

export interface RecolorUiState {
  index: number;
  r: number;
  g: number;
  b: number;
}

export interface UnsavedPromptState {
  message: string;
  resolve: (choice: UnsavedChoice) => void;
}

export interface PngSavePromptState {
  fileName: string;
  resolve: (choice: PngSaveChoice) => void;
}

interface AppState {
  doc: DocumentState | null;
  /// 影子顺序：doc.layers[i] 当前对应 Rust 图层数组的哪个索引。
  /// 仅在前置重排尚未 sync 时非 identity；sync 成功后随 setDoc 复位。
  layerOrder: number[];
  render: RenderData | null;
  /// current file path (set on open/save, cleared on new) — for the title bar
  filePath: string | null;
  tool: ToolName;
  fgColor: { r: number; g: number; b: number; a: number };
  bgColor: { r: number; g: number; b: number; a: number };
  mirrorX: boolean;
  mirrorY: boolean;
  shapeFilled: boolean;
  spaceDown: boolean;
  zoom: number;
  panX: number;
  panY: number;
  /// brush/eraser 各自的半径槽 (brush.radius.0 / .1, default 0 = 1px)
  radiusMap: Record<RadiusSlot, number>;
  /// current radius ([ / ] only updates this; switching tools loads from slot)
  radius: number;
  /// 魔棒容差（0-255，四通道差值阈值）
  wandTolerance: number;
  /// persisted preferences (localStorage)
  settings: Record<string, string>;
  /// palette swatches (packed 0x00BBGGRR); empty array means user cleared all
  palette: number[];
  paletteInitialized: boolean;
  leftPanelWidth: number;
  rightPanelWidth: number;
  view: ViewFlags;
  /// Ctrl+T 移动选区 / 粘贴浮动选区模式
  moveSel: boolean;
  /// 鼠标在画布上的文档坐标（状态栏 X/Y 显示）
  mousePos: { x: number; y: number } | null;
  /// 新建/打开文档后首次渲染触发自适应画布缩放
  pendingFit: boolean;
  /// 正在进行重着色的颜色弹窗状态
  recolor: RecolorUiState | null;
  /// 模态框状态（设置 / 未保存确认 / PNG 覆写提示 / 新建画布 / 画布变换）
  settingsOpen: boolean;
  newCanvasOpen: boolean;
  canvasDialogOpen: boolean;
  unsavedPrompt: UnsavedPromptState | null;
  pngSavePrompt: PngSavePromptState | null;
  /// 轻量提示条
  toast: ToastMessage | null;
  setViewFlag: (key: keyof ViewFlags, value: boolean) => void;
  setMoveSel: (v: boolean) => void;
  setMousePos: (p: { x: number; y: number } | null) => void;
  setPendingFit: (v: boolean) => void;
  resetViewportForDoc: () => void;
  setRecolor: (r: RecolorUiState | null) => void;
  setSettingsOpen: (v: boolean) => void;
  setNewCanvasOpen: (v: boolean) => void;
  setCanvasDialogOpen: (v: boolean) => void;
  setUnsavedPrompt: (p: UnsavedPromptState | null) => void;
  setPngSavePrompt: (p: PngSavePromptState | null) => void;
  showToast: (text: string, kind?: ToastKind) => void;
  clearToast: () => void;
  setRadiusSlot: (tool: RadiusSlot, radius: number) => void;
  setRadiusMap: (radiusMap: Record<RadiusSlot, number>) => void;
  setRadius: (radius: number) => void;
  setWandTolerance: (v: number) => void;
  setPalette: (p: number[]) => void;
  setSettings: (s: Record<string, string>) => void;
  setPanelWidths: (left: number, right: number) => void;
  setDoc: (doc: DocumentState | null) => void;
  patchLayer: (index: number, patch: Partial<LayerInfo>) => void;
  reorderLayer: (from: number, to: number) => void;
  setActiveLayer: (index: number) => void;
  setRender: (r: RenderData | null) => void;
  setFilePath: (p: string | null) => void;
  setTool: (tool: ToolName) => void;
  setFgColor: (c: { r: number; g: number; b: number; a: number }) => void;
  setBgColor: (c: { r: number; g: number; b: number; a: number }) => void;
  swapColors: () => void;
  setMirrorX: (v: boolean) => void;
  setMirrorY: (v: boolean) => void;
  setShapeFilled: (v: boolean) => void;
  setSpaceDown: (v: boolean) => void;
  setViewport: (v: { zoom?: number; panX?: number; panY?: number }) => void;
}

export const ZOOM_LEVELS: number[] = [
  0.125,
  0.25,
  0.5,
  ...Array.from({ length: 64 }, (_, i) => i + 1),
];
export const MIN_ZOOM = 0.125;
export const MAX_ZOOM = 64;
export const DEFAULT_LEFT_PANEL_WIDTH = 200;
export const DEFAULT_RIGHT_PANEL_WIDTH = 260;
export const ALL_TOOLS: ToolName[] = [
  "brush",
  "eraser",
  "fill",
  "picker",
  "line",
  "rect",
  "ellipse",
  "select",
  "wand",
  "lasso",
];

export function stepZoomLevel(current: number, deltaSteps: number): number {
  let bestIdx = 0;
  let bestDiff = Infinity;
  for (let i = 0; i < ZOOM_LEVELS.length; i++) {
    const d = Math.abs(ZOOM_LEVELS[i] - current);
    if (d < bestDiff) {
      bestDiff = d;
      bestIdx = i;
    }
  }
  const nextIdx = Math.max(0, Math.min(ZOOM_LEVELS.length - 1, bestIdx + deltaSteps));
  return ZOOM_LEVELS[nextIdx];
}

/// 视图开关（F3/F4/边框，默认棋盘格+边框开、网格关；不持久化）
export interface ViewFlags {
  gridOn: boolean;
  checkerOn: boolean;
  borderOn: boolean;
}

export const clampCanvasDim = (raw: string | undefined, fallback: number) => {
  const n = Number.parseInt(raw ?? "", 10);
  return Number.isFinite(n) ? Math.max(1, Math.min(4096, n)) : fallback;
};

const identityOrder = (n: number) => Array.from({ length: n }, (_, i) => i);
let nextToastId = 1;
let toastTimer: number | null = null;

export const useAppStore = create<AppState>((set) => ({
  doc: null,
  layerOrder: [],
  render: null,
  filePath: null,
  tool: "brush",
  fgColor: { r: 0, g: 0, b: 0, a: 255 },
  bgColor: { r: 255, g: 255, b: 255, a: 255 },
  mirrorX: false,
  mirrorY: false,
  shapeFilled: false,
  spaceDown: false,
  zoom: 8,
  panX: 0,
  panY: 0,
  radiusMap: { ...DEFAULT_RADII },
  radius: 0,
  wandTolerance: 0,
  settings: {},
  palette: [],
  paletteInitialized: false,
  leftPanelWidth: DEFAULT_LEFT_PANEL_WIDTH,
  rightPanelWidth: DEFAULT_RIGHT_PANEL_WIDTH,
  view: { gridOn: false, checkerOn: true, borderOn: true },
  moveSel: false,
  mousePos: null,
  pendingFit: false,
  recolor: null,
  settingsOpen: false,
  newCanvasOpen: false,
  canvasDialogOpen: false,
  unsavedPrompt: null,
  pngSavePrompt: null,
  toast: null,
  setViewFlag: (key, value) =>
    set((s) => ({ view: { ...s.view, [key]: value } })),
  setMoveSel: (moveSel) => set({ moveSel }),
  setMousePos: (mousePos) => set({ mousePos }),
  setPendingFit: (pendingFit) => set({ pendingFit }),
  resetViewportForDoc: () =>
    set({ panX: 0, panY: 0, moveSel: false, mousePos: null, recolor: null, spaceDown: false }),
  setRecolor: (recolor) => set({ recolor }),
  setSettingsOpen: (settingsOpen) => set({ settingsOpen }),
  setNewCanvasOpen: (newCanvasOpen) => set({ newCanvasOpen }),
  setCanvasDialogOpen: (canvasDialogOpen) => set({ canvasDialogOpen }),
  setUnsavedPrompt: (unsavedPrompt) => set({ unsavedPrompt }),
  setPngSavePrompt: (pngSavePrompt) => set({ pngSavePrompt }),
  showToast: (text, kind = "info") => {
    const id = nextToastId++;
    if (toastTimer !== null && typeof window !== "undefined") {
      window.clearTimeout(toastTimer);
    }
    set({ toast: { id, text, kind } });
    if (typeof window !== "undefined") {
      toastTimer = window.setTimeout(() => {
        set((s) => (s.toast?.id === id ? { toast: null } : s));
        toastTimer = null;
      }, 2800);
    }
  },
  clearToast: () => set({ toast: null }),
  setDoc: (doc) => set({ doc, layerOrder: identityOrder(doc?.layers.length ?? 0) }),
  patchLayer: (index, patch) =>
    set((s) => {
      if (!s.doc) return s;
      const layers = s.doc.layers.slice();
      layers[index] = { ...layers[index], ...patch };
      return { doc: { ...s.doc, layers } };
    }),
  reorderLayer: (from, to) =>
    set((s) => {
      if (!s.doc || from === to || from < 0 || to < 0 || from >= s.doc.layers.length || to >= s.doc.layers.length) {
        return s;
      }
      const layers = s.doc.layers.slice();
      const [moved] = layers.splice(from, 1);
      layers.splice(to, 0, moved);
      const order = s.layerOrder.slice();
      const [movedOrder] = order.splice(from, 1);
      order.splice(to, 0, movedOrder);
      return {
        doc: { ...s.doc, layers, activeLayer: to },
        layerOrder: order,
      };
    }),
  setActiveLayer: (index) =>
    set((s) => (s.doc ? { doc: { ...s.doc, activeLayer: index } } : s)),
  setRender: (render) => set({ render }),
  setFilePath: (filePath) => set({ filePath }),
  setTool: (tool) => set({ tool }),
  setFgColor: (fgColor) => set({ fgColor }),
  setBgColor: (bgColor) => set({ bgColor }),
  swapColors: () => set((s) => ({ fgColor: s.bgColor, bgColor: s.fgColor })),
  setMirrorX: (mirrorX) => set({ mirrorX }),
  setMirrorY: (mirrorY) => set({ mirrorY }),
  setShapeFilled: (shapeFilled) => set({ shapeFilled }),
  setSpaceDown: (spaceDown) => set({ spaceDown }),
  setViewport: (v) =>
    set((s) => ({
      zoom: v.zoom ?? s.zoom,
      panX: v.panX ?? s.panX,
      panY: v.panY ?? s.panY,
    })),
  setRadiusSlot: (tool, radius) =>
    set((s) => ({ radiusMap: { ...s.radiusMap, [tool]: radius } })),
  setRadius: (radius) => set({ radius }),
  setWandTolerance: (wandTolerance) => set({ wandTolerance }),
  setRadiusMap: (radiusMap) => set({ radiusMap }),
  setPalette: (palette) => set({ palette, paletteInitialized: true }),
  setSettings: (settings) => set({ settings }),
  setPanelWidths: (leftPanelWidth, rightPanelWidth) =>
    set({ leftPanelWidth, rightPanelWidth }),
}));
