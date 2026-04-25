import { defineConfig } from 'vitest/config'

// Vitest: unit/integration tests for utils, components, and contexts.
// Playwright still owns end-to-end browser flows (frontend/e2e/*).
//
// Kept separate from vite.config.ts because the installed vite (8.x) and
// vitest (2.x) bring distinct copies of vite types — sharing one defineConfig
// fails the typecheck even though the runtime is fine.
export default defineConfig({
  test: {
    environment: 'jsdom',
    globals: true,
    setupFiles: ['./src/test/setup.ts'],
    css: false,
    include: ['src/**/*.{test,spec}.{ts,tsx}'],
    exclude: ['node_modules', 'dist', 'e2e', '**/*.e2e.*'],
    coverage: {
      provider: 'v8',
      reporter: ['text', 'lcov', 'html'],
      reportsDirectory: 'coverage',
      include: ['src/**/*.{ts,tsx}'],
      exclude: [
        'src/**/*.{test,spec}.{ts,tsx}',
        'src/test/**',
        'src/api/generated.ts',
        'src/main.tsx',
      ],
    },
  },
})
