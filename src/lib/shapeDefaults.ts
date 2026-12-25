import type { ShapeStyle } from "../types";

/**
 * Default style for new shapes. The stroke is white so a freshly drawn bubble
 * cover-up blends into the page instead of arriving with a hard black outline.
 *
 * This is only the *default*: shapes already stored in a project keep whatever
 * `stroke` they were saved with, so old projects are unaffected.
 */
export const DEFAULT_SHAPE_STYLE: ShapeStyle = {
  fill: "#ffffff",
  stroke: "#ffffff",
  strokeWidth: 3,
  radius: 18,
  opacity: 1,
};
