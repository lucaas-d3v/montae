# Montaê — UX Guide

## Fluxos principais
1. Montar por orçamento (iniciar por valor)
2. Montar manualmente escolhendo componentes

## Bancada de montagem
Elemento central: oito slots que acompanham o usuário nos fluxos de montagem e no catálogo. Fica em painel lateral no
desktop e em barra fixa inferior no celular e no tablet. Guardada em `sessionStorage`. Nunca afirma compatibilidade
quando o motor não avaliou a montagem.

## Princípios
- Permitir explorar sem criar conta quando possível
- Ações claras, feedback imediato
- Navegação previsível
- Evitar questionários longos/modais sem justificativa
- Iniciantes conseguem começar facilmente; experientes controlam detalhes
- Priorizar clareza em preços, compatibilidade e disponibilidade
- Considerar mercado brasileiro (BRL, lojas nacionais, orçamentos limitados)

## Estados a considerar
- Carregamento, vazio, erro
- Compatibilidade (confirmada/não confirmada/incompatível)
- Adequação da fonte (adequate_by_model/confirmed/unknown/insufficient)
- Financeiro (within_budget/over_budget/indeterminate)
- Recomendações vs revisão
