import { bindings, defineConfig } from "cf/config";

export default defineConfig({
  worker: {
    name: "backbell",
    compatibilityDate: "2026-12-29",
    domains: ["backbell.h-ymt.dev"],
    env: {
      DOWNLOADS: bindings.r2({ name: "backbell-downloads" }),
      EMAIL: bindings.sendEmail(),
      CONTACT_TO: bindings.secret(),
      CONTACT_LIMIT: bindings.rateLimit({ namespace: "1001", simple: { limit: 3, period: 60 } }),
    },
  },
});
