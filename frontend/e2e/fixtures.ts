import { test as base } from '@playwright/test'

export { expect } from '@playwright/test'

/**
 * Fixa o relógio do navegador no instante de referência do backend de teste (veja `playwright.config.ts`):
 * tela e motor julgam a validade dos preços no mesmo instante. Sem a variável, o relógio é o real.
 */
export const test = base.extend<{ referenceClock: void }>({
  referenceClock: [
    async ({ page }, use) => {
      const reference = process.env.E2E_REFERENCE_TIME
      if (reference) await page.clock.setFixedTime(new Date(reference))
      await use()
    },
    { auto: true },
  ],
})
