// Deploys the PWA (bun run build:pwa → dist/) to bench.hissabeth.org as an
// assets-only Cloudflare Worker: `cf deploy ./dist`. See .github/workflows/bench.yml.
import { defineConfig } from 'cf/config';

export default defineConfig({
    worker: {
        name: 'hissabeth-bench',
        compatibilityDate: '2026-12-05',
        assets: {
            notFoundHandling: 'single-page-application',
        },
        domains: ['bench.hissabeth.org'],
    },
});
