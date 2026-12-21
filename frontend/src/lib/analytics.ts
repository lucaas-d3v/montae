/**
 * Analytics sem cookie (Umami). Só existe quando as duas variáveis são definidas no build; sem elas,
 * nenhum script é carregado e nenhum evento sai do navegador.
 */
const SRC = import.meta.env.VITE_ANALYTICS_SRC
const WEBSITE_ID = import.meta.env.VITE_ANALYTICS_WEBSITE_ID

declare global {
  interface Window {
    umami?: { track: (name: string, data?: Record<string, string>) => void }
  }
}

export function startAnalytics(src: string | undefined = SRC, websiteId: string | undefined = WEBSITE_ID): void {
  if (!src || !websiteId) return
  const script = document.createElement('script')
  script.defer = true
  script.src = src
  script.dataset['websiteId'] = websiteId
  // A query leva orçamento e peças: fica fora do que é enviado.
  script.dataset['excludeSearch'] = 'true'
  script.dataset['doNotTrack'] = 'true'
  document.head.append(script)
}

function track(name: string, data: Record<string, string>): void {
  try {
    window.umami?.track(name, data)
  } catch {
    // Medição nunca interrompe a navegação.
  }
}

/** Faixa de R$ 1.000, para não enviar o valor digitado. */
export function budgetBand(cents: number): string {
  const thousand = Math.floor(cents / 100_000)
  return thousand >= 10 ? 'R$ 10.000 ou mais' : `R$ ${thousand}.000 a R$ ${thousand}.999`.replace('R$ 0.000 a R$ 0.999', 'até R$ 999')
}

export function trackRecommendation(budgetCents: number): void {
  track('recomendacao', { faixa: budgetBand(budgetCents) })
}

export function trackOffer(store: string, category: string): void {
  track('oferta', { loja: store, categoria: category })
}
