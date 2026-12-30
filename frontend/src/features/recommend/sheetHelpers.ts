import type { BuildConfigOut } from '../../api/dto'
import { formatBRL } from '../../lib/money'
import type { SheetRow } from './pickSummary'

/**
 * O que fazer antes de pagar, conforme o que a folha tem: kit com risco, vendedor parceiro ou peça de fora do país.
 * Só passos que a pessoa consegue fazer; a lista vazia some da folha.
 */
export function beforePaying(rows: readonly SheetRow[], hasRisk: boolean): string[] {
  const offers = rows.flatMap((row) => (row.owned || row.boxed || row.kit === 'part' ? [] : [row.entry]))
  const partner = offers.some((entry) => entry?.prices.find((offer) => offer.id === entry.price_id)?.sold_by === 'partner')
  const imported = offers.some((entry) => (entry?.import_tax_cents ?? 0) > 0)
  return [
    partner || hasRisk ? 'Pague só pelo site da loja, nunca por PIX ou link mandado pelo vendedor.' : null,
    partner ? 'Olhe a nota e as avaliações recentes do vendedor no anúncio antes de comprar.' : null,
    hasRisk ? 'Grave um vídeo abrindo a caixa: ajuda se precisar devolver.' : null,
    hasRisk || partner || imported ? 'Comprou pela internet? Você tem 7 dias depois de receber para desistir, pelo Código de Defesa do Consumidor (art. 49).' : null,
    imported ? 'Peça que vem de fora demora mais e paga imposto na entrega ou no carrinho: confira o valor final antes de pagar.' : null,
    hasRisk ? 'Ao montar, ligue o PC na bancada antes de fechar o gabinete, para testar se tudo funciona.' : null,
  ].filter((item): item is string => item !== null)
}

/** O aviso "sem Windows 11" em língua de gente, quando o processador fica fora da lista da Microsoft. */
export function windowsNote(config: BuildConfigOut): string | null {
  const text = [config.cpu.notes ?? '', ...(config.kit?.risks ?? []), config.kit?.risk_summary ?? ''].join(' ')
  if (!/Windows 11/.test(text)) return null
  return 'Este processador não entra na lista do Windows 11. O Windows 10 recebe atualização de segurança grátis até 12/10/2027, para quem se inscreve no programa da Microsoft; depois disso, o Linux é gratuito e roda bem nesse PC. Alguns jogos com antitrapaça, como o Valorant, pedem recursos do Windows 11 (TPM 2.0 e inicialização segura).'
}

/** Link do WhatsApp com o resumo e o link fixo da lista, para mandar para quem vai ajudar a pagar ou montar. */
export function whatsappHref(title: string, totalCents: number | null, url: string): string {
  const shared = new URL(url)
  shared.searchParams.set('utm_source', 'whatsapp')
  shared.searchParams.set('utm_medium', 'compartilhar')
  const text = [`${title} no Montaê`, totalCents !== null ? `Total: ${formatBRL(totalCents)}` : null, shared.toString()].filter(Boolean).join('\n')
  return `https://wa.me/?${new URLSearchParams({ text })}`
}

/** Para quem vai estudar, trabalhar ou programar: o que muda no dia a dia com esta memória, e o sistema gratuito. */
export function workNote(config: BuildConfigOut): string {
  const ram = config.ram.reduce((sum, part) => sum + Number(part.specs.capacity_gb ?? 0), 0)
  const memory = ram >= 16 ? `Com ${ram} GB de RAM, dá para programar com navegador e editor abertos.` : `Com ${ram} GB de RAM, navegador, planilha e aula em vídeo vão bem. Para programar com muita coisa aberta, máquina virtual ou Docker, junte para chegar a 16 GB.`
  return `${memory} O Linux é gratuito e poupa a licença do Windows.`
}

/** E-mail pronto para avisar de um erro, com o endereço do PC. Sem formulário nem servidor. */
export function errorReportHref(email: string, title: string, url: string): string {
  const body = `O que está errado:\n\n\nPC: ${title}\n${url}`
  return `mailto:${email}?subject=${encodeURIComponent('Erro em um PC do Montaê')}&body=${encodeURIComponent(body)}`
}
