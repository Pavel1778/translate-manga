/** @type {import('tailwindcss').Config} */
const token = (name) => `rgb(var(${name}) / <alpha-value>)`;

export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        ink: token("--c-ink"),
        surface: token("--c-surface"),
        panel: token("--c-panel"),
        panel2: token("--c-panel2"),
        line: token("--c-line"),
        muted: token("--c-muted"),
        accent: token("--c-accent"),
        accent2: token("--c-accent2"),
        body: token("--c-body"),
        canvas: token("--c-canvas"),
        field: token("--c-field"),
      },
      fontFamily: {
        sans: ["Inter", "DejaVu Sans", "Segoe UI", "sans-serif"],
      },
    },
  },
  plugins: [],
};
