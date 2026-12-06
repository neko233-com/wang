// Cloudflare deploy config for the static site.
// cf CLI 1.0 dropped legacy Pages; this deploys assets-only to a Worker and
// binds the custom domain. Keep the object literal free of imports so the
// config needs no local node_modules.
export default {
  worker: {
    name: "wang",
    compatibilityDate: "2026-12-01",
    domains: [{ hostname: "wang.neko233.com", production: true, previews: false }],
  },
};
