// settings、调色板与最近打开列表保存在浏览器本地存储；WebView2 用户数据目录位于 exe 所在目录旁。

const SETTINGS_KEY = "cloud-pxl.settings";
const PALETTE_KEY = "cloud-pxl.palette";
const RECENT_KEY = "cloud-pxl.recent";
const PALETTE_MAX = 90;
const RECENT_MAX = 6;

const SETTING_KEYS = [
  "panel.width", "palette.width", "workspace.locked", "tool", "brush.radius",
  "brush.radius.0", "brush.radius.1", "brush.color", "zoom", "wand.tolerance",
  "canvas.w", "canvas.h", "lang", "wallpaper.path", "win.x", "win.y", "win.w",
  "win.h", "win.maximized",
];

export const DEFAULT_PALETTE_RGB: [number, number, number][] = [
  [0, 0, 0], [64, 64, 64], [128, 128, 128], [255, 255, 255],
  [165, 42, 42], [255, 0, 0], [255, 64, 64], [139, 69, 19],
  [255, 128, 0], [210, 180, 140], [255, 215, 0], [255, 255, 0],
  [34, 139, 34], [0, 255, 0], [128, 255, 128], [0, 255, 255],
  [89, 172, 204], [70, 130, 180], [64, 128, 255], [0, 0, 255],
  [128, 0, 255], [148, 0, 211], [255, 0, 255], [220, 20, 60],
  [255, 192, 203],
];

function pack(r: number, g: number, b: number): number {
  return ((b & 0xff) << 16) | ((g & 0xff) << 8) | (r & 0xff);
}

export function defaultPalette(): number[] {
  return DEFAULT_PALETTE_RGB.map(([r, g, b]) => pack(r, g, b));
}

export function loadSettings(): Record<string, string> {
  try {
    const raw = localStorage.getItem(SETTINGS_KEY);
    if (!raw) return {};
    const obj: unknown = JSON.parse(raw);
    if (!obj || typeof obj !== "object" || Array.isArray(obj)) return {};
    const out: Record<string, string> = {};
    for (const [k, v] of Object.entries(obj)) {
      if (typeof v === "string") out[k] = v;
    }
    return out;
  } catch {
    return {};
  }
}

export function saveSetting(key: string, value: string): void {
  if (!SETTING_KEYS.includes(key) || value.length > 4096) return;
  const settings = loadSettings();
  settings[key] = value;
  try {
    localStorage.setItem(SETTINGS_KEY, JSON.stringify(settings));
  } catch {
    // localStorage 不可用时保持内存态，不阻断编辑
  }
}

export function loadPalette(): number[] {
  try {
    const raw = localStorage.getItem(PALETTE_KEY);
    if (raw) {
      const p: unknown = JSON.parse(raw);
      if (
        Array.isArray(p) &&
        p.length <= PALETTE_MAX &&
        p.every((n) => Number.isInteger(n) && n >= 0 && n <= 0xffffff)
      ) {
        return p as number[];
      }
    }
  } catch {
    // 回退到默认色板
  }
  const def = defaultPalette();
  savePalette(def);
  return def;
}

export function savePalette(list: number[]): void {
  try {
    localStorage.setItem(PALETTE_KEY, JSON.stringify(list));
  } catch {
    // 忽略存储失败
  }
}

export function paletteAdd(list: number[], r: number, g: number, b: number): number[] | null {
  const packed = pack(r, g, b);
  if (list.includes(packed) || list.length >= PALETTE_MAX) return null;
  const next = [...list, packed];
  savePalette(next);
  return next;
}

export function paletteRemove(list: number[], index: number): number[] | null {
  if (index < 0 || index >= list.length) return null;
  const next = list.filter((_, i) => i !== index);
  savePalette(next);
  return next;
}

function sortKey(c: number): [number, number] {
  const r = (c & 0xff) / 255;
  const g = ((c >> 8) & 0xff) / 255;
  const b = ((c >> 16) & 0xff) / 255;
  const max = Math.max(r, g, b);
  const min = Math.min(r, g, b);
  const v = max;
  const s = max > 0 ? (max - min) / max : 0;
  const d = max - min;
  let h = 0;
  if (d > 0) {
    let base: number;
    if (max === g) base = (b - r) / d + 2;
    else if (max === b) base = (r - g) / d + 4;
    else base = ((g - b) / d % 6 + 6) % 6;
    h = base * 60;
  }
  if (s < 0.08) h = -1;
  return [h, v];
}

export function paletteSort(list: number[]): number[] {
  const next = [...list].sort((a, b) => {
    const [ha, va] = sortKey(a);
    const [hb, vb] = sortKey(b);
    return ha < hb ? -1 : ha > hb ? 1 : va < vb ? -1 : va > vb ? 1 : 0;
  });
  savePalette(next);
  return next;
}

export function paletteDeleteSaved(): number[] {
  try {
    localStorage.removeItem(PALETTE_KEY);
  } catch {
    // 忽略
  }
  const def = defaultPalette();
  savePalette(def);
  return def;
}

export function paletteFromText(text: string): number[] | null {
  const out: number[] = [];
  for (const line of text.split(/\r?\n/)) {
    const t = line.trim();
    if (!t) continue;
    const parts = t.split(/\s+/);
    if (parts.length !== 3) return null;
    const [r, g, b] = parts.map(Number);
    if (![r, g, b].every((n) => Number.isInteger(n) && n >= 0 && n <= 255)) return null;
    out.push(pack(r, g, b));
    if (out.length > PALETTE_MAX) return null;
  }
  return out;
}

/** 灵活解析导入的调色板文本（支持 `R G B`、`#RRGGBB` 及 GIMP Palette 注释行，超过 90 截断）。 */
export function paletteFromImportText(
  text: string,
): { colors: number[]; truncated: boolean } | null {
  const out: number[] = [];
  const seen = new Set<number>();
  let truncated = false;
  for (const rawLine of text.split(/\r?\n/)) {
    const t = rawLine.trim();
    if (!t || t.startsWith("#") && !/^#[0-9a-fA-F]{6}$/.test(t)) continue;
    if (/^(GIMP Palette|Name:|Columns:)/i.test(t)) continue;
    let r = 0,
      g = 0,
      b = 0;
    const hexMatch = t.match(/^#([0-9a-fA-F]{2})([0-9a-fA-F]{2})([0-9a-fA-F]{2})$/);
    if (hexMatch) {
      r = parseInt(hexMatch[1], 16);
      g = parseInt(hexMatch[2], 16);
      b = parseInt(hexMatch[3], 16);
    } else {
      const parts = t.split(/\s+/);
      if (parts.length < 3) return null;
      r = Number(parts[0]);
      g = Number(parts[1]);
      b = Number(parts[2]);
      if (![r, g, b].every((n) => Number.isInteger(n) && n >= 0 && n <= 255)) {
        return null;
      }
    }
    const packed = pack(r, g, b);
    if (seen.has(packed)) continue;
    if (out.length >= PALETTE_MAX) {
      truncated = true;
      break;
    }
    seen.add(packed);
    out.push(packed);
  }
  return out.length > 0 ? { colors: out, truncated } : null;
}

export function paletteToText(list: number[]): string {
  let out = "";
  for (const c of list) {
    out += `${c & 0xff} ${(c >> 8) & 0xff} ${(c >> 16) & 0xff}\r\n`;
  }
  return out;
}

export function loadRecentFiles(): string[] {
  try {
    const raw = localStorage.getItem(RECENT_KEY);
    if (!raw) return [];
    const list: unknown = JSON.parse(raw);
    if (!Array.isArray(list)) return [];
    return list
      .filter((v): v is string => typeof v === "string" && v.length > 0 && v.length <= 1024)
      .slice(0, RECENT_MAX);
  } catch {
    return [];
  }
}

function saveRecentFiles(list: string[]): void {
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(list));
  } catch {
    // 忽略存储失败
  }
}

export function rememberRecentFile(path: string): string[] {
  if (!path) return loadRecentFiles();
  const key = path.toLowerCase();
  const list = [path, ...loadRecentFiles().filter((p) => p.toLowerCase() !== key)].slice(
    0,
    RECENT_MAX,
  );
  saveRecentFiles(list);
  return list;
}

export function forgetRecentFile(path: string): string[] {
  const key = path.toLowerCase();
  const list = loadRecentFiles().filter((p) => p.toLowerCase() !== key);
  saveRecentFiles(list);
  return list;
}
