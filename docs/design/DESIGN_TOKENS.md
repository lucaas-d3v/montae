# Montaê — Design Tokens

Fonte única: `frontend/src/styles/tokens.css`. Este resumo não substitui o arquivo. Um teste em
`frontend/static-checks/tokens.test.ts` confere a paleta aprovada, o contraste e a ausência de cores literais fora dele.

## Cores

| Token | Valor | Uso |
| --- | --- | --- |
| `--color-bg` | `#0F1115` | Fundo principal |
| `--color-surface` | `#171A21` | Superfícies |
| `--color-surface-2` | `#1D2129` | Superfície elevada, botão secundário |
| `--color-surface-3` | `#232833` | Destaque de superfície |
| `--color-border` | `#2A2D34` | Bordas e separadores |
| `--color-border-strong` | `#3A3E47` | Bordas de botões e cartões |
| `--color-border-input` | `#707785` | Borda de campo, select e cartão de escolha (3,87:1 sobre surface, 1.4.11) |
| `--color-text` | `#F5F5F5` | Texto principal |
| `--color-text-secondary` | `#A7ADB8` | Texto secundário |
| `--color-text-muted` | `#8E95A2` | Rótulos e texto de apoio |
| `--color-text-on-primary` | `#0F1115` | Texto sobre o laranja |
| `--color-primary` | `#FF6A1F` | Ação primária, identidade, foco |
| `--color-primary-hover` | `#FF8443` | Hover e links |
| `--color-primary-active` | `#E4570F` | Ação pressionada |
| `--color-success` | `#35C979` | Estado positivo comprovado |
| `--color-warning` | `#F2C14E` | Atenção, dado não confirmado |
| `--color-error` | `#F0616A` | Erro, incompatibilidade |
| `--color-info` | `#6AA9F4` | Informação, estimativa |

Cada cor de estado tem uma variante `-soft` para fundos. `--color-text-muted` foi clareado em relação à proposta inicial
(`#737A86`), que dava cerca de 4,3:1. Texto sobre laranja é escuro, porque branco não alcança 4,5:1.

## Folha de orçamento

A montagem em destaque imita um orçamento de loja em formulário contínuo. É o elemento marcante do site; o resto fica
discreto. Só a folha usa estes tokens.

| Token | Valor | Uso |
| --- | --- | --- |
| `--paper` | `#F3F6F1` | Fundo da folha |
| `--paper-band` | `#E0EADF` | Faixa das linhas ímpares |
| `--paper-line` | `#AEBFAE` | Picote |
| `--ink` | `#17201A` | Texto e botões na folha |
| `--ink-soft` | `#46534A` | Texto de apoio na folha |
| `--ink-warning` | `#8A3B00` | Aviso na linha da peça |
| `--ink-accent` | `#A9440A` | O único laranja legível no papel (4,83:1 na faixa); `#FF6A1F` nunca é texto na folha |
| `--bar-1`, `--bar-2` | `#2C3930`, `#6E8073` | Barra que divide o total; o maior gasto fica laranja |

## Demais tokens

- **Tipografia:** `--font-sans` é Archivo (SIL OFL 1.1), servida pelo próprio site; `--width-display` condensa títulos e totais. `--font-mono` usa a pilha de sistema. Escala de `--text-xs` a `--text-3xl`; `--text-display` (título da Home) e `--text-total` (total da folha) são os dois tamanhos fluidos, com `--weight-black` (800) e `--leading-display`. `--tracking-caps` e o utilitário `.eyebrow` servem aos rótulos em caixa alta.
- **Espaçamento:** `--space-1` a `--space-16`, base de 4 px.
- **Raios:** `--radius-sm` 4 px, `--radius-md` 6 px, `--radius-lg` 10 px, `--radius-pill`.
- **Sombras:** `--shadow-panel` e `--shadow-bar`, só em elementos flutuantes.
- **Foco:** `--ring`, em laranja, aplicado em `:focus-visible`.
- **Movimento:** `--duration-fast`, `--duration-base`, zerados com `prefers-reduced-motion`.
- **Layout:** `--container-max`, `--gutter`, `--header-height` (e `--header-height-mobile`, usados no `scroll-padding-top`), `--panel-width`, `--bar-height`, `--touch-target` (44 px).

## Pontos de quebra

| Largura | Comportamento |
| --- | --- |
| Abaixo de 768 px | Uma coluna, filtros recolhidos, navegação em duas linhas |
| Abaixo de 1024 px | Bancada em barra fixa inferior, com expansão |
| 1024 px ou mais | Bancada em painel lateral fixo |
