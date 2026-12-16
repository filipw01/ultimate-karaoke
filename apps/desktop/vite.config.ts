import { defineConfig } from "vite";
import solid from "@solidjs/vite-plugin";

export default defineConfig({
  // SOLID_DEV=1: Solid's development build in the bundle, with its warnings
  plugins: [solid({ dev: process.env.SOLID_DEV ? true : undefined })],
  clearScreen: false,
  build: { target: "safari18", outDir: "dist" },
});
