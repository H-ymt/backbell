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
      // namespace は整数の文字列でないと、公開時に拒否される
      CONTACT_LIMIT: bindings.rateLimit({ namespace: "1001", simple: { limit: 3, period: 60 } }),
    },
  },
});
