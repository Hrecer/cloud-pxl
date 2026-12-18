import { beforeEach, describe, expect, it } from "vitest";
import { useAppStore } from "./useAppStore";
import type { DocumentState, LayerInfo } from "@/lib/types";

const layer = (name: string): LayerInfo => ({
  name, width: 8, height: 8, opacity: 255, visible: true, blendMode: 0,
});

function makeDoc(names: string[]): DocumentState {
  return {
    width: 8, height: 8,
    layers: names.map(layer),
    activeLayer: 0, tool: "brush", dirty: false, zoom: 8, selection: null,
  };
}

beforeEach(() => {
  useAppStore.getState().setDoc(null);
  useAppStore.getState().setDoc(makeDoc(["A", "B", "C"]));
});

describe("frontend-owned layer view", () => {
  it("patchLayer updates metadata without disturbing order", () => {
    useAppStore.getState().patchLayer(1, { opacity: 128, name: "B2" });
    const s = useAppStore.getState();
    expect(s.doc!.layers[1]).toMatchObject({ opacity: 128, name: "B2" });
    expect(s.layerOrder).toEqual([0, 1, 2]);
  });

  it("reorderLayer keeps the shadow mapping consistent with the moved pixels", () => {
    // move A from 0 to 2: view [B,C,A], order [1,2,0] (view[i] lives at rust index order[i])
    useAppStore.getState().reorderLayer(0, 2);
    const s = useAppStore.getState();
    expect(s.doc!.layers.map((l) => l.name)).toEqual(["B", "C", "A"]);
    expect(s.layerOrder).toEqual([1, 2, 0]);
    expect(s.doc!.activeLayer).toBe(2);
  });

  it("reorder ignores out-of-range moves", () => {
    useAppStore.getState().reorderLayer(0, 99);
    const s = useAppStore.getState();
    expect(s.doc!.layers.map((l) => l.name)).toEqual(["A", "B", "C"]);
    expect(s.layerOrder).toEqual([0, 1, 2]);
  });

  it("setDoc resets the shadow order to identity after a sync", () => {
    useAppStore.getState().reorderLayer(0, 2);
    useAppStore.getState().setDoc(makeDoc(["B", "C", "A"]));
    expect(useAppStore.getState().layerOrder).toEqual([0, 1, 2]);
  });

  it("setActiveLayer only changes the active index", () => {
    useAppStore.getState().setActiveLayer(2);
    expect(useAppStore.getState().doc!.activeLayer).toBe(2);
    expect(useAppStore.getState().layerOrder).toEqual([0, 1, 2]);
  });
});

import { stepZoomLevel, MIN_ZOOM, MAX_ZOOM } from "./useAppStore";

describe("zoom levels and color slots", () => {
  it("steps cleanly across sub-1x and integer zoom levels", () => {
    expect(stepZoomLevel(1, -1)).toBe(0.5);
    expect(stepZoomLevel(0.5, -1)).toBe(0.25);
    expect(stepZoomLevel(0.25, -1)).toBe(0.125);
    expect(stepZoomLevel(0.125, -1)).toBe(MIN_ZOOM);
    expect(stepZoomLevel(0.5, 1)).toBe(1);
    expect(stepZoomLevel(1, 1)).toBe(2);
    expect(stepZoomLevel(64, 5)).toBe(MAX_ZOOM);
  });

  it("swaps foreground and background colors", () => {
    const s = useAppStore.getState();
    s.setFgColor({ r: 10, g: 20, b: 30, a: 128 });
    s.setBgColor({ r: 200, g: 210, b: 220, a: 255 });
    s.swapColors();
    const after = useAppStore.getState();
    expect(after.fgColor).toEqual({ r: 200, g: 210, b: 220, a: 255 });
    expect(after.bgColor).toEqual({ r: 10, g: 20, b: 30, a: 128 });
  });
});
