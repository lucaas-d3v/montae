import react from '@vitejs/plugin-react'
import { defineConfig } from 'vitest/config'
import { guideLinksPlugin } from './guides/links.ts'

export default defineConfig({
  plugins: [react(), guideLinksPlugin()],
  test: {
    environment: 'jsdom',
    setupFiles: ['./src/test/setup.ts'],
    include: ['src/**/*.test.ts', 'src/**/*.test.tsx', 'static-checks/**/*.test.ts'],
    css: { modules: { classNameStrategy: 'non-scoped' } },
  },
})
