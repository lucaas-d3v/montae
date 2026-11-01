import styles from './BenchSchematic.module.css'

/** Vista de cima de um PC: os oito slots da bancada ligados por trilhas de cobre. */
export function BenchSchematic() {
  return (
    <svg
      className={styles.schematic}
      viewBox="0 0 560 420"
      role="img"
      aria-label="Esquema de um PC visto de cima com os oito slots da bancada: processador, placa-mãe, memória RAM, armazenamento, placa de vídeo, cooler, gabinete e fonte"
    >
      <rect className={styles.case} x="8" y="8" width="544" height="404" rx="14" />
      <text className={styles.label} x="26" y="34">
        GABINETE
      </text>

      <rect className={styles.board} x="26" y="46" width="372" height="256" rx="8" />
      <text className={styles.label} x="40" y="290">
        PLACA-MÃE
      </text>

      <rect className={styles.slotPrimary} x="64" y="72" width="112" height="106" rx="6" />
      <rect className={styles.die} x="96" y="98" width="48" height="48" rx="3" />
      <text className={styles.label} x="120" y="167" textAnchor="middle">
        PROCESSADOR
      </text>

      <g className={styles.ram}>
        <rect x="218" y="72" width="11" height="106" rx="2" />
        <rect x="237" y="72" width="11" height="106" rx="2" />
        <rect x="256" y="72" width="11" height="106" rx="2" />
        <rect x="275" y="72" width="11" height="106" rx="2" />
      </g>
      <text className={styles.label} x="218" y="194">
        MEMÓRIA RAM
      </text>

      <rect className={styles.slot} x="56" y="212" width="304" height="56" rx="6" />
      <circle className={styles.fan} cx="108" cy="240" r="19" />
      <circle className={styles.fan} cx="164" cy="240" r="19" />
      <text className={styles.label} x="204" y="244">
        PLACA DE VÍDEO
      </text>

      <rect className={styles.slot} x="418" y="30" width="118" height="100" rx="6" />
      <circle className={styles.fan} cx="477" cy="72" r="28" />
      <circle className={styles.hub} cx="477" cy="72" r="6" />
      <text className={styles.label} x="477" y="122" textAnchor="middle">
        COOLER
      </text>

      <rect className={styles.slot} x="418" y="150" width="118" height="84" rx="6" />
      <path className={styles.fan} d="M432 196h90M432 208h90" />
      <text className={styles.label} x="477" y="180" textAnchor="middle">
        ARMAZENAMENTO
      </text>

      <rect className={styles.slot} x="30" y="322" width="200" height="74" rx="6" />
      <circle className={styles.fan} cx="72" cy="359" r="24" />
      <circle className={styles.hub} cx="72" cy="359" r="5" />
      <text className={styles.label} x="112" y="363">
        FONTE
      </text>

      <g className={styles.traces}>
        <path d="M176 98h42M176 125h42M176 152h42" />
        <path d="M120 178v34" />
        <path d="M360 240h40a10 10 0 0 0 10-10v-22a8 8 0 0 1 8-8" />
        <path d="M150 72V62a8 8 0 0 1 8-8h252a8 8 0 0 1 8 8v2" />
        <path d="M130 322v-20" />
        <path d="M230 356h62a8 8 0 0 0 8-8v-46" />
      </g>
      <g className={styles.pads}>
        <circle cx="218" cy="98" r="3" />
        <circle cx="218" cy="125" r="3" />
        <circle cx="218" cy="152" r="3" />
        <circle cx="120" cy="212" r="3" />
        <circle cx="418" cy="200" r="3" />
        <circle cx="418" cy="64" r="3" />
        <circle cx="130" cy="302" r="3" />
        <circle cx="300" cy="302" r="3" />
      </g>
    </svg>
  )
}
