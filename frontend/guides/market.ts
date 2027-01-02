/** Páginas que respondem a uma busca com o catálogo inteiro: placas de vídeo, PC gamer barato, vídeo integrado e trabalho. */
import { fpsFor, fpsText, FPS_PAGE } from '../src/lib/fps.ts'
import { formatBRL } from '../src/lib/money.ts'
import { buttonsNote, searchStores } from '../src/lib/storeSearch.ts'
import { listPath } from '../src/lib/url.ts'
import { searchName } from './comparison.ts'
import { dateBR, escapeHtml, newest, partItem, seenSince, type ComparedPart, type GuideBuild, type GuidePart, type GuidesData, type SearchPage } from './render.ts'

/** "janeiro de 2027", do preço mais novo da página: o título nunca promete um mês que os preços não têm. */
export function monthOf(iso: string): string {
  return new Intl.DateTimeFormat('pt-BR', { timeZone: 'America/Sao_Paulo', month: 'long', year: 'numeric' }).format(new Date(iso))
}
const yearOf = (iso: string) => monthOf(iso).slice(-4)

/** O mesmo chip vendido por marcas diferentes aparece uma vez, na oferta mais barata. A lista já vem por preço. */
export function byChip(cards: readonly ComparedPart[]): ComparedPart[] {
  return cards.filter((card, index) => cards.findIndex((other) => searchName(other.name) === searchName(card.name)) === index)
}

/** Abaixo disso a placa não melhora jogo que justifique o gasto (docs/DESEMPENHO.md). */
const PLAYS = 3
/** Placa para lançamento, com driver em dia. */
const MODERN = 8

const perPoint = (part: ComparedPart) => part.priceCents / part.tier
const best = (parts: readonly ComparedPart[]) => parts.reduce<ComparedPart | null>((top, part) => (top === null || perPoint(part) < perPoint(top) ? part : top), null)
const strongest = (parts: readonly ComparedPart[], limit: number) => parts.filter((part) => part.priceCents <= limit).reduce<ComparedPart | null>((top, part) => (top === null || part.tier > top.tier ? part : top), null)
const name = (part: ComparedPart) => searchName(part.name)
const oldest = (dates: readonly string[]) => dates.reduce((first, date) => (Date.parse(date) < Date.parse(first) ? date : first))
const dateLine = (dates: readonly string[]) => `<p class="date">Preços vistos a partir de <time datetime="${oldest(dates)}">${dateBR(oldest(dates))}</time>. Podem ter mudado, sujeitos à disponibilidade de estoque.</p>`
const pcList = (part: ComparedPart) => escapeHtml(listPath(part.pc.ids, [], null))
const pcParts = ({ pc }: ComparedPart) => [pc.cpu, pc.ram, pc.storage].join(', ')
const catalogLink = (part: ComparedPart) => `<a href="/catalogo/${encodeURIComponent(part.id)}">${escapeHtml(name(part))}</a>`

function table(caption: string, heads: [string, string, string], rows: [string, string, string][]): string {
  return `
        <table class="compare">
          <caption class="sr-only">${escapeHtml(caption)}</caption>
          <thead><tr>${heads.map((head) => (head === '' ? "<td></td>" : `<th scope="col">${head}</th>`)).join('')}</tr></thead>
          <tbody>${rows.map(([first, second, third]) => `
            <tr><th scope="row">${first}</th><td>${second}</td><td>${third}</td></tr>`).join('')}
          </tbody>
        </table>`
}

function cardsPage(cards: readonly ComparedPart[]): SearchPage {
  const chips = byChip(cards)
  const gaming = chips.filter((card) => card.tier >= PLAYS)
  const weak = chips.filter((card) => card.tier < PLAYS)
  const value = best(gaming)!
  const modern = best(gaming.filter((card) => card.tier >= MODERN))
  const dates = chips.map((card) => card.observedAt)
  const updatedAt = newest(dates)
  const title = `Melhor placa de vídeo custo-benefício em ${monthOf(updatedAt)}`
  const answer = `A ${name(value)} é a que mais rende por real: ${formatBRL(value.priceCents)}.${modern && modern !== value ? ` Para jogos novos, a melhor conta é a ${name(modern)}, por ${formatBRL(modern.priceCents)}.` : ''}`
  const ranges = [150_000, 250_000, 400_000].flatMap((limit) => {
    const pick = strongest(gaming, limit)
    if (!pick) return []
    const fps = fpsFor(pick.id)
    return [`<li><strong>Até ${formatBRL(limit).replace(',00', '')}:</strong> ${catalogLink(pick)}, por ${formatBRL(pick.priceCents)}. ${fps ? escapeHtml(fpsText(fps, pick.id).replace('A deste PC é', 'Esta é')) : 'Não achamos teste por jogo com a qualidade informada para ela.'}${pick.specs['driver_support'] === 'legacy' ? ' O fabricante só corrige falhas do driver dela, sem ajuste para jogo novo.' : ''}</li>`]
  })
  return {
    slug: 'melhor-placa-de-video-custo-beneficio',
    group: 'Qual comprar',
    label: 'Melhor placa de vídeo custo-benefício',
    title,
    heading: title,
    description: `${answer} ${seenSince(dates)}`,
    updatedAt,
    parts: chips.map((card) => card.id),
    list: gaming,
    body: (apiBase) => `
      <p>${escapeHtml(answer)} A conta é o preço dividido pela nossa nota, de 0 a 10.</p>
      <h2>A melhor até cada valor</h2>
      <ul>${ranges.join('')}</ul>
      <section class="sheet" aria-label="Placas de vídeo">
        <h2>Todas as placas, da mais barata à mais cara</h2>${table('Placas de vídeo: preço, nota e PC completo', ['Placa', 'Preço', 'PC completo'], chips.map((card) => [
          `${catalogLink(card)}<small>Nota ${card.tier}, ${card.specs['memory_gb'] ?? '?'} GB, fonte de ${card.specs['recommended_psu_watts'] ?? '?'} W</small>`,
          `${formatBRL(card.priceCents)}<small>${formatBRL(Math.round(perPoint(card)))} por ponto</small>`,
          `<a href="${pcList(card)}">${formatBRL(card.pc.totalCents)}</a><small>com ${escapeHtml(card.pc.cpu)}</small>`,
        ]))}
        <p class="buttons-note">${escapeHtml(buttonsNote(searchStores()))}</p>
        <ul class="parts">${gaming.map((card) => partItem(card, apiBase)).join('')}
        </ul>
        ${dateLine(dates)}
        <p class="actions"><a class="cta" href="/montar/orcamento?pecas=${encodeURIComponent(value.id)}">Montar com a ${escapeHtml(name(value))}</a></p>
      </section>
      <h2>O que olhar além do preço</h2>
      <ul>
        <li><strong>O PC inteiro.</strong> Placa mais forte pede processador e fonte melhores. Por isso a tabela mostra o total do PC mais barato que indicamos com cada uma.</li>
        <li><strong>A fonte.</strong> Confira a potência que o fabricante pede e se a sua fonte tem o conector da placa.</li>
        <li><strong>O tamanho.</strong> Meça o espaço no gabinete antes de comprar. O comprimento está na ficha de cada placa, quando a loja informa.</li>${weak.length > 0 ? `
        <li><strong>Placa fraca demais.</strong> ${weak.map((card) => `A ${catalogLink(card)}, por ${formatBRL(card.priceCents)},`).join(' ')} serve para dar imagem e para jogo leve. Para jogar, junte mais um pouco.</li>` : ''}
      </ul>
      <p>A nota é uma avaliação nossa, não um teste. <a href="${FPS_PAGE}">Veja os FPS medidos por placa</a> e <a href="/como-funciona">como a nota é feita</a>. Só entram placas em estoque nas lojas que acompanhamos: se um modelo não está aqui, não achamos oferta confiável dele.</p>`,
  }
}

function gamerPage(cards: readonly ComparedPart[], integrated: readonly ComparedPart[], data: GuidesData): SearchPage {
  const chips = byChip(cards).filter((card) => card.tier >= PLAYS).sort((left, right) => left.pc.totalCents - right.pc.totalCents)
  // Um PC mais caro com placa pior não é opção para ninguém.
  const ladder = chips.filter((card, index) => chips.slice(0, index).every((cheaper) => cheaper.tier < card.tier))
  const first = ladder[0]!
  const start = [...integrated].sort((left, right) => left.pc.totalCents - right.pc.totalCents)[0]
  const dates = [...ladder, ...(start ? [start] : [])].map((part) => part.observedAt)
  const updatedAt = newest(dates)
  const title = `PC gamer barato em ${yearOf(updatedAt)}: quanto custa montar`
  const answer = `Dá para montar um PC gamer com placa de vídeo a partir de ${formatBRL(first.pc.totalCents)}, com ${first.pc.cpu} e ${name(first)}.`
  const fps = fpsFor(first.id)
  return {
    slug: 'pc-gamer-barato',
    group: 'PC por valor',
    label: 'PC gamer barato',
    title,
    heading: title,
    description: `${answer} ${seenSince(dates)}`,
    updatedAt,
    parts: [...new Set(ladder.flatMap((card) => card.pc.ids))],
    list: ladder,
    body: (apiBase) => `
      <p>${escapeHtml(answer)}${start ? ` Sem placa de vídeo, começa em ${formatBRL(start.pc.totalCents)}, e dá para pôr a placa depois.` : ''} O valor é da torre completa, sem monitor, teclado e frete.</p>${fps ? `
      <p>${escapeHtml(fpsText(fps, first.id))} <a href="${FPS_PAGE}">Ver os testes</a>.</p>` : ''}
      <section class="sheet" aria-label="Quanto custa cada PC">
        <h2>Quanto custa, degrau por degrau</h2>${table('PC gamer mais barato com cada placa de vídeo', ['Placa de vídeo', 'PC completo', 'O resto do PC'], ladder.map((card) => [
          `${catalogLink(card)}<small>Nota ${card.tier} de 10</small>`,
          `<a href="${pcList(card)}">${formatBRL(card.pc.totalCents)}<span class="sr-only">: ver a lista com ${escapeHtml(name(card))}</span></a><small>placa: ${formatBRL(card.priceCents)}</small>`,
          escapeHtml(pcParts(card)),
        ]))}
        <p class="actions"><a class="cta" href="${pcList(first)}">Ver a lista do mais barato</a>
        <a class="cta" href="/montar/orcamento">Montar com o meu valor</a></p>
        <h3>Já tem o PC e quer só a placa?</h3>
        <p class="buttons-note">${escapeHtml(buttonsNote(searchStores()))}</p>
        <ul class="parts">${ladder.map((card) => partItem(card, apiBase)).join('')}
        </ul>
        ${dateLine(dates)}
      </section>
      <h2>Como gastar menos sem se arrepender</h2>
      <ul>${start ? `
        <li><strong>Comece sem placa.</strong> Um PC com ${escapeHtml(start.pc.cpu)} sai por <a href="${pcList(start)}">${formatBRL(start.pc.totalCents)}</a> e roda jogo leve no vídeo integrado. Antes de pôr uma placa, confira se a fonte dele aguenta.</li>` : ''}
        <li><strong>Não corte a fonte.</strong> Ela alimenta tudo. Nas nossas listas ela cobre o consumo estimado com 30% de folga.</li>
        <li><strong>Olhe a memória.</strong> Com 8 GB dá para jogo leve. Jogo novo pede 16 GB, e por isso os PCs com placa mais forte já vêm assim.</li>
        <li><strong>Desconfie do barato demais.</strong> Abaixo de ${formatBRL(start?.pc.totalCents ?? first.pc.totalCents)}, o que cabe são kits antigos com risco. Os guias desse valor dizem qual é o risco antes do preço.</li>
      </ul>
      <h2>Já sabe quanto quer gastar?</h2>
      <ul>${data.budgets.map(({ budgetCents, build }) => `
        <li><a href="/pc-ate-${budgetCents / 100}-reais">PC até ${formatBRL(budgetCents).replace(',00', '')}</a>: sai por ${formatBRL(build.totalCents)}${(build.kit?.risks.length ?? 0) > 0 ? ', com risco' : ''}</li>`).join('')}
      </ul>
      <p>Em dúvida entre montar e comprar montado? <a href="/pc-pronto-ou-montar">Compare com PC pronto</a>.</p>`,
  }
}

function integratedPage(cpus: readonly ComparedPart[]): SearchPage {
  const [first, ...others] = cpus
  const dates = cpus.map((cpu) => cpu.observedAt)
  const updatedAt = newest(dates)
  const title = `Processador com vídeo integrado: qual comprar em ${yearOf(updatedAt)}`
  const cheapestPc = [...cpus].sort((left, right) => left.pc.totalCents - right.pc.totalCents)[0]!
  const faster = others.find((cpu) => cpu.tier > first!.tier && cpu.pc.totalCents - cheapestPc.pc.totalCents <= 60_000)
  const answer = `O mais barato é o ${name(first!)}, por ${formatBRL(first!.priceCents)}: o PC inteiro sai por ${formatBRL(first!.pc.totalCents)}, sem placa de vídeo.${faster ? ` O ${name(faster)} é mais rápido na nossa classificação, e o PC com ele sai por ${formatBRL(faster.pc.totalCents)}.` : ''}`
  const ddr5 = cpus.filter((cpu) => /DDR5/.test(cpu.pc.ram))
  return {
    slug: 'processador-com-video-integrado',
    group: 'Qual comprar',
    label: 'Processador com vídeo integrado',
    title,
    heading: title,
    description: `O mais barato é o ${name(first!)}, por ${formatBRL(first!.priceCents)}, e o PC inteiro sai por ${formatBRL(first!.pc.totalCents)}. ${seenSince(dates)}`,
    updatedAt,
    parts: cpus.map((cpu) => cpu.id),
    list: [...cpus],
    body: (apiBase) => `
      <p>${escapeHtml(answer)}</p>
      <p>Vídeo integrado é a parte do processador que manda imagem para o monitor. Com ele, o PC liga e funciona sem placa de vídeo. Serve para estudo, trabalho, vídeo e jogo leve, e você pode pôr uma placa depois.</p>
      <section class="sheet" aria-label="Processadores com vídeo integrado">
        <h2>Preço do processador e do PC inteiro</h2>${table('Processadores com vídeo integrado: preço e PC completo', ['Modelo', 'Preço', 'PC completo'], cpus.map((cpu) => [
          `${catalogLink(cpu)}<small>Nota ${cpu.tier}, ${cpu.specs['cores']} núcleos e ${cpu.specs['threads']} threads</small>`,
          formatBRL(cpu.priceCents),
          `<a href="${pcList(cpu)}">${formatBRL(cpu.pc.totalCents)}</a><small>${escapeHtml(cpu.pc.ram)}</small>`,
        ]))}
        <p class="buttons-note">${escapeHtml(buttonsNote(searchStores()))}</p>
        <ul class="parts">${cpus.map((cpu) => partItem(cpu, apiBase)).join('')}
        </ul>
        ${dateLine(dates)}
        <p class="actions"><a class="cta" href="/montar/orcamento?pecas=${encodeURIComponent(first!.id)}">Montar com o ${escapeHtml(name(first!))}</a></p>
      </section>
      <h2>Antes de escolher</h2>
      <ul>
        <li><strong>Leia o nome até o fim.</strong> Nos Intel Core, a letra F quer dizer sem vídeo: o Core i3-12100 tem, o i3-12100F não. Nos Ryzen, o 5500 não tem, apesar do nome parecido com outros que têm.</li>
        <li><strong>A memória ajuda o vídeo.</strong> O vídeo integrado usa a memória do PC. Dois pentes iguais costumam render mais que um só.</li>${ddr5.length > 0 ? `
        <li><strong>O processador não é a conta toda.</strong> ${escapeHtml(new Intl.ListFormat('pt-BR').format(ddr5.map(name)))} ${ddr5.length > 1 ? 'pedem' : 'pede'} placa-mãe e memória DDR5, e é isso que faz o PC passar de ${formatBRL(Math.min(...ddr5.map((cpu) => cpu.pc.totalCents)))}.</li>` : ''}
        <li><strong>Para jogar de verdade, conte com uma placa.</strong> Não achamos teste confiável, jogo a jogo, do vídeo destes processadores, então não prometemos FPS. <a href="/pc-gamer-barato">Veja quanto custa o PC com placa</a>.</li>
      </ul>
      <p>A nota é do processador, não do vídeo dele. <a href="/como-funciona">Veja como ela é feita</a>.</p>`,
  }
}

/** "Que fonte serve na RTX 4060?": a potência que o fabricante pede e a fonte mais barata daqui que a alcança. */
function psuPage(cards: readonly ComparedPart[], psus: GuidesData['psus']): SearchPage {
  const rows = byChip(cards).flatMap((card) => {
    const watts = Number(card.specs['recommended_psu_watts'])
    const psu = psus.find((option) => option.watts >= watts)
    return watts > 0 && psu ? [{ card, watts, psu }] : []
  })
  // Quem procura por fonte quase sempre cita uma placa atual: a resposta curta é dela.
  const main = rows.filter(({ card }) => card.tier >= MODERN)
  const needs = Math.max(...main.map(({ watts }) => watts))
  const pick = psus.find((option) => option.watts >= needs)!
  const names = new Intl.ListFormat('pt-BR', { type: 'conjunction' }).format(main.map(({ card }) => name(card)))
  const shown = psus.filter((option) => rows.some(({ psu }) => psu.id === option.id))
  const dates = shown.map((psu) => psu.observedAt)
  const answer = `Para ${names}, os fabricantes pedem ${needs} W. A fonte mais barata que achamos com essa potência é a ${pick.name}, por ${formatBRL(pick.priceCents)}.`
  const title = 'Qual fonte comprar para a sua placa de vídeo'
  return {
    slug: 'fonte-para-placa-de-video',
    group: 'Qual comprar',
    label: 'Fonte para cada placa de vídeo',
    title,
    heading: title,
    description: `${names}: fonte de ${needs} W. A mais barata que achamos custa ${formatBRL(pick.priceCents)}. ${seenSince(dates)}`,
    updatedAt: newest(dates),
    parts: [...new Set([...rows.map(({ card }) => card.id), ...shown.map((psu) => psu.id)])],
    list: shown,
    body: (apiBase) => `
      <p>${escapeHtml(answer)}</p>
      <section class="sheet" aria-label="Fonte para cada placa">
        <h2>A potência que cada placa pede</h2>${table('Placa de vídeo, potência pedida e fonte mais barata que serve', ['Placa', 'Fonte pedida', 'A mais barata daqui'], rows.map(({ card, watts, psu }) => [
          `${catalogLink(card)}<small>consome ${card.specs['power_draw_watts'] ?? '?'} W</small>`,
          `${watts} W`,
          `<a href="/catalogo/${encodeURIComponent(psu.id)}">${escapeHtml(psu.name)}</a><small>${formatBRL(psu.priceCents)}</small>`,
        ]))}
        <p class="buttons-note">${escapeHtml(buttonsNote(searchStores()))}</p>
        <ul class="parts">${shown.map((psu) => partItem(psu, apiBase)).join('')}
        </ul>
        ${dateLine(dates)}
        <p class="actions"><a class="cta" href="/montar/orcamento?pecas=${encodeURIComponent(pick.id)}">Montar com a ${escapeHtml(pick.name)}</a></p>
      </section>
      <h2>Por que pedem tanto se a placa consome pouco</h2>
      <p>O número do fabricante conta o PC inteiro, com um processador mais forte que o seu e folga para picos. Por isso uma placa de ${escapeHtml(main[0]!.card.specs['power_draw_watts'] ?? '150')} W pede fonte de ${needs} W. Seguir esse número é o caminho seguro: nas listas do Montaê, a fonte precisa atender a ele e ao consumo estimado com 30% de folga.</p>
      <h2>O que conferir antes de comprar</h2>
      <ul>
        <li><strong>O conector da placa.</strong> Veja na ficha da placa se ela pede um cabo de 6 ou 8 pinos e se a fonte traz esse cabo. Não use adaptador de Molex ou SATA para alimentar a placa.</li>
        <li><strong>Potência real.</strong> Fonte sem marca costuma anunciar mais do que entrega. O selo 80 Plus mede eficiência, não qualidade, mas é um primeiro filtro.</li>
        <li><strong>O tamanho.</strong> Gabinete pequeno pode não aceitar fonte ATX comum. Meça o espaço.</li>
        <li><strong>Já tem uma fonte?</strong> A etiqueta dela diz a potência. Se for de um PC pronto antigo, confira também quantos watts ela entrega em 12 V.</li>
      </ul>
      <p>Não sabe qual placa escolher? <a href="/melhor-placa-de-video-custo-beneficio">Compare o preço e a nota de cada uma</a>.</p>`,
  }
}

/** Números publicados, com a página. Conferidos em 02/01/2027. */
const XEON_BENCH = {
  url: 'https://technical.city/en/cpu/Xeon-E5-2650-v4-vs-Ryzen-5-5500',
  source: 'Technical City',
  rows: [
    ['Um núcleo (Geekbench 5)', 661, 1871],
    ['Todos os núcleos (Geekbench 5)', 3070, 7632],
    ['Todos os núcleos (PassMark)', 13180, 19251],
  ] as const,
}
const thousands = (value: number) => new Intl.NumberFormat('pt-BR').format(value)

function xeonPage({ kit, rival, memory }: NonNullable<GuidesData['xeon']>): SearchPage {
  const all = [...kit, ...rival, memory]
  const sum = (parts: readonly GuidePart[]) => parts.reduce((total, part) => total + part.priceCents, memory.priceCents)
  const [cheap, modern] = [sum(kit), sum(rival)]
  const dates = all.map((part) => part.observedAt)
  const gap = modern - cheap
  const [xeonCpu, xeonBoard] = [kit[0]!, kit[1]!]
  const [rivalCpu, rivalBoard] = [rival[0]!, rival[1]!]
  const title = `Kit Xeon X99 vale a pena em ${yearOf(newest(dates))}?`
  const answer = gap > 0
    ? `Para a maioria, não. Por ${formatBRL(gap)} a mais na base, o ${rivalCpu.name} é quase três vezes mais rápido por núcleo e ganha também na soma de todos. O Xeon só compensa para quem quer gastar o mínimo e aceita os riscos.`
    : `Não: o ${rivalCpu.name} é quase três vezes mais rápido por núcleo e a base com ele custa ${gap === 0 ? 'o mesmo' : `${formatBRL(-gap)} a menos`}.`
  const cell = (part: GuidePart) => `${escapeHtml(part.name)}<small>${formatBRL(part.priceCents)}</small>`
  const line = (label: string, left: string, right: string): [string, string, string] => [label, left, right]
  return {
    slug: 'kit-xeon-vale-a-pena',
    group: 'Qual comprar',
    label: 'Kit Xeon X99 vale a pena?',
    title,
    heading: title,
    description: `Processador, placa-mãe e 16 GB: com Xeon, ${formatBRL(cheap)}; com ${rivalCpu.name}, ${formatBRL(modern)}. ${seenSince(dates)} Veja testes e riscos.`,
    updatedAt: newest(dates),
    parts: all.map((part) => part.id),
    list: all,
    body: (apiBase) => `
      <p>${escapeHtml(answer)}</p>
      <section class="sheet" aria-label="Xeon e Ryzen lado a lado">
        <h2>A conta com a mesma memória</h2>${table(`${xeonCpu.name} e ${rivalCpu.name}: preço e testes`, ['', escapeHtml(xeonCpu.name.replace('E5-2650', 'E5 2650')), escapeHtml(rivalCpu.name)], [
          line('Processador', cell(xeonCpu), cell(rivalCpu)),
          line('Placa-mãe', cell(xeonBoard), cell(rivalBoard)),
          line('Memória', cell(memory), cell(memory)),
          line('Base do PC', `<strong>${formatBRL(cheap)}</strong>`, `<strong>${formatBRL(modern)}</strong>`),
          line('Cooler', 'Compre à parte, para soquete LGA 2011-3', 'Vem na caixa'),
          ...XEON_BENCH.rows.map(([label, left, right]) => line(`${label}<small>maior é melhor</small>`, thousands(left), thousands(right))),
          line('Consumo do processador', '105 W', '65 W'),
          line('Vídeo integrado', 'Não, precisa de placa', 'Não, precisa de placa'),
        ])}
        <p class="date">Testes publicados pelo <a href="${XEON_BENCH.url}" target="_blank" rel="noopener">${XEON_BENCH.source}<span class="sr-only"> (abre em nova aba)</span></a>, vistos em 02/01/2027. Nós não testamos as peças.</p>
        <p class="buttons-note">${escapeHtml(buttonsNote(searchStores()))}</p>
        <ul class="parts">${all.map((part) => partItem(part, apiBase)).join('')}
        </ul>
        ${dateLine(dates)}
        <p class="actions"><a class="cta" href="/montar/orcamento?pecas=${encodeURIComponent(rivalCpu.id)}">Montar com o ${escapeHtml(rivalCpu.name)}</a></p>
      </section>
      <h2>Por que o número de núcleos engana</h2>
      <p>O Xeon E5-2650 v4 é um processador de servidor de 2016, com 12 núcleos. Jogo e programa comum usam poucos núcleos por vez, e cada núcleo dele é lento. Os 12 só aparecem em tarefa que se divide bem, como converter vídeo ou rodar várias máquinas virtuais, e mesmo somando todos ele fica atrás nos testes acima.</p>
      <h2>Os riscos do kit</h2>
      <ul>
        <li><strong>Peça usada.</strong> O processador saiu de linha. O que se vende quase sempre veio de servidor, e muito anúncio não diz isso.</li>
        <li><strong>Placa-mãe de marca pequena.</strong> Não achamos lista de processadores nem de BIOS do fabricante, então o Montaê não confirma que ela funciona com este Xeon. Peça ao vendedor uma foto do modelo ligado.</li>
        <li><strong>Importação.</strong> Se o envio é do exterior, somam imposto e prazo. O preço do Xeon aqui já inclui o imposto estimado, quando o anúncio é de fora.</li>
        <li><strong>Sem próximo passo.</strong> O soquete não recebe processador novo. No AM4 do Ryzen, dá para trocar só o processador depois.</li>
      </ul>
      <h2>Quando ainda faz sentido</h2>
      <p>Se você quer um servidor em casa, máquinas virtuais ou muita memória barata, e aceita os riscos, a diferença de preço pode pagar. Se é para jogar ou estudar, <a href="/pc-gamer-barato">veja quanto custa um PC gamer com peça nova</a> ou <a href="/pc-para-trabalho-e-estudo">um PC para trabalho e estudo</a>.</p>`,
  }
}

function workSection(build: GuideBuild, apiBase: string): string {
  const named = (type: string) => build.parts.find((part) => part.type === type)?.name ?? ''
  return `
      <section class="sheet" aria-label="${escapeHtml(named('cpu'))} com ${build.ramGb} GB">
        <h2>${escapeHtml(named('cpu'))} com ${build.ramGb} GB de memória</h2>
        <p class="buttons-note">${escapeHtml(buttonsNote(searchStores()))}</p>
        <ul class="parts">${build.parts.map((part) => partItem(part, apiBase)).join('')}
        </ul>
        <p class="total"><span>Total</span> <strong>${formatBRL(build.totalCents)}</strong></p>
        ${dateLine(build.parts.map((part) => part.observedAt))}
        <p><a class="cta" href="${escapeHtml(listPath(build.parts.map((part) => part.id), [], null, { pix: false, safe: false, work: true }))}">Ver esta lista com os preços de agora</a></p>
      </section>`
}

function workPage(work: GuidesData['work']): SearchPage {
  const builds = work.map(({ build }) => build)
  const [light, full] = [builds[0]!, builds.at(-1)!]
  const cpu = (build: GuideBuild) => build.parts.find((part) => part.type === 'cpu')!.name
  const dates = builds.flatMap((build) => build.parts.map((part) => part.observedAt))
  const title = 'PC para trabalho e estudo: o que comprar e quanto custa'
  const answer = `Um PC novo para estudar e trabalhar sai por ${formatBRL(light.totalCents)}, com ${cpu(light)}, ${light.ramGb} GB de memória e SSD de ${light.storageGb} GB.${full !== light ? ` Com ${full.ramGb} GB e ${cpu(full)}, ${formatBRL(full.totalCents)}.` : ''}`
  return {
    slug: 'pc-para-trabalho-e-estudo',
    group: 'PC por valor',
    label: 'PC para trabalho e estudo',
    title,
    heading: title,
    description: `Um PC novo para estudar e trabalhar sai por ${formatBRL(light.totalCents)}${full !== light ? `, ou ${formatBRL(full.totalCents)} com ${full.ramGb} GB de memória` : ''}. ${seenSince(dates)}`,
    updatedAt: newest(dates),
    parts: [...new Set(builds.flatMap((build) => build.parts.map((part) => part.id)))],
    list: full.parts,
    body: (apiBase) => `
      <p>${escapeHtml(answer)} Nos dois, o vídeo é do processador: para planilha, aula e navegador, placa de vídeo é dinheiro parado.</p>${builds.map((build) => workSection(build, apiBase)).join('')}
      <h2>Qual dos dois serve para você</h2>
      <ul>
        <li><strong>${light.ramGb} GB de memória:</strong> navegador, planilha, texto, aula e reunião por vídeo.</li>${full.ramGb > light.ramGb ? `
        <li><strong>${full.ramGb} GB de memória:</strong> muitas abas abertas, programação e imagem. Para máquina virtual ou Docker, comece por aqui.</li>` : ''}
        <li><strong>Edição de vídeo, 3D e CAD:</strong> esses programas usam placa de vídeo. <a href="/montar/orcamento">Monte com o seu valor</a> no modo de jogos, que conta a placa.</li>
      </ul>
      <h2>O que falta na conta</h2>
      <p>Monitor, teclado, mouse, câmera para reunião e Wi-Fi não entram no total. <a href="/acessorios-para-pc">Veja o que olhar em cada um</a>. O Windows também é à parte, e o Linux é gratuito.</p>
      <p>Vai comprar para empresa ou escola? Peça nota fiscal ao vendedor antes de fechar: nem todo anúncio de marketplace diz se ele emite.</p>`,
  }
}

export function marketPages(data: GuidesData): SearchPage[] {
  return [
    ...(data.cards.some((card) => card.tier >= PLAYS) ? [gamerPage(data.cards, data.integrated, data)] : []),
    ...(data.work.length > 0 ? [workPage(data.work)] : []),
    ...(data.cards.some((card) => card.tier >= PLAYS) ? [cardsPage(data.cards)] : []),
    ...(data.integrated.length > 0 ? [integratedPage(data.integrated)] : []),
    ...(data.psus.length > 0 && data.cards.some((card) => card.tier >= MODERN) ? [psuPage(data.cards, data.psus)] : []),
    ...(data.xeon ? [xeonPage(data.xeon)] : []),
  ]
}
