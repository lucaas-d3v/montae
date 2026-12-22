import type { SVGProps } from 'react'

export type IconName =
  | 'check'
  | 'alert'
  | 'question'
  | 'block'
  | 'estimate'
  | 'info'
  | 'external'
  | 'search'
  | 'close'
  | 'chevron-down'
  | 'chevron-right'
  | 'arrow-right'
  | 'plus'
  | 'trash'
  | 'bench'
  | 'compare'
  | 'cpu'
  | 'motherboard'
  | 'ram'
  | 'storage'
  | 'gpu'
  | 'cooler'
  | 'printer'
  | 'case'
  | 'psu'
  | 'other'
  | 'clipboard'
  | 'share'

/** Ícones próprios, traçados a 24px. Decorativos por padrão (aria-hidden). */
const PATHS: Record<IconName, string> = {
  check: 'M5 12.5l4.2 4.2L19 7.5',
  alert: 'M12 3l10 18H2L12 3zm0 7v4m0 3h.01',
  question: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zm0-5h.01M9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.7.3-1 .9-1 1.7',
  block: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM5.6 5.6l12.8 12.8',
  estimate: 'M4 19h16M6 15l4-5 3 3 5-7M17 6h2v2',
  info: 'M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zm0-9v5m0-8h.01',
  external: 'M14 4h6v6M20 4l-9 9M19 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V6a1 1 0 0 1 1-1h5',
  search: 'M10.5 18a7.5 7.5 0 1 0 0-15 7.5 7.5 0 0 0 0 15zm10.5 3l-5-5',
  close: 'M6 6l12 12M18 6L6 18',
  'chevron-down': 'M6 9l6 6 6-6',
  'chevron-right': 'M9 6l6 6-6 6',
  'arrow-right': 'M4 12h16m-6-6l6 6-6 6',
  plus: 'M12 5v14M5 12h14',
  trash: 'M4 7h16M9 7V4h6v3m-7 4v6m4-6v6M6 7l1 13h10l1-13',
  bench: 'M3 10h18M5 10V7a2 2 0 0 1 2-2h10a2 2 0 0 1 2 2v3M4 10v9m16-9v9M8 14h8',
  compare: 'M4 5h6v14H4zM14 5h6v14h-6zM10 12h4',
  cpu: 'M8 8h8v8H8zM5 5h14v14H5zM9 2v3m6-3v3M9 19v3m6-3v3M2 9h3m-3 6h3m14-6h3m-3 6h3',
  motherboard: 'M3 4h18v16H3zM7 8h6v5H7zM15 8h3v9h-3M7 16h5',
  ram: 'M3 8h18v8H3zM7 8v8m4-8v8m4-8v8M6 16v3m4-3v3m4-3v3m4-3v3',
  storage: 'M4 6h16v12H4zM8 15h.01M4 12h16',
  gpu: 'M2 7h17v9H2zM19 9h3v5h-3M4 16v3h4v-3M10 11.5a2.5 2.5 0 1 0 5 0 2.5 2.5 0 0 0-5 0',
  printer: 'M7 9V3h10v6M7 17H4v-8h16v8h-3M7 14h10v7H7z',
  cooler: 'M12 12m-2.5 0a2.5 2.5 0 1 0 5 0 2.5 2.5 0 1 0-5 0M12 9.5V4m0 16v-5.5M9.5 12H4m16 0h-5.5M3 3h18v18H3z',
  case: 'M6 2h12v20H6zM9 6h6M9 9h6M12 16h.01',
  psu: 'M3 6h18v12H3zM12 12m-3 0a3 3 0 1 0 6 0 3 3 0 1 0-6 0M15 8h3v2h-3',
  other: 'M4 4h16v16H4zM8 12h8',
  clipboard: 'M8 5H5v16h14V5h-3M8 3h8v4H8zM8.5 12h7m-7 4h7',
  share: 'M12 15V3m0 0L7.5 7.5M12 3l4.500 4.500M5 13v7h14v-7',
}

export interface IconProps extends Omit<SVGProps<SVGSVGElement>, 'name'> {
  name: IconName
  size?: number
  /** Quando o ícone carrega significado sozinho, informe `title`; caso contrário fica decorativo. */
  title?: string
}

export function Icon({ name, size = 18, title, ...rest }: IconProps) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.8"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden={title ? undefined : true}
      role={title ? 'img' : undefined}
      focusable="false"
      {...rest}
    >
      {title ? <title>{title}</title> : null}
      <path d={PATHS[name]} />
    </svg>
  )
}
