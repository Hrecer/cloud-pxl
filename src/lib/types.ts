export interface DocumentState {
  width: number;
  height: number;
  layers: LayerInfo[];
  activeLayer: number;
  tool: string;
  dirty: boolean;
  zoom: number;
  selection: SelectionInfo | null;
  canUndo?: boolean;
  canRedo?: boolean;
  recoloring?: boolean;
  floating?: boolean;
}

export interface SelectionInfo {
  x: number;
  y: number;
  w: number;
  h: number;
  mask: string;
  dx?: number;
  dy?: number;
}

export interface LayerInfo {
  id?: number;
  name: string;
  width: number;
  height: number;
  opacity: number;
  visible: boolean;
  blendMode: number;
}

export type ToastKind = "info" | "success" | "warn" | "error";

export interface ToastMessage {
  id: number;
  text: string;
  kind: ToastKind;
}

export type UnsavedChoice = "save" | "discard" | "cancel";
export type PngSaveChoice = "project" | "flatten" | "cancel";

export interface PaletteSwatch {
  r: number;
  g: number;
  b: number;
}

export type ToolName =
  | "brush"
  | "eraser"
  | "fill"
  | "picker"
  | "line"
  | "rect"
  | "ellipse"
  | "select"
  | "wand"
  | "lasso";

export type ShapeKind = "line" | "rect" | "ellipse";

/// 只有画笔、橡皮与几何工具使用半径槽；其余工具不使用半径。
export type RadiusSlot = "brush" | "eraser";
