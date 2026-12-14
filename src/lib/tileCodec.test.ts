import { describe, expect, it } from "vitest";
import { parseTilePayload } from "./tileCodec";

function payload(width: number, height: number, pixels: number[]): Uint8Array {
  const out = new Uint8Array(8 + pixels.length);
  new DataView(out.buffer).setUint32(0, width, true);
  new DataView(out.buffer).setUint32(4, height, true);
  out.set(pixels, 8);
  return out;
}

describe("parseTilePayload", () => {
  it("reads the actual dimensions and pixels", () => {
    const tile = parseTilePayload(payload(2, 1, [1, 2, 3, 255, 4, 5, 6, 255]));
    expect(tile.width).toBe(2);
    expect(tile.height).toBe(1);
    expect(tile.degenerate).toBe(false);
    expect(Array.from(tile.pixels)).toEqual([1, 2, 3, 255, 4, 5, 6, 255]);
  });

  it("treats a zero-size tile as a 1x1 degenerate tile instead of throwing", () => {
    const tile = parseTilePayload(payload(0, 0, []));
    expect(tile.degenerate).toBe(true);
    expect(tile.width).toBe(1);
    expect(tile.height).toBe(1);
    expect(tile.pixels.length).toBe(4);
  });

  it("rejects a truncated payload", () => {
    expect(() => parseTilePayload(payload(2, 2, [1, 2, 3, 255]))).toThrow();
  });

  it("rejects a missing header", () => {
    expect(() => parseTilePayload(new Uint8Array([1, 2, 3]))).toThrow();
  });

  it("accepts the payload from an ArrayBuffer (Tauri IPC) and a number[]", () => {
    const bytes = payload(1, 1, [9, 9, 9, 255]);
    expect(parseTilePayload(bytes.buffer as ArrayBuffer).width).toBe(1);
    expect(parseTilePayload(Array.from(bytes)).width).toBe(1);
  });
});
