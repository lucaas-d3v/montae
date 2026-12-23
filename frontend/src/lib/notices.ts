/**
 * Aviso de BIOS, para quem nunca abriu um PC. `null` quando a lista da placa não exige versão.
 * `bios_unlisted`: a placa aceita o processador, mas ninguém publica a partir de qual BIOS.
 * A placa que a pessoa já tem ela mesma confere; a que vai comprar, quem confirma é o vendedor.
 */
export function biosNotice(support: { min_bios: string | null; bios_unlisted: boolean } | null, boardOwned = false): string | null {
  if (support?.bios_unlisted) {
    return boardOwned
      ? 'O fabricante da sua placa-mãe diz que ela aceita este processador, mas não informa a versão da BIOS. Se ela for antiga, o PC pode não ligar até atualizar.'
      : 'O fabricante da placa-mãe não informa a partir de qual BIOS ela aceita este processador. Antes de comprar, pergunte ao vendedor se ela já liga com ele sem atualizar.'
  }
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

/** Aviso de PC para jogos sem placa de vídeo: a pessoa escolheu jogos e precisa saber o que esperar. */
export function noCardNotice(hasCard: boolean, work: boolean): string | null {
  return hasCard || work ? null : 'Este PC não tem placa de vídeo. Ele roda jogos leves e mais antigos, mas não os pesados.'
}

/** Aviso de placa de vídeo além do que o processador acompanha. Não é erro: o PC funciona. */
export function pairingNotice(outpaces: boolean, gpuName: string, cpuName: string, gpuOwned = false): string | null {
  if (!outpaces) return null
  return gpuOwned
    ? `Pela nossa nota de desempenho, o ${cpuName} não acompanha a sua ${gpuName} em jogos. O PC funciona, mas ela rende mais com um processador mais forte.`
    : `Pela nossa nota de desempenho, o ${cpuName} não acompanha a ${gpuName} em jogos. O PC funciona, mas parte do que você paga na placa não vira desempenho. Escolha um processador mais forte ou economize na placa de vídeo.`
}

/** Abaixo disso, o Windows 11 (que pede um disco de 64 GB, segundo a Microsoft) deixa pouco espaço para jogos. */
export const SMALL_STORAGE_GB = 240

/** Aviso de SSD pequeno. Só vale para o que a pessoa vai comprar: o que ela já tem, ela conhece. */
export function storageNotice(gb: number | null): string | null {
  if (gb === null || gb >= SMALL_STORAGE_GB) return null
  return `O SSD de ${gb} GB é pequeno. Cabem o Windows e alguns programas, mas um jogo grande já enche o resto. Se der, escolha um maior. Um segundo SSD também pode ficar para depois.`
}

/** Aviso de pouca memória em PC com placa de vídeo. Sem placa, os jogos que pedem 16 GB já não são o caso. */
export function ramNotice(gb: number | null, hasGpu: boolean): string | null {
  if (gb === null || gb >= 16 || !hasGpu) return null
  return `Com ${gb} GB de RAM, dá para jogos leves, mas muitos jogos novos pedem 16 GB. Confira se a placa-mãe tem encaixe para pôr mais memória depois.`
}

/** Aviso de placa que o fabricante já tirou da linha principal de drivers (`driver_support: legacy` na ficha). */
export function driverNotice(support: string | undefined, gpuName: string): string | null {
  if (support !== 'legacy') return null
  return `A ${gpuName} é de uma geração antiga: a AMD ainda corrige falhas do driver, mas não o ajusta mais para jogos novos.`
}
