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
| `--color-border-strong` | `#3A3E47` | Bordas de controles |
| `--color-text` | `#F5F5F5` | Texto principal |
| `--color-text-secondary` | `#A7ADB8` | Texto secundário |
| `--color-text-muted` | `#8E95A2` | Rótulos e texto de apoio |
| `--color-text-on-primary` | `#0F1115` | Texto sobre o cobre |
| `--color-primary` | `#B87333` | Ação primária, identidade, foco |
| `--color-primary-hover` | `#C98643` | Hover e links |
| `--color-primary-active` | `#A4662C` | Ação pressionada |
| `--color-success` | `#35C979` | Estado positivo comprovado |
| `--color-warning` | `#F2C14E` | Atenção, dado não confirmado |
| `--color-error` | `#F0616A` | Erro, incompatibilidade |
| `--color-info` | `#6AA9F4` | Informação, estimativa |

Cada cor de estado tem uma variante `-soft` para fundos. `--color-text-muted` foi clareado em relação à proposta inicial
(`#737A86`), que dava cerca de 4,3:1. Texto sobre cobre é escuro, porque branco não alcança 4,5:1.

## Demais tokens

- **Tipografia:** `--font-sans` e `--font-mono`, pilhas de sistema, sem fonte externa. Escala de `--text-xs` a `--text-3xl`.
- **Espaçamento:** `--space-1` a `--space-16`, base de 4 px.
- **Raios:** `--radius-sm` 4 px, `--radius-md` 6 px, `--radius-lg` 10 px, `--radius-pill`.
- **Sombras:** `--shadow-panel` e `--shadow-bar`, só em elementos flutuantes.
- **Foco:** `--ring`, em cobre, aplicado em `:focus-visible`.
- **Movimento:** `--duration-fast`, `--duration-base`, zerados com `prefers-reduced-motion`.
- **Layout:** `--container-max`, `--gutter`, `--header-height`, `--panel-width`, `--bar-height`, `--touch-target` (44 px).

## Pontos de quebra

| Largura | Comportamento |
| --- | --- |
| Abaixo de 768 px | Uma coluna, filtros recolhidos, navegação em duas linhas |
| Abaixo de 1024 px | Bancada em barra fixa inferior, com expansão |
| 1024 px ou mais | Bancada em painel lateral fixo |
