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
