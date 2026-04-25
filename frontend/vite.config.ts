import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// Vitest config lives in vitest.config.ts (separate file works around a
// vite/vitest type-resolution clash when vite 8.x and vitest 2.x bring
// independent copies of vite types).
export default defineConfig({
  plugins: [react()],
  build: {
    rollupOptions: {
      output: {
        manualChunks(id) {
          if (id.includes('node_modules/react') || id.includes('node_modules/react-dom') || id.includes('node_modules/react-router-dom')) {
            return 'react-core';
          }
          if (id.includes('node_modules/@tanstack/react-query')) {
            return 'react-query';
          }
          if (id.includes('node_modules/framer-motion') || id.includes('node_modules/lucide-react') || id.includes('node_modules/react-markdown')) {
            return 'ui-vendor';
          }
        }
      }
    }
  },
})
