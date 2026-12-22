/** Regras da URL da API usadas pelo app e pelos guias estáticos, que são gerados fora do navegador. */

/** Sem barra no final. Vazia: mesma origem. */
export function normalizeApiBase(raw: string | undefined): string {
  return (raw ?? '').trim().replace(/\/+$/, '')
}

/** Rota do backend que registra o clique anônimo e redireciona (302) para a loja. */
export function offerUrl(apiBase: string, priceId: string): string {
  return `${apiBase}/r/${encodeURIComponent(priceId)}`
}
