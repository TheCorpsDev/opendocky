import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  // il compressore di Vite non conosce "::picker(select)::-webkit-scrollbar"; qui pochi KB non contano
  build: { cssMinify: false },
  server: { port: 1420, strictPort: true },
});
