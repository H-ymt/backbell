import { bindings, defineConfig } from "cf/config";

export default defineConfig({
  worker: {
    name: "backbell",
    compatibilityDate: "2026-12-29",
    domains: ["backbell.h-ymt.dev"],
    env: {
      EMAIL: bindings.sendEmail(),
      // 公開リポジトリに宛先を載せないため、シークレットに置く
      CONTACT_TO: bindings.secret(),
      CONTACT_LIMIT: bindings.rateLimit({ namespace: "contact", simple: { limit: 3, period: 60 } }),
    },
  },
});
