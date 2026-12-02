/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        ink: "#0e1014",
        surface: "#151820",
        panel: "#1a1e27",
        panel2: "#212633",
        line: "#2b3240",
        muted: "#8b94a7",
        accent: "#7c9cff",
        accent2: "#b388ff",
      },
      fontFamily: {
        sans: ["Inter", "DejaVu Sans", "Segoe UI", "sans-serif"],
      },
    },
  },
  plugins: [],
};
