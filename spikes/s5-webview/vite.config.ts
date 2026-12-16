import { defineConfig } from "vite";
import solid from "@solidjs/vite-plugin";

export default defineConfig({
  plugins: [solid()],
  clearScreen: false,
  build: { target: "safari18", outDir: "dist" },
});
