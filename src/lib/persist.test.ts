import { beforeEach, describe, expect, it } from "vitest";

// 轻量 localStorage polyfill（persist.ts 的写入路径需要它）。
const store = new Map<string, string>();
(globalThis as unknown as { localStorage: Storage }).localStorage = {
  getItem: (k: string) => store.get(k) ?? null,
  setItem: (k: string, v: string) => void store.set(k, v),
  removeItem: (k: string) => void store.delete(k),
  clear: () => store.clear(),
  key: (i: number) => Array.from(store.keys())[i] ?? null,
  get length() { return store.size; },
} as Storage;

import {
  defaultPalette,
  forgetRecentFile,
  loadPalette,
  loadRecentFiles,
  loadSettings,
  paletteAdd,
  paletteDeleteSaved,
  paletteFromImportText,
  paletteFromText,
  paletteRemove,
  paletteSort,
  paletteToText,
  rememberRecentFile,
  savePalette,
  saveSetting,
} from "./persist";

const PALETTE_TXT =
  "0 0 0\r\n64 64 64\r\n128 128 128\r\n255 255 255\r\n165 42 42\r\n" +
  "255 0 0\r\n255 64 64\r\n139 69 19\r\n255 128 0\r\n210 180 140\r\n" +
  "255 215 0\r\n255 255 0\r\n34 139 34\r\n0 255 0\r\n128 255 128\r\n" +
  "0 255 255\r\n89 172 204\r\n70 130 180\r\n64 128 255\r\n0 0 255\r\n" +
  "128 0 255\r\n148 0 211\r\n255 0 255\r\n220 20 60\r\n255 192 203\r\n";

beforeEach(() => store.clear());

describe("palette text format", () => {
  it("round-trips the 25-swatch fixture byte-exactly", () => {
    const parsed = paletteFromText(PALETTE_TXT);
    expect(parsed).not.toBeNull();
    expect(parsed!.length).toBe(25);
    expect(paletteToText(parsed!)).toBe(PALETTE_TXT);
  });

  it("rejects malformed lines", () => {
    expect(paletteFromText("1 2\nbad")).toBeNull();
    expect(paletteFromText("256 0 0")).toBeNull();
  });

  it("paletteFromImportText supports hex, comments, dedupes, and truncates over 90", () => {
    const parsed = paletteFromImportText("# comment\n#FF0000\n0 255 0\n#ff0000\n");
    expect(parsed).not.toBeNull();
    expect(parsed!.truncated).toBe(false);
    expect(parsed!.colors).toHaveLength(2);

    const many = Array.from({ length: 100 }, (_, i) => `${i} 0 0`).join("\n");
    const trunc = paletteFromImportText(many);
    expect(trunc).not.toBeNull();
    expect(trunc!.truncated).toBe(true);
    expect(trunc!.colors).toHaveLength(90);
  });
});

describe("palette operations", () => {
  it("add rejects duplicates and enforces the 90 cap", () => {
    expect(paletteAdd([0], 0, 0, 0)).toBeNull();
    const full = Array.from({ length: 90 }, (_, i) => i + 1);
    expect(paletteAdd(full, 200, 200, 200)).toBeNull();
  });

  it("adds and removes with packed 0x00BBGGRR", () => {
    const next = paletteAdd([], 10, 20, 30)!;
    expect(next).toEqual([(30 << 16) | (20 << 8) | 10]);
    expect(paletteRemove(next, 0)).toEqual([]);
    expect(paletteRemove(next, 5)).toBeNull();
  });

  it("sort is stable and keeps all swatches", () => {
    const sorted = paletteSort(defaultPalette());
    expect(sorted.length).toBe(25);
    expect(new Set(sorted).size).toBe(25);
  });

  it("load seeds defaults, delete resets to defaults", () => {
    expect(loadPalette()).toEqual(defaultPalette());
    savePalette([0x123456]);
    expect(paletteDeleteSaved()).toEqual(defaultPalette());
  });

  it("ignores malformed palette storage and reseeds defaults", () => {
    localStorage.setItem("cloud-pxl.palette", "[1,2,");
    expect(loadPalette()).toEqual(defaultPalette());
  });
});

describe("settings", () => {
  it("saves and reloads, refusing unknown keys", () => {
    saveSetting("zoom", "12");
    saveSetting("evil.key", "x");
    expect(loadSettings()).toEqual({ zoom: "12" });
  });
});

describe("recent files", () => {
  it("remembers newest first, dedupes case-insensitively and caps at 6", () => {
    for (let i = 1; i <= 7; i++) rememberRecentFile(`C:/art/${i}.png`);
    expect(loadRecentFiles()).toEqual([
      "C:/art/7.png",
      "C:/art/6.png",
      "C:/art/5.png",
      "C:/art/4.png",
      "C:/art/3.png",
      "C:/art/2.png",
    ]);
    const again = rememberRecentFile("c:/art/3.png");
    expect(again[0]).toBe("c:/art/3.png");
    expect(again).toHaveLength(6);
    expect(again.filter((p) => p.toLowerCase() === "c:/art/3.png")).toHaveLength(1);
  });

  it("forgets entries and ignores malformed storage", () => {
    rememberRecentFile("a.png");
    expect(forgetRecentFile("A.PNG")).toEqual([]);
    localStorage.setItem("cloud-pxl.recent", "{bad");
    expect(loadRecentFiles()).toEqual([]);
    localStorage.setItem("cloud-pxl.recent", JSON.stringify(["ok.png", 5, "", "x".repeat(2000)]));
    expect(loadRecentFiles()).toEqual(["ok.png"]);
  });
});
