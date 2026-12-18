import { invoke } from "@tauri-apps/api/core";
import { confirm as confirmDialog, open, save } from "@tauri-apps/plugin-dialog";
import { useAppStore, type RenderData } from "@/store/useAppStore";
import { tr } from "./i18n";
import type { DocumentState, PngSaveChoice, RadiusSlot, ShapeKind, ToolName, UnsavedChoice } from "./types";
import {
  defaultPalette,
  loadPalette,
  loadSettings,
  paletteAdd as paletteAddLocal,
  paletteFromImportText,
  paletteRemove as paletteRemoveLocal,
  paletteSort as paletteSortLocal,
  paletteToText,
  rememberRecentFile,
  savePalette,
  saveSetting,
} from "./persist";

const OPEN_FILTERS = [
  { name: "Cloud Pxl / PNG", extensions: ["cpxl", "png"] },
  { name: "Cloud Pxl Project", extensions: ["cpxl"] },
  { name: "PNG", extensions: ["png"] },
];
const SAVE_PROJECT_FILTERS = [
  { name: "Cloud Pxl Project", extensions: ["cpxl"] },
  { name: "PNG", extensions: ["png"] },
];
const IMAGE_FILTERS = [{ name: "PNG", extensions: ["png"] }];
const WALLPAPER_FILTERS = [{ name: "Images", extensions: ["png", "jpg", "jpeg", "gif", "bmp", "webp"] }];
const PALETTE_FILTERS = [{ name: "Palette", extensions: ["txt", "pal", "gpl"] }];

function fileBaseName(path: string): string {
  const sep = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return sep >= 0 ? path.slice(sep + 1) : path;
}

function replaceExt(path: string, ext: string): string {
  const name = fileBaseName(path);
  const dot = name.lastIndexOf(".");
  const stem = dot > 0 ? name.slice(0, dot) : name;
  return `${stem}.${ext}`;
}

export async function openFileDialog(): Promise<string | null> {
  const picked = await open({ filters: OPEN_FILTERS, multiple: false });
  return typeof picked === "string" ? picked : null;
}

export async function openWallpaperDialog(): Promise<string | null> {
  const picked = await open({ filters: WALLPAPER_FILTERS, multiple: false });
  return typeof picked === "string" ? picked : null;
}

export async function saveFileDialog(defaultName: string, filters = SAVE_PROJECT_FILTERS): Promise<string | null> {
  const picked = await save({ filters, defaultPath: defaultName });
  return typeof picked === "string" ? picked : null;
}

/** 原生确认对话框（异步）。 */
export async function askConfirm(message: string): Promise<boolean> {
  return confirmDialog(message, {
    title: tr("app.title"),
    kind: "warning",
    okLabel: tr("dlg.ok"),
    cancelLabel: tr("dlg.cancel"),
  });
}

/** 三态未保存确认弹窗（保存 / 不保存 / 取消）。 */
export function requestUnsavedChoice(message: string): Promise<UnsavedChoice> {
  return new Promise((resolve) => {
    useAppStore.getState().setUnsavedPrompt({
      message,
      resolve: (choice) => {
        useAppStore.getState().setUnsavedPrompt(null);
        resolve(choice);
      },
    });
  });
}

function requestPngSaveChoice(fileName: string): Promise<PngSaveChoice> {
  return new Promise((resolve) => {
    useAppStore.getState().setPngSavePrompt({
      fileName,
      resolve: (choice) => {
        useAppStore.getState().setPngSavePrompt(null);
        resolve(choice);
      },
    });
  });
}

/** 若当前文档有未保存修改，询问 保存/不保存/取消；返回 true 表示可以继续后续动作。 */
export async function ensureSavedOrDiscard(message: string): Promise<boolean> {
  if (!useAppStore.getState().doc?.dirty) return true;
  const choice = await requestUnsavedChoice(message);
  if (choice === "cancel") return false;
  if (choice === "discard") return true;
  return saveDocSmart();
}

export async function openDocDialog() {
  if (!(await ensureSavedOrDiscard(tr("msg.unsavedOpen")))) return;
  let path: string | null;
  try {
    path = await openFileDialog();
  } catch (e) {
    useAppStore.getState().showToast(tr("msg.pngImportFail") + String(e), "error");
    return;
  }
  if (!path) return;
  try {
    await openDoc(path);
  } catch (e) {
    useAppStore.getState().showToast(tr("msg.pngImportFail") + String(e), "error");
  }
}

function hasMultiLayerOrEffects(doc: DocumentState): boolean {
  if (doc.layers.length > 1) return true;
  return doc.layers.some((l) => l.opacity !== 255 || !l.visible || l.blendMode !== 0);
}

/** 智能保存：已有 .cpxl 或单层简单 .png 直接覆写；多图层 .png 提示转为 .cpxl 或合并；无路径则弹出保存框。 */
export async function saveDocSmart(): Promise<boolean> {
  const { doc, filePath } = useAppStore.getState();
  if (!doc) return false;
  if (filePath) {
    const isPng = filePath.toLowerCase().endsWith(".png");
    if (isPng && hasMultiLayerOrEffects(doc)) {
      const choice = await requestPngSaveChoice(fileBaseName(filePath));
      if (choice === "cancel") return false;
      if (choice === "project") {
        return saveDocAsDialog(replaceExt(filePath, "cpxl"));
      }
    }
    try {
      await saveDoc(filePath);
      useAppStore.getState().showToast(tr("msg.saved") + fileBaseName(filePath), "success");
      return true;
    } catch (e) {
      useAppStore.getState().showToast(tr("msg.pngExportFail") + " " + String(e), "error");
      return false;
    }
  }
  return saveDocAsDialog();
}

export async function saveDocAsDialog(suggestedName?: string): Promise<boolean> {
  const { doc, filePath } = useAppStore.getState();
  if (!doc) return false;
  const defaultName =
    suggestedName ??
    (filePath ? replaceExt(filePath, hasMultiLayerOrEffects(doc) ? "cpxl" : fileBaseName(filePath).split(".").pop() || "cpxl") : "untitled.cpxl");
  let path: string | null;
  try {
    path = await saveFileDialog(defaultName, SAVE_PROJECT_FILTERS);
  } catch (e) {
    useAppStore.getState().showToast(tr("msg.pngExportFail") + " " + String(e), "error");
    return false;
  }
  if (!path) return false;
  try {
    await saveDoc(path);
    useAppStore.getState().showToast(tr("msg.saved") + fileBaseName(path), "success");
    return true;
  } catch (e) {
    useAppStore.getState().showToast(tr("msg.pngExportFail") + " " + String(e), "error");
    return false;
  }
}

export async function exportPngDialogAction(): Promise<boolean> {
  const { doc, filePath } = useAppStore.getState();
  if (!doc) return false;
  const defaultName = filePath ? replaceExt(filePath, "png") : "untitled.png";
  let path: string | null;
  try {
    path = await saveFileDialog(defaultName, IMAGE_FILTERS);
  } catch (e) {
    useAppStore.getState().showToast(tr("msg.pngExportFail") + " " + String(e), "error");
    return false;
  }
  if (!path) return false;
  try {
    await invoke<DocumentState>("document_export_png", { path });
    rememberRecentFile(path);
    await loadAndRender();
    useAppStore.getState().showToast(tr("msg.exportedPng") + fileBaseName(path), "success");
    return true;
  } catch (e) {
    useAppStore.getState().showToast(tr("msg.pngExportFail") + " " + String(e), "error");
    return false;
  }
}

/** 解码后端返回的渲染帧（支持 ArrayBuffer 与字节数组两种 IPC 传输形态）。 */
export function decodeRenderFrame(raw: unknown): RenderData | null {
  let bytes: Uint8Array;
  if (raw instanceof ArrayBuffer) {
    bytes = new Uint8Array(raw);
  } else if (ArrayBuffer.isView(raw)) {
    bytes = new Uint8Array(raw.buffer, raw.byteOffset, raw.byteLength);
  } else if (Array.isArray(raw)) {
    bytes = Uint8Array.from(raw);
  } else {
    return null;
  }
  if (bytes.byteLength < 8) return null;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const w = view.getUint32(0, true);
  const h = view.getUint32(4, true);
  if (w === 0 || h === 0 || bytes.byteLength < 8 + w * h * 4) return null;
  // 若底层刚好是独立 ArrayBuffer 且 offset=0，直接零拷贝视图；否则拷贝到新 Uint8ClampedArray。
  const pixels =
    raw instanceof ArrayBuffer
      ? new Uint8ClampedArray(raw, 8, w * h * 4)
      : new Uint8ClampedArray(bytes.subarray(8, 8 + w * h * 4));
  return { w, h, pixels };
}

async function loadAndRender(): Promise<DocumentState | null> {
  const s = useAppStore.getState();
  const doc = await invoke<DocumentState>("document_state_cmd");
  // width 0 = 无文档（应用启动态），保持 doc=null 以显示主页
  s.setDoc(doc.width === 0 ? null : doc);
  if (!doc.recoloring && s.recolor) s.setRecolor(null);
  if (!doc.floating && s.moveSel) s.setMoveSel(false);
  if (doc.width === 0) {
    s.setRender(null);
  } else {
    const raw = await invoke<unknown>("render_composite");
    s.setRender(decodeRenderFrame(raw));
  }
  return doc;
}

export async function refreshDoc() {
  await loadAndRender().catch(() => null);
}

// 单飞 + 合并：绘制等高频场景下，保证同一时刻最多一次渲染在飞，
// 期间只记录 pending，完成后再补跑一次，避免重复整画布渲染。
let refreshing = false;
let refreshPending = false;
export function scheduleRefresh() {
  if (refreshing) {
    refreshPending = true;
    return;
  }
  refreshing = true;
  void (async () => {
    do {
      refreshPending = false;
      await loadAndRender().catch(() => null);
    } while (refreshPending);
    refreshing = false;
  })();
}

export async function newDoc(w: number, h: number) {
  await invoke<DocumentState>("document_new", { w, h });
  const s = useAppStore.getState();
  s.setFilePath(null);
  s.resetViewportForDoc();
  s.setPendingFit(true);
  await loadAndRender();
}

export async function openDoc(path: string) {
  await invoke<DocumentState>("document_open", { path });
  rememberRecentFile(path);
  const s = useAppStore.getState();
  s.setFilePath(path);
  s.resetViewportForDoc();
  s.setPendingFit(true);
  await loadAndRender();
}

export async function closeDoc() {
  await invoke<DocumentState>("document_close").catch(() => null);
  const s = useAppStore.getState();
  s.setDoc(null);
  s.setRender(null);
  s.setFilePath(null);
  s.resetViewportForDoc();
}

export async function saveDoc(path: string) {
  await invoke<DocumentState>("document_save", { path });
  rememberRecentFile(path);
  const s = useAppStore.getState();
  s.setFilePath(path);
  s.setRecolor(null);
  s.setMoveSel(false);
  await loadAndRender();
}

export async function setViewportPref(v: { zoom?: number; panX?: number; panY?: number }) {
  useAppStore.getState().setViewport(v);
  if (v.zoom !== undefined) settingsSetDebounced("zoom", String(v.zoom));
}

export async function undo() {
  await strokeChain;
  await invoke("history_undo");
  useAppStore.getState().setRecolor(null);
  await loadAndRender();
}

export async function redo() {
  await strokeChain;
  await invoke("history_redo");
  useAppStore.getState().setRecolor(null);
  await loadAndRender();
}

export interface Rgba {
  r: number;
  g: number;
  b: number;
  a: number;
}

// 严格串行化笔画 IPC 队列，防止快速点击时 strokeBegin / strokeStamp / strokeEnd 乱序。
let strokeChain: Promise<void> = Promise.resolve();
function enqueueStroke(task: () => Promise<void>): Promise<void> {
  strokeChain = strokeChain.then(task, task);
  return strokeChain;
}

export function strokeBegin(): Promise<void> {
  return enqueueStroke(() => invoke<void>("stroke_begin"));
}

export function strokeStamp(x: number, y: number, radius: number, color: Rgba, erase: boolean): Promise<void> {
  const { mirrorX, mirrorY } = useAppStore.getState();
  return enqueueStroke(() =>
    invoke<void>("stroke_stamp", { x, y, radius, color, erase, mirrorX, mirrorY }),
  );
}

export function strokeEnd(): Promise<void> {
  return enqueueStroke(() => invoke<void>("stroke_end"));
}

export function fillAt(x: number, y: number, color: Rgba): Promise<void> {
  const { mirrorX, mirrorY } = useAppStore.getState();
  return enqueueStroke(() => invoke<void>("fill_at", { x, y, color, mirrorX, mirrorY }));
}

export function shapeCommit(
  kind: ShapeKind,
  x0: number,
  y0: number,
  x1: number,
  y1: number,
  filled: boolean,
): Promise<void> {
  const { radius, fgColor, mirrorX, mirrorY } = useAppStore.getState();
  return enqueueStroke(() =>
    invoke<void>("shape_commit", {
      kind,
      x0,
      y0,
      x1,
      y1,
      radius,
      color: fgColor,
      filled,
      mirrorX,
      mirrorY,
    }),
  );
}

export async function recolorBegin(r: number, g: number, b: number) {
  await invoke("recolor_begin", { r, g, b });
  await loadAndRender();
}

export async function recolorUpdate(r: number, g: number, b: number) {
  await invoke("recolor_update", { r, g, b });
  scheduleRefresh();
}

export async function recolorCommit(): Promise<DocumentState> {
  const doc = await invoke<DocumentState>("recolor_commit");
  useAppStore.getState().setRecolor(null);
  await loadAndRender();
  return doc;
}

export async function recolorCancel(): Promise<DocumentState> {
  const doc = await invoke<DocumentState>("recolor_cancel");
  useAppStore.getState().setRecolor(null);
  await loadAndRender();
  return doc;
}

export async function pickColor(x: number, y: number): Promise<Rgba | null> {
  return invoke<Rgba | null>("pick_color", { x, y });
}

export async function selectWand(x: number, y: number, tolerance: number) {
  await invoke("select_wand", { x, y, tolerance });
  await loadAndRender();
}

export async function setWandTolerancePref(v: number) {
  const t = Math.max(0, Math.min(255, v));
  useAppStore.getState().setWandTolerance(t);
  settingsSetDebounced("wand.tolerance", String(t));
}

export async function selectRect(x0: number, y0: number, x1: number, y1: number) {
  await invoke("select_rect", { x0, y0, x1, y1 });
  await loadAndRender();
}

export async function selectLasso(points: [number, number][]) {
  const flat = points.flatMap((p) => [p[0], p[1]]);
  await invoke("select_lasso", { points: flat });
  await loadAndRender();
}

export async function selectionClear() {
  await invoke("selection_clear");
  useAppStore.getState().setMoveSel(false);
  await loadAndRender();
}

export async function selectionCopy() {
  return invoke<boolean>("selection_copy");
}

export async function selectionCut() {
  await invoke("selection_cut");
  await loadAndRender();
}

export async function selectionPaste(x: number, y: number) {
  const state = await invoke<DocumentState>("selection_paste", { x, y });
  if (state.floating) useAppStore.getState().setMoveSel(true);
  await loadAndRender();
}

export async function selectionClearPixels() {
  await invoke("selection_clear_pixels");
  useAppStore.getState().setMoveSel(false);
  await loadAndRender();
}

export async function selectionMove(dx: number, dy: number) {
  await invoke("selection_move", { dx, dy });
  await loadAndRender();
}

export async function selectionFloatBegin() {
  const state = await invoke<DocumentState>("selection_float_begin");
  useAppStore.getState().setMoveSel(Boolean(state.floating));
  await loadAndRender();
}

export async function selectionFloatMove(dx: number, dy: number) {
  await invoke("selection_float_move", { dx, dy });
  scheduleRefresh();
}

export async function selectionFloatCommit() {
  await invoke("selection_float_commit");
  useAppStore.getState().setMoveSel(false);
  await loadAndRender();
}

export async function selectionFloatCancel() {
  await invoke("selection_float_cancel");
  useAppStore.getState().setMoveSel(false);
  await loadAndRender();
}

export async function layerAdd() {
  await syncLayerViewFlush();
  await invoke("layer_add", { prefix: tr("name.layerPrefix") });
  useAppStore.getState().setRecolor(null);
  await loadAndRender();
}

export async function layerDuplicate(index: number) {
  await syncLayerViewFlush();
  await invoke("layer_duplicate", { index, suffix: tr("layers.copySuffix") });
  useAppStore.getState().setRecolor(null);
  await loadAndRender();
}

export async function layerMergeDown(index: number) {
  await syncLayerViewFlush();
  await invoke("layer_merge_down", { index });
  useAppStore.getState().setRecolor(null);
  await loadAndRender();
}

export async function layerDelete(index: number) {
  await syncLayerViewFlush();
  await invoke("layer_delete", { index });
  useAppStore.getState().setRecolor(null);
  await loadAndRender();
}

export async function layerClear(index?: number) {
  await syncLayerViewFlush();
  await invoke("layer_clear", { index: index ?? null });
  useAppStore.getState().setRecolor(null);
  await loadAndRender();
}

export async function layerMetaBegin() {
  await syncLayerViewFlush();
  await invoke("layer_meta_begin");
}

export async function layerMetaCommit() {
  await syncLayerViewFlush();
  const state = await invoke<DocumentState>("layer_meta_commit");
  useAppStore.getState().setDoc(state);
}

// 串行化图层视图同步：避免滑条连续拖动或快速拖拽排序时并发响应倒序覆盖前端乐观状态。
let syncEpoch = 0;
let syncInFlight: Promise<void> | null = null;
let syncQueued = false;
let syncQueuedRecordUndo = true;

async function runSyncLayerViewLoop(): Promise<void> {
  do {
    syncQueued = false;
    const recordUndo = syncQueuedRecordUndo;
    const s = useAppStore.getState();
    if (!s.doc) break;
    const sentEpoch = syncEpoch;
    const views = s.doc.layers.map((l) => ({
      name: l.name,
      opacity: l.opacity,
      visible: l.visible,
      blendMode: l.blendMode,
    }));
    const state = await invoke<DocumentState>("sync_layer_view", {
      views,
      active: s.doc.activeLayer,
      order: s.layerOrder,
      recordUndo,
    });
    if (sentEpoch === syncEpoch) {
      useAppStore.getState().setDoc(state);
    }
  } while (syncQueued);
  scheduleRefresh();
}

function syncLayerView(recordUndo = true): Promise<void> {
  syncEpoch++;
  syncQueuedRecordUndo = recordUndo;
  if (syncInFlight) {
    syncQueued = true;
    return syncInFlight;
  }
  syncInFlight = runSyncLayerViewLoop().finally(() => {
    syncInFlight = null;
  });
  return syncInFlight;
}

async function syncLayerViewFlush(): Promise<void> {
  if (syncInFlight) await syncInFlight;
}

export async function layerRename(index: number, name: string) {
  const trimmed = name.trim();
  if (!trimmed) return;
  useAppStore.getState().patchLayer(index, { name: trimmed });
  await syncLayerView(true);
}

export async function layerSetOpacity(index: number, opacity: number, recordUndo = false) {
  useAppStore.getState().patchLayer(index, { opacity: Math.max(0, Math.min(255, opacity)) });
  await syncLayerView(recordUndo);
}

export async function layerSetVisible(index: number, visible: boolean) {
  useAppStore.getState().patchLayer(index, { visible });
  await syncLayerView(true);
}

export async function layerSetBlend(index: number, blend: number) {
  useAppStore.getState().patchLayer(index, { blendMode: blend });
  await syncLayerView(true);
}

export async function layerSetActive(index: number) {
  const s = useAppStore.getState();
  if (!s.doc || index === s.doc.activeLayer) return;
  s.setActiveLayer(index);
  await syncLayerView(false);
}

export async function layerMove(index: number, dir: number, recordUndo = true) {
  if (dir === 0) return;
  const to = index + dir;
  const s = useAppStore.getState();
  if (!s.doc || to < 0 || to >= s.doc.layers.length) return;
  s.reorderLayer(index, to);
  await syncLayerView(recordUndo);
}

export async function canvasResize(width: number, height: number, anchorX: number, anchorY: number) {
  await strokeChain;
  await invoke<DocumentState>("canvas_resize", { width, height, anchorX, anchorY });
  useAppStore.getState().setPendingFit(true);
  await loadAndRender();
}

export async function canvasCropSelection() {
  await strokeChain;
  await invoke<DocumentState>("canvas_crop_selection");
  useAppStore.getState().setPendingFit(true);
  await loadAndRender();
}

export async function canvasTransform(op: "flip_h" | "flip_v" | "rotate_cw" | "rotate_ccw" | "rotate_180") {
  await strokeChain;
  await invoke<DocumentState>("canvas_transform", { op });
  if (op === "rotate_cw" || op === "rotate_ccw") {
    useAppStore.getState().setPendingFit(true);
  }
  await loadAndRender();
}

export async function paletteExtractFromCanvas(): Promise<number[] | null> {
  const colors = await invoke<number[]>("palette_extract_canvas", { max: 90 });
  if (!colors || colors.length === 0) {
    useAppStore.getState().showToast(tr("palette.extractEmpty"), "warn");
    return null;
  }
  savePalette(colors);
  useAppStore.getState().setPalette(colors);
  useAppStore.getState().showToast(
    tr("palette.extracted").replace("{n}", String(colors.length)),
    "success",
  );
  return colors;
}

export async function checkPathsExist(paths: string[]): Promise<boolean[]> {
  if (paths.length === 0) return [];
  return invoke<boolean[]>("paths_exist", { paths }).catch(() => paths.map(() => true));
}

export interface LayerThumb {
  index: number;
  width: number;
  height: number;
  png: string;
}

export async function layerThumbnail(index: number): Promise<LayerThumb> {
  return invoke<LayerThumb>("render_layer_thumbnail", { index });
}

export interface AppInit {
  settings: Record<string, string>;
  palette: number[];
}

export async function appInit(): Promise<AppInit> {
  return { settings: loadSettings(), palette: loadPalette() };
}

const TOOL_INDEX: Record<ToolName, number> = {
  brush: 0,
  eraser: 1,
  fill: 2,
  picker: 3,
  select: 4,
  wand: 5,
  lasso: 6,
  line: 7,
  rect: 8,
  ellipse: 9,
};

const radiusSlotOf = (tool: ToolName): RadiusSlot | null =>
  tool === "brush" || tool === "eraser"
    ? tool
    : tool === "line" || tool === "rect" || tool === "ellipse"
      ? "brush"
      : null;

export async function setToolPref(tool: ToolName) {
  const s = useAppStore.getState();
  const prev = s.tool;
  if (prev === tool) return;
  if (s.moveSel || s.doc?.floating) {
    await selectionFloatCommit().catch(() => null);
  }
  const prevSlot = radiusSlotOf(prev);
  const nextSlot = radiusSlotOf(tool);
  // 保存离开的半径工具槽，恢复进入的半径工具槽；非半径工具不影响 radius。
  if (prevSlot) s.setRadiusSlot(prevSlot, s.radius);
  const map = { ...s.radiusMap, ...(prevSlot ? { [prevSlot]: s.radius } : {}) };
  if (nextSlot) s.setRadius(map[nextSlot]);
  s.setTool(tool);
  const writes: Promise<void>[] = [settingsSet("tool", String(TOOL_INDEX[tool]))];
  for (const slot of ["brush", "eraser"] as const) {
    writes.push(settingsSet(`brush.radius.${slot === "brush" ? 0 : 1}`, String(map[slot])));
  }
  if (nextSlot) writes.push(settingsSet("brush.radius", String(map[nextSlot])));
  await Promise.all(writes);
}

export async function setCurrentRadius(radius: number) {
  const s = useAppStore.getState();
  s.setRadius(radius);
  const slot = radiusSlotOf(s.tool);
  if (slot) s.setRadiusSlot(slot, radius);
  settingsSetDebounced("brush.radius", String(radius));
  if (slot) settingsSetDebounced(`brush.radius.${slot === "brush" ? 0 : 1}`, String(radius));
}

export async function setFgColorPref(c: Rgba) {
  useAppStore.getState().setFgColor(c);
  settingsSetDebounced("brush.color", String((c.r << 16) | (c.g << 8) | c.b));
}

export async function settingsSet(key: string, value: string) {
  saveSetting(key, value);
  useAppStore.setState((s) => ({ settings: { ...s.settings, [key]: value } }));
}

type PendingSetting = { value: string; timer: number };
const pendingSettings = new Map<string, PendingSetting>();

export function settingsSetDebounced(key: string, value: string, delay = 350) {
  useAppStore.setState((s) => ({ settings: { ...s.settings, [key]: value } }));
  const prev = pendingSettings.get(key);
  if (prev) window.clearTimeout(prev.timer);
  const timer = window.setTimeout(() => {
    pendingSettings.delete(key);
    saveSetting(key, value);
  }, delay);
  pendingSettings.set(key, { value, timer });
}

/** 立即写出所有尚未落盘的（去抖中的）设置，用于窗口关闭前。 */
export function flushPendingSettings(): Promise<void> {
  for (const [key, { value, timer }] of pendingSettings) {
    window.clearTimeout(timer);
    saveSetting(key, value);
  }
  pendingSettings.clear();
  return Promise.resolve();
}

export async function paletteAdd(r: number, g: number, b: number): Promise<number[] | null> {
  return paletteAddLocal(useAppStore.getState().palette, r, g, b);
}

export async function paletteRemove(index: number): Promise<number[] | null> {
  return paletteRemoveLocal(useAppStore.getState().palette, index);
}

export async function paletteSort(): Promise<number[]> {
  return paletteSortLocal(useAppStore.getState().palette);
}

export async function paletteImport(): Promise<number[] | null> {
  let path: string | null = null;
  try {
    const picked = await open({ filters: PALETTE_FILTERS, multiple: false });
    path = typeof picked === "string" ? picked : null;
  } catch (e) {
    useAppStore.getState().showToast(String(e), "error");
    return null;
  }
  if (!path) return null;
  let text: string;
  try {
    text = await invoke<string>("palette_import_path", { path });
  } catch (e) {
    useAppStore.getState().showToast(String(e), "error");
    return null;
  }
  const parsed = paletteFromImportText(text);
  if (!parsed) {
    useAppStore.getState().showToast(tr("msg.paletteImportFail"), "error");
    return null;
  }
  savePalette(parsed.colors);
  useAppStore.getState().setPalette(parsed.colors);
  if (parsed.truncated) {
    useAppStore.getState().showToast(tr("msg.paletteTruncated"), "warn");
  } else {
    useAppStore
      .getState()
      .showToast(tr("msg.paletteImported").replace("{n}", String(parsed.colors.length)), "success");
  }
  return parsed.colors;
}

/** 弹出保存文件框导出当前色板；空板提示并返回 null。 */
export async function paletteExport(): Promise<number[] | null> {
  const list = useAppStore.getState().palette;
  if (list.length === 0) {
    useAppStore.getState().showToast(tr("palette.emptyExport"), "warn");
    return null;
  }
  let path: string | null = null;
  try {
    const picked = await save({ filters: PALETTE_FILTERS, defaultPath: "palette.txt" });
    path = typeof picked === "string" ? picked : null;
  } catch (e) {
    useAppStore.getState().showToast(tr("msg.paletteExportFail") + String(e), "error");
    return null;
  }
  if (!path) return null;
  try {
    await invoke("palette_export_path", { path, text: paletteToText(list) });
    useAppStore.getState().showToast(tr("msg.paletteExported"), "success");
    return list;
  } catch (e) {
    useAppStore.getState().showToast(tr("msg.paletteExportFail") + String(e), "error");
    return null;
  }
}

export async function paletteResetDefault(): Promise<number[] | null> {
  if (!(await askConfirm(tr("msg.confirmResetPalette")))) return null;
  const def = defaultPalette();
  savePalette(def);
  useAppStore.getState().setPalette(def);
  return def;
}

export { defaultPalette };
