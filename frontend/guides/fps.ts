/** "Quantos FPS cada placa faz": números medidos por quem testou, um quadro por fonte. */
import { FPS_PAGE, FPS_TESTS, type FpsTest } from '../src/lib/fps.ts'
import { dateBR, escapeHtml, type PartPage, type SearchPage } from './render.ts'

function card(test: FpsTest, names: ReadonlyMap<string, string>): string {
  const cards = test.ids.filter((id) => names.has(id))
  return `
      <section class="sheet" aria-label="${escapeHtml(test.card)}">
        <h2>${escapeHtml(test.card)}</h2>
        <table class="compare">
          <caption class="sr-only">FPS médio da ${escapeHtml(test.card)} em Full HD</caption>
          <thead><tr><th scope="col">Jogo</th><th scope="col">Qualidade</th><th scope="col">FPS médio</th></tr></thead>
          <tbody>${test.results.map((result) => `
            <tr><th scope="row">${escapeHtml(result.game)}</th><td>${escapeHtml(result.settings)}</td><td>${result.fps}</td></tr>`).join('')}
          </tbody>
        </table>${test.note ? `
        <p class="notice">${escapeHtml(test.note)}</p>` : ''}
        <p class="date">Medido em Full HD por ${[...new Set(test.results.map((result) => result.url))].map((url, index) => `<a href="${escapeHtml(url)}" target="_blank" rel="noopener">${index === 0 ? escapeHtml(test.source.name) : `página ${index + 1}`}<span class="sr-only"> (abre em nova aba)</span></a>`).join(' e ')}, em <time datetime="${test.source.published}">${dateBR(`${test.source.published}T12:00:00Z`)}</time>. ${escapeHtml(test.source.caveat)}</p>${cards.length > 0 ? `
        <p class="actions">${cards.map((id) => `<a class="cta" href="/montar/orcamento?pecas=${encodeURIComponent(id)}">Montar com a ${escapeHtml(names.get(id) ?? '')}</a>`).join('\n        ')}</p>` : ''}
      </section>`
}

const DESCRIPTION = 'FPS medido em jogos com RX 580, RTX 3060, RX 7600, RTX 4060 e RTX 5060 em Full HD, com a qualidade usada e o link de cada teste.'

export function fpsPage(parts: readonly PartPage[]): SearchPage {
  const names = new Map(parts.map((part) => [part.id, part.name]))
  return {
    slug: FPS_PAGE.slice(1),
    group: 'Qual comprar',
    label: 'FPS por placa de vídeo',
    title: 'Quantos FPS cada placa de vídeo faz',
    heading: 'Quantos FPS cada placa de vídeo faz',
    description: DESCRIPTION,
    updatedAt: '2026-12-23T00:00:00Z',
    parts: FPS_TESTS.flatMap((test) => test.ids),
    body: () => `
      <p>Os números são de quem testou, com o link de cada página. Nós não testamos as placas e não estimamos FPS. Com 60 FPS o jogo já roda liso na maioria dos monitores.</p>
      <p>Compare só as quatro placas mais novas entre si, porque elas passaram pelo mesmo teste. O da RX 580 usou outros jogos e qualidade mais baixa.</p>${FPS_TESTS.map((test) => card(test, names)).join('')}
      <h2>O que muda no seu PC</h2>
      <ul>
        <li><strong>Processador:</strong> em jogos competitivos, ele limita o FPS tanto quanto a placa.</li>
        <li><strong>DLSS e FSR em Qualidade:</strong> o jogo desenha em resolução menor e aumenta a imagem. Sem isso, o FPS é menor.</li>
        <li><strong>Atualizações:</strong> jogo e driver mudam o resultado com o tempo.</li>
      </ul>
      <h2>O que ficou de fora</h2>
      <p>Não achamos medição por jogo, com qualidade informada, para a RX 550 nem para o vídeo integrado do Ryzen 3 3200G e do Core i3-12100. Vários sites mostram números para eles sem dizer como mediram, e esses não usamos. Conte com jogos leves ou antigos, em qualidade baixa.</p>`,
  }
}
