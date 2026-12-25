/**
 * Decode the `[width_le, height_le, RGBA…]` payload returned by the Rust
 * `get_tile` command. Kept free of `ImageData` so it is unit-testable in jsdom;
 * the caller wraps the pixels into an `ImageData` with the *actual* dimensions
 * (never the requested ones, which the backend may clamp).
 */
export interface ParsedTile {
  width: number;
  height: number;
  pixels: Uint8ClampedArray;
  /** True when the backend returned a zero-sized tile (document shrank/changed). */
  degenerate: boolean;
}

export function parseTilePayload(raw: ArrayBuffer | number[] | Uint8Array): ParsedTile {
  const bytes = raw instanceof Uint8Array
    ? raw
    : raw instanceof ArrayBuffer
    ? new Uint8Array(raw)
    : Uint8Array.from(raw);
  if (bytes.byteLength < 8) {
    throw new Error("Некорректный ответ тайла: нет заголовка размера");
  }
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const width = view.getUint32(0, true);
  const height = view.getUint32(4, true);
  const pixels = new Uint8ClampedArray(
    bytes.buffer,
    bytes.byteOffset + 8,
    bytes.byteLength - 8
  );
  if (width === 0 || height === 0) {
    return { width: 1, height: 1, pixels: new Uint8ClampedArray(4), degenerate: true };
  }
  if (pixels.byteLength !== width * height * 4) {
    throw new Error(
      `Некорректный тайл: ${pixels.byteLength} байт для ${width}x${height}`
    );
  }
  return { width, height, pixels, degenerate: false };
}

/** Build an `ImageData` for a parsed tile (uses the real dimensions). */
export function parsedTileToImageData(tile: ParsedTile): ImageData {
  return new ImageData(tile.pixels, tile.width, tile.height);
}
