// Gera public/og.png (1200 × 630), a imagem de compartilhamento. Rode depois de `npm run build`, com
// `npx vite preview --port 4190` no ar:  node scripts/capture-og.mjs http://127.0.0.1:4190
import { chromium } from '@playwright/test'

const base = process.argv[2]
const browser = await chromium.launch()
const page = await browser.newPage({ viewport: { width: 1200, height: 630 } })
await page.goto(`${base}/pc-ate-4000-reais`)
await page.evaluate(() => {
  const font = "'Archivo Variable', sans-serif"
  document.body.innerHTML = `
    <div style="position:fixed;inset:0;background:var(--paper);color:var(--ink);font-family:${font};display:flex;flex-direction:column;justify-content:center;padding:0 120px">
      <div style="position:absolute;inset:0 auto 0 0;width:64px;border-right:2px dashed var(--paper-line);background:radial-gradient(circle,var(--color-bg) 0 11px,transparent 12px) center 0/100% 63px repeat-y"></div>
      <div style="position:absolute;inset:0 0 0 auto;width:64px;border-left:2px dashed var(--paper-line);background:radial-gradient(circle,var(--color-bg) 0 11px,transparent 12px) center 0/100% 63px repeat-y"></div>
      <div style="position:absolute;inset:0 66px auto 66px;height:126px;background:var(--paper-band)"></div>
      <div style="position:absolute;inset:auto 66px 0 66px;height:126px;background:var(--paper-band)"></div>
      <img src="/apple-touch-icon.png" width="84" height="84" style="position:absolute;top:21px;left:120px;border-radius:14px" alt="">
      <div style="position:absolute;top:38px;left:226px;font-size:40px;font-weight:700">Montaê</div>
      <div style="font-size:124px;line-height:.98;font-weight:800;font-stretch:78%;letter-spacing:-.01em">O melhor PC que<br>cabe no seu bolso</div>
      <div style="position:absolute;bottom:38px;left:120px;font-size:34px">Diga o valor. A gente monta com preço e link das lojas.</div>
    </div>`
})
await page.evaluate(() => document.fonts.ready)
await page.waitForTimeout(400)
await page.screenshot({ path: 'public/og.png' })
await browser.close()
