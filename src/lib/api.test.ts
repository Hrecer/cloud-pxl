import { describe, expect, it } from "vitest";
import { decodeRenderFrame } from "./api";

describe("decodeRenderFrame", () => {
  it("decodes ArrayBuffer frames from Tauri custom protocol IPC", () => {
    const buf = new ArrayBuffer(8 + 2 * 2 * 4);
    const view = new DataView(buf);
    view.setUint32(0, 2, true);
    view.setUint32(4, 2, true);
    new Uint8Array(buf, 8).set([10, 20, 30, 255, 0, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8]);

    const res = decodeRenderFrame(buf);
    expect(res).not.toBeNull();
    expect(res!.w).toBe(2);
    expect(res!.h).toBe(2);
    expect(Array.from(res!.pixels.slice(0, 4))).toEqual([10, 20, 30, 255]);
  });

  it("decodes JSON byte-array frames from Tauri postMessage fallback", () => {
    const bytes = [1, 0, 0, 0, 1, 0, 0, 0, 255, 128, 64, 255];
    const res = decodeRenderFrame(bytes);
    expect(res).not.toBeNull();
    expect(res!.w).toBe(1);
    expect(res!.h).toBe(1);
    expect(Array.from(res!.pixels)).toEqual([255, 128, 64, 255]);
  });

  it("returns null for empty or truncated frames", () => {
    expect(decodeRenderFrame(null)).toBeNull();
    expect(decodeRenderFrame(new ArrayBuffer(4))).toBeNull();
    expect(decodeRenderFrame([0, 0, 0, 0, 0, 0, 0, 0])).toBeNull();
  });
});
