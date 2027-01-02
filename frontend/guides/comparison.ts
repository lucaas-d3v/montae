/** "RTX 4060 ou RX 7600": as duas peças lado a lado e quanto sai o PC inteiro com cada uma. */
import type { ComponentType } from '../src/api/dto.ts'
import { offerUrl } from '../src/api/offerUrl.ts'
import { formatBRL } from '../src/lib/money.ts'
import { dateBR, escapeHtml, newest, seenSince, shopButtons, type ComparedPart, type GuidesData, type SearchPage } from './render.ts'

type Pair = [ComparedPart, ComparedPart]

/** Nome que a pessoa pesquisa: sem a marca da placa nem os 8 GB, que são o comum. */
export function searchName(name: string): string {
  return name.replace(/^(Vinik|Kinology|PCYES|INNO3D) /, '').replace(/ 8 GB$/, '')
}

const the = (part: ComparedPart) => `${part.type === 'gpu' ? 'a' : 'o'} ${searchName(part.name)}`
const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1)

const SPECS: Record<string, [key: string, label: string, unit: string][]> = {
  gpu: [
    ['memory_gb', 'Memória', ' GB'],
    ['memory_type', 'Tipo de memória', ''],
    ['power_draw_watts', 'Consumo', ' W'],
    ['recommended_psu_watts', 'Fonte pedida pelo fabricante', ' W'],
    ['length_mm', 'Comprimento', ' mm'],
  ],
  cpu: [
    ['cores', 'Núcleos', ''],
    ['threads', 'Threads', ''],
    ['turbo_clock_ghz', 'Velocidade máxima', ' GHz'],
    ['cache_mb', 'Cache L3', ' MB'],
    ['memory_types', 'Memória', ''],
    ['integrated_graphics', 'Vídeo integrado', ''],
  ],
}

function specValue(part: ComparedPart, key: string, unit: string): string {
  const value = part.specs[key]
  if (value === undefined) return 'A loja não informa'
  if (key === 'integrated_graphics') return value === 'yes' ? 'Sim' : 'Não, precisa de placa de vídeo'
  return `${value.replace('.', ',')}${unit}`
}

/** Até isto a mais, a peça mais rápida é a resposta. É uma escolha nossa. */
const SMALL_GAP_PERCENT = 10

/** A frase que responde à busca. Desempenho é a nossa classificação, nunca um número de teste. */
export function verdict([left, right]: Pair): string {
  const [faster, slower] = left.tier >= right.tier ? [left, right] : [right, left]
  const [cheaper, dearer] = left.priceCents <= right.priceCents ? [left, right] : [right, left]
  const gap = formatBRL(dearer.priceCents - cheaper.priceCents)
  const more = left.type === 'gpu' ? 'mais rápida' : 'mais rápido'
  if (left.tier === right.tier) return `${left.type === 'gpu' ? 'As duas' : 'Os dois'} ficam no mesmo nível na nossa classificação. ${capital(the(cheaper))} custa ${gap} a menos.`
  // Sem vídeo integrado, o processador mais barato pode dar no PC mais caro: a resposta depende da placa.
  if (left.type === 'cpu' && faster.pc.gpu !== null && slower.pc.gpu === null) return `Vai ter placa de vídeo? ${capital(the(faster))} é ${more} na nossa classificação${faster === cheaper ? ` e custa ${gap} a menos` : `, por ${gap} a mais`}. Sem placa, escolha ${the(slower)}, que tem vídeo integrado.`
  if (faster === cheaper) return `Compre ${the(faster)}: na nossa classificação, é ${more} do que ${the(slower)} e ainda custa ${gap} a menos.`
  // Diferença pequena não justifica a peça mais lenta: a página precisa dizer qual comprar.
  if ((dearer.priceCents - cheaper.priceCents) * 100 <= slower.priceCents * SMALL_GAP_PERCENT) return `Compre ${the(faster)}: na nossa classificação, é ${more}, e custa só ${gap} a mais que ${the(slower)}.`
  return `${capital(the(faster))} é ${more} na nossa classificação, e ${the(slower)} custa ${gap} a menos.`
}

/** Uma loja pode dar um desconto muito maior no PIX e inverter ou aumentar a diferença. */
export function pixGap([left, right]: Pair): string | null {
  const pix = (part: ComparedPart) => part.pixPriceCents ?? part.priceCents
  const [cheaper, dearer] = pix(left) <= pix(right) ? [left, right] : [right, left]
  const gap = pix(dearer) - pix(cheaper)
  const normal = dearer.priceCents - cheaper.priceCents
  if (Math.abs(gap - normal) < 5_000) return null
  return `No PIX, ${the(cheaper)} custa ${formatBRL(gap)} a menos.`
}

/** O preço da peça engana quando ela obriga a comprar outra: a conta que vale é a do PC inteiro. */
export function wholePc([left, right]: Pair): string {
  const [cheaper, dearer] = left.pc.totalCents <= right.pc.totalCents ? [left, right] : [right, left]
  const gap = dearer.pc.totalCents - cheaper.pc.totalCents
  const same = Math.abs(dearer.priceCents - cheaper.priceCents - gap) < 100
  const base = gap === 0
    ? `O PC mais barato que indicamos sai pelo mesmo valor com qualquer das duas peças: ${formatBRL(cheaper.pc.totalCents)}.`
    : `O PC mais barato que indicamos com ${the(cheaper)} sai por ${formatBRL(cheaper.pc.totalCents)}. Com ${the(dearer)}, ${formatBRL(dearer.pc.totalCents)}.`
  const needsCard = left.type === 'cpu' ? [left, right].find((part) => part.pc.gpu !== null) : undefined
  const other = needsCard === left ? right : left
  if (needsCard && other.pc.gpu === null) return `${base} ${capital(the(needsCard))} não tem vídeo integrado, então a conta dele já inclui uma ${needsCard.pc.gpu}.`
  return gap !== 0 && !same ? `${base} A diferença não é só a da peça, porque as outras também mudam.` : base
}

/** O que "indicamos" exige, para a pessoa não achar que dá para gastar menos sem perder nada. */
export function minimum(pair: Pair): string {
  const card = pair.some((part) => part.pc.gpu !== null && part.pc.ramGb >= 16) ? ', e placa de vídeo atual vai com 16 GB de memória RAM' : ''
  return `Todo PC daqui tem SSD de pelo menos 240 GB${card}.`
}

function column(part: ComparedPart): string {
  return `<th scope="col">${escapeHtml(searchName(part.name))}</th>`
}

function row(label: string, cells: [string, string]): string {
  return `
            <tr><th scope="row">${label}</th><td>${cells[0]}</td><td>${cells[1]}</td></tr>`
}

function linked(text: string): string {
  const [before = '', url] = text.split(/(https:\/\/\S+)$/)
  return url ? `${escapeHtml(before)}<a href="${escapeHtml(url)}" target="_blank" rel="noopener">fonte<span class="sr-only"> (abre em nova aba)</span></a>` : escapeHtml(before)
}

function body(pair: Pair, apiBase: string): string {
  const cells = (cell: (part: ComparedPart) => string): [string, string] => [cell(pair[0]), cell(pair[1])]
  const observed = pair.map((part) => part.observedAt).reduce((first, date) => (Date.parse(date) < Date.parse(first) ? date : first))
  const names = pair.map((part) => escapeHtml(searchName(part.name)))
  const specs = (SPECS[pair[0].type] ?? []).filter(([key]) => pair.some((part) => part.specs[key] !== undefined))
  return `
      <p>${escapeHtml([verdict(pair), pixGap(pair)].filter((text) => text !== null).join(' '))}</p>
      <p>${escapeHtml(wholePc(pair))} ${minimum(pair)}</p>
      <section class="sheet" aria-label="Comparação">
        <h2>Lado a lado</h2>
        <table class="compare">
          <caption class="sr-only">${names.join(' e ')}: preço, ficha e PC completo</caption>
          <thead><tr><td></td>${pair.map(column).join('')}</tr></thead>
          <tbody>${row('Preço', cells((part) => `${formatBRL(part.priceCents)}<small>${part.pixPriceCents !== null && part.pixPriceCents < part.priceCents ? `${formatBRL(part.pixPriceCents)} no PIX` : 'sem preço de PIX menor'}</small>`))}${row('Nossa nota<small>de 0 a 10, entre as peças do site</small>', cells((part) => String(part.tier)))}${specs.map(([key, label, unit]) => row(label, cells((part) => escapeHtml(specValue(part, key, unit))))).join('')}${row('PC completo<small>o mais barato que indicamos</small>', cells((part) => `${formatBRL(part.pc.totalCents)}<small>${escapeHtml([part.pc.cpu, part.pc.gpu ?? 'vídeo integrado', part.pc.ram, part.pc.storage].join(', '))}</small>`))}${row('Modelo', cells((part) => `<a href="/catalogo/${encodeURIComponent(part.id)}">Ver ficha</a>`))}${row('Loja', cells((part) => `<a href="${escapeHtml(offerUrl(apiBase, part.priceId))}" class="store" target="_blank" rel="sponsored noopener"><span class="sr-only">Preço </span>visto na ${escapeHtml(part.store)}<span class="sr-only">: ${escapeHtml(part.name)} (abre em nova aba)</span></a>`))}${row('Procurar<small>com link de afiliado</small>', cells((part) => shopButtons(part.type as ComponentType, part.name, { ...part, apiBase })))}
          </tbody>
        </table>
        <p class="date">Preços vistos a partir de <time datetime="${observed}">${dateBR(observed)}</time>. Podem ter mudado, sujeitos à disponibilidade de estoque.</p>
        <p class="actions">${pair.map((part, index) => `<a class="cta" href="/montar/orcamento?pecas=${encodeURIComponent(part.id)}">Montar com ${pair[0].type === 'gpu' ? 'a' : 'o'} ${names[index]}</a>`).join('\n        ')}</p>
      </section>
      <h2>Em que a nota se baseia</h2>
      <ul>${pair.map((part, index) => `
        <li><strong>${names[index]}:</strong> ${linked(part.basis)}${/https:\/\/\S+$/.test(part.basis) ? '' : '.'}</li>`).join('')}
      </ul>
      <p>É uma avaliação nossa para jogos e uso geral, não um teste. A distância entre dois números é aproximada.${pair.every((part) => part.specs['integrated_graphics'] === 'yes') ? ' Ela é do processador: não comparamos o vídeo integrado dos dois.' : ''} <a href="/como-funciona">Veja como funciona</a>.</p>`
}

export function comparisonPages(data: GuidesData): SearchPage[] {
  return data.comparisons.map((pair) => {
    const [left, right] = [searchName(pair[0].name), searchName(pair[1].name)]
    const slug = (name: string) => name.toLowerCase().replace(/[^a-z0-9]+/g, '-')
    return {
      slug: `comparar-${slug(left)}-e-${slug(right)}`,
      group: 'Qual comprar',
      label: `${left} ou ${right}`,
      title: `${left} ou ${right}: qual comprar?`,
      heading: `${left} ou ${right}: qual comprar?`,
      description: `${verdict(pair)} ${seenSince(pair.map((part) => part.observedAt))} Veja preço, ficha e quanto sai o PC inteiro com cada peça.`,
      updatedAt: newest(pair.map((part) => part.observedAt)),
      parts: pair.map((part) => part.id),
      body: (apiBase: string) => body(pair, apiBase),
    }
  })
}
