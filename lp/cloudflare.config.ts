import { defineConfig } from "cf/config";

export default defineConfig({
  worker: {
    name: "backbell",
    compatibilityDate: "2026-12-29",
    domains: ["backbell.h-ymt.dev"],
  },
});
