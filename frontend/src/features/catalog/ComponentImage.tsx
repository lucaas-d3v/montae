import type { ComponentOut } from '../../api/dto'
import { illustrationFor } from './illustration'
import styles from './ComponentImage.module.css'

interface ComponentImageProps {
  component: Pick<ComponentOut, 'component_type' | 'specs' | 'pair_of'>
  size?: number
  className?: string
}

/**
 * Desenho próprio do tipo de peça. As fotos do catálogo vêm de páginas de lojas e não têm autorização de
 * redistribuição comprovada (pendência B6), então `image_url` não é exibido.
 */
export function ComponentImage({ component, size = 72, className }: ComponentImageProps) {
  const { file, subject } = illustrationFor(component)
  return (
    <img
      src={`/img/products/${file}.svg`}
      width={size}
      height={size}
      loading="lazy"
      decoding="async"
      alt={`Desenho genérico: ${subject}`}
      className={[styles.image, className].filter(Boolean).join(' ')}
    />
  )
}
