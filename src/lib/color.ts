export const toHex = (r: number, g: number, b: number) =>
  `#${[r, g, b]
    .map((channel) => channel.toString(16).padStart(2, "0"))
    .join("")}`;

export const rgba = (value: string, alphaOverride?: number) => {
  const hex = value.replace("#", "");
  if (hex.length === 8) {
    const a = parseInt(hex.slice(0, 2), 16);
    const r = parseInt(hex.slice(2, 4), 16);
    const g = parseInt(hex.slice(4, 6), 16);
    const b = parseInt(hex.slice(6, 8), 16);
    return `rgba(${r},${g},${b},${a / 255})`;
  }
  if (hex.length < 6) return `rgba(255,255,255,${(alphaOverride ?? 255) / 255})`;
  const r = parseInt(hex.slice(0, 2), 16);
  const g = parseInt(hex.slice(2, 4), 16);
  const b = parseInt(hex.slice(4, 6), 16);
  return `rgba(${r},${g},${b},${(alphaOverride ?? 255) / 255})`;
};
