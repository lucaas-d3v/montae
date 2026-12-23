/** "PC pronto ou montar": PCs prontos de uma loja contra as mesmas peças principais compradas separadas. */
import { countSellers } from '../src/lib/extras.ts'
import { formatBRL } from '../src/lib/money.ts'
import { listPath } from '../src/lib/url.ts'
import { dateBR, escapeHtml, newest, seenSince, type GuidesData, type ReadyMade, type SearchPage } from './render.ts'

/** Abaixo disso, a economia no PIX não paga o trabalho de montar nem os fretes a mais. É uma escolha nossa, dita na página. */
const WORTH_BUILDING_PERCENT = 10

const saved = (build: ReadyMade) => build.pix_cents - build.parts.pix_cents
const percent = (build: ReadyMade) => Math.round((saved(build) * 100) / build.pix_cents)

/** Montar só ganha com economia que compense e sem kit de risco. */
export function buildingWins(build: ReadyMade): boolean {
  return build.parts.risk === null && saved(build) * 100 >= build.pix_cents * WORTH_BUILDING_PERCENT
}

/** O nome curto do PC, pelas peças: "Ryzen 5 5500F com RX 580 8 GB". */
function heading(build: ReadyMade): string {
  return `${build.cpu} ${build.gpu ? `com ${build.gpu.replace('Husky Alpha ', '')}` : 'sem placa de vídeo'}`
}

export function readyVerdict(build: ReadyMade): string {
  const cents = saved(build)
  if (cents <= 0) return `Compre o pronto: ele custa ${cents === 0 ? 'o mesmo' : `${formatBRL(-cents)} a menos`} no PIX e já vem montado.`
  const gap = `Por peças sai ${formatBRL(cents)} a menos no PIX (${percent(build)}%), antes do frete`
  if (build.parts.risk !== null) return `Prefira o pronto. ${gap}, mas o kit tem risco: ${build.parts.risk}.`
  return buildingWins(build) ? `Montar compensa. ${gap}.` : `Prefira o pronto. ${gap}: é pouco para o trabalho de montar.`
}

const row = (label: string, ready: string, parts: string) => `
            <tr><th scope="row">${label}</th><td>${ready}</td><td>${parts}</td></tr>`

function section(build: ReadyMade): string {
  const { parts } = build
  const sellers = countSellers(parts.offers)
  const title = escapeHtml(heading(build))
  const text = (value: string | null) => escapeHtml(value ?? 'Vídeo do processador')
  return `
      <section class="sheet" aria-label="${title}">
        <h2>${title}</h2>
        <p><strong>${escapeHtml(readyVerdict(build))}</strong></p>
        <table class="compare">
          <caption class="sr-only">${title}: PC pronto e por peças</caption>
          <thead><tr><td></td><th scope="col">Pronto</th><th scope="col">Por peças</th></tr></thead>
          <tbody>${row('No PIX', formatBRL(build.pix_cents), formatBRL(parts.pix_cents))}${row('Processador', text(build.cpu), text(parts.cpu))}${row('Placa de vídeo', text(build.gpu), text(parts.gpu))}${row('Placa-mãe', text(build.motherboard), text(parts.motherboard))}${row('Memória', text(build.ram), text(parts.ram))}${row('SSD', text(build.storage), text(parts.storage))}${row('Fonte', text(build.psu), text(parts.psu))}${row('Compra', `1 vendedor: ${escapeHtml(build.store)}`, `${sellers.exact ? '' : 'pelo menos '}${sellers.count} ${sellers.count === 1 ? 'vendedor' : 'vendedores'}`)}${row('Montagem', 'Vem montado', 'Você monta ou paga alguém')}
          </tbody>
        </table>
        <p class="date">PC pronto visto em <time datetime="${build.observed_at}">${dateBR(build.observed_at)}</time>; peças, a partir de <time datetime="${parts.observed_at}">${dateBR(parts.observed_at)}</time>. Os preços podem ter mudado.</p>
        <p class="actions"><a class="cta" href="${escapeHtml(listPath(parts.ids, [], null, { pix: true, safe: parts.safe, work: false }))}">Ver a lista por peças</a>
        <a class="store" href="${escapeHtml(build.url)}" target="_blank" rel="noopener">Ver o pronto na ${escapeHtml(build.store)}<span class="sr-only"> (abre em nova aba)</span></a></p>
      </section>`
}

function summary(builds: readonly ReadyMade[]): string {
  const wins = builds.filter(buildingWins)
  if (wins.length === 0) return `Nos ${builds.length} PCs que comparamos, o pronto foi a melhor compra.`
  const best = wins.reduce((top, build) => (saved(build) > saved(top) ? build : top))
  return `Montar compensou em ${wins.length} dos ${builds.length} PCs que comparamos, com até ${formatBRL(saved(best))} a menos no PIX.${wins.length < builds.length ? ` ${builds.length - wins.length === 1 ? 'No outro' : 'Nos outros'}, o pronto foi melhor negócio.` : ''}`
}

function body(builds: readonly ReadyMade[]): string {
  return `
      <p>${escapeHtml(summary(builds))} Comparamos PCs vendidos pela própria KaBuM! com as mesmas peças principais compradas separadas.</p>${builds.map(section).join('')}
      <h2>Antes de decidir</h2>
      <ul>
        <li><strong>As peças não são idênticas.</strong> Processador, placa de vídeo e quantidade de memória são equivalentes. Placa-mãe, fonte, cooler e gabinete mudam. Nos PCs sem placa de vídeo, a fonte do pronto é mais forte que a da nossa lista: se pensa em pôr uma placa depois, isso conta.</li>
        <li><strong>O frete fica de fora dos dois.</strong> No pronto é um só. Por peças, costuma ser um por vendedor.</li>
        <li><strong>Garantia.</strong> A KaBuM! lista um prazo para cada peça também no pronto, mas é uma loja só para resolver. Por peças, você fala com cada vendedor e descobre sozinho qual peça falhou.</li>
        <li><strong>Marca pode mudar.</strong> A KaBuM! avisa que marcas e modelos do pronto variam com o estoque. Confira também se ele vem com Windows.</li>
      </ul>
      <p>Dizemos que montar compensa quando economiza ${WORTH_BUILDING_PERCENT}% ou mais no PIX e a lista não leva kit de risco. É uma escolha nossa: se você nunca montou e não quer aprender, o pronto pode valer mesmo com diferença maior.</p>
      <p><a href="/como-montar-pc">Veja como é montar um PC</a> antes de escolher.</p>`
}

export function readyMadePages({ readyMade }: GuidesData): SearchPage[] {
  if (readyMade.length === 0) return []
  return [{
    slug: 'pc-pronto-ou-montar',
    group: 'Qual comprar',
    label: 'PC pronto ou montar',
    title: 'PC pronto ou montar: qual sai mais barato?',
    heading: 'PC pronto ou montar: qual sai mais barato?',
    description: `${summary(readyMade)} ${seenSince(readyMade.flatMap((build) => [build.observed_at, build.parts.observed_at]))}`,
    updatedAt: newest(readyMade.flatMap((build) => [build.observed_at, build.parts.observed_at])),
    parts: [...new Set(readyMade.flatMap((build) => build.parts.ids))],
    body: () => body(readyMade),
  }]
}
