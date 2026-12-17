import { defineConfig } from "vite";
import solid from "@solidjs/vite-plugin";

export default defineConfig({
  // SOLID_DEV=1: Solid's development build in the bundle, with its warnings
  plugins: [solid({ dev: process.env.SOLID_DEV ? true : undefined })],
  // The editor comes from packages/, which has a Solid of its own: two would not see each other
  resolve: { dedupe: ["solid-js", "@solidjs/web"] },
  clearScreen: false,
  build: {
    target: "safari18",
    outDir: "dist",
    // The DJ's window and the singers' displays
    rollupOptions: { input: ["index.html", "display.html"] },
  },
});
