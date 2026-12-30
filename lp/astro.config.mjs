import cloudflare from "@astrojs/cloudflare";
import { defineConfig } from "astro/config";
import { subsetFonts } from "./subset-fonts.mjs";

export default defineConfig({
  adapter: cloudflare({ imageService: "compile", prerenderEnvironment: "node" }),
  session: false,
  integrations: [{ name: "subset-fonts", hooks: { "astro:config:setup": subsetFonts } }],
  vite: {
    build: {
      // 小さいフォントを CSS に埋め込むと、最初の描画が遅れる
      assetsInlineLimit: (file) => (file.endsWith(".woff2") ? false : undefined),
    },
  },
});
