/**
 * Aviso de BIOS mínima, para quem nunca abriu um PC. `null` quando a lista da placa não exige versão.
 * A placa que a pessoa já tem ela mesma confere; a que vai comprar, quem confirma é o vendedor.
 */
export function biosNotice(support: { min_bios: string | null } | null, boardOwned = false): string | null {
  if (!support?.min_bios) return null
  const version = `a BIOS ${support.min_bios} ou mais nova`
  return boardOwned
    ? `Confira se a sua placa-mãe tem ${version}. Com uma versão antiga, o PC pode não ligar com este processador.`
    : `Antes de comprar, pergunte ao vendedor se a placa-mãe já vem com ${version}. Com uma versão antiga, o PC pode não ligar com este processador.`
}

/** Aviso de dois pentes iguais. O dobro do preço só vale se os dois saírem do mesmo anúncio. */
export function pairNotice(isPair: boolean, owned = false): string | null {
  if (owned || !isPair) return null
  return 'São dois pentes de memória iguais: ponha 2 unidades no carrinho, do mesmo anúncio, na mesma compra. Assim é mais provável que funcionem bem juntos, em dual channel. Confira no manual da placa-mãe em quais encaixes eles vão.'
}

/**
 * Aviso de placa de vídeo sem comprimento conferido. `null` quando não há o que conferir.
 * `limit.max_length_mm` é o limite do gabinete, quando a ficha dele informa.
 */
export function lengthNotice(limit: { max_length_mm: number | null } | null, gpuName: string, caseName: string, gpuOwned = false): string | null {
  if (!limit) return null
  const ask = gpuOwned ? `Meça o comprimento da sua ${gpuName}.` : `Antes de comprar, pergunte ao vendedor o comprimento da ${gpuName}.`
  return limit.max_length_mm === null
    ? `${ask} Não achamos quanto espaço o gabinete ${caseName} tem para ela.`
    : `${ask} ${gpuOwned ? 'O' : 'A loja não informa, e o'} gabinete ${caseName} aceita placa de até ${limit.max_length_mm} mm.`
}
