---
name: montae-design
description: Direção de design, design system e processo de design do frontend Montaê (React + Vite). Use quando for implementar ou revisar telas, componentes, tokens, estados, hierarquia visual, responsividade ou acessibilidade da interface.
---

# Montaê Design

## Identidade do produto
- Plataforma brasileira (<https://montae.onrender.com>) de montagem e recomendação de PCs.
- Público: iniciantes (não conhecem termos técnicos) e usuários experientes.
- Dois fluxos principais: (1) montar por orçamento; (2) montar manualmente por componentes.
- Tom de comunicação: acessível, técnico mas legível, com personalidade brasileira.

## Direção visual
- Moderna, limpa, técnica e acessível; personalidade própria, não template genérico.
- Uma ideia forte por tela; o resto discreto.
- Evitar: gradientes gratuitos, glow excessivo, glassmorphism indiscriminado, bordas em tudo,
  animações sem propósito, RGB gamer exagerado, emojis como ícones, dashboards administrativos
  genéricos, estética de template AI, textos de preenchimento genéricos.

## Tokens obrigatórios (fonte: docs/design/DESIGN_TOKENS.md)
- `--color-bg: #0F1115`, `--color-surface: #171A21`, `--color-border: #2A2D34`
- `--color-primary: #FF6A1F` (laranja do logo), `--color-text: #F5F5F5`, `--color-text-secondary: #A7ADB8`
- `--color-success: #35C979` (somente estados positivos comprovados).
- Identidade só escura; fonte dos tokens em `frontend/src/styles/tokens.css`.
- Espaçamento modular, escala tipográfica, radius, sombras e breakpoints definidos em tokens;
  nunca valores mágicos soltos no CSS.

## Tipografia e hierarquia
- Archivo, servida pelo próprio site, e fonte monoespaçada de sistema para dados técnicos; escala deliberada.
- Line length < 80 caracteres; line-height confortável; sentence case; pesos intencionais.
- Hierarquia visual clara; um H1 por página; títulos descritivos.

## Processo de design
1. Planejar: plano de tokens + direção (cores, tipo, layout; ASCII wireframe quando ajudar).
2. Revisar o plano contra o design brief antes de codificar.
3. Implementar com tokens, estados (loading/error/empty/success), foco visível, reduced motion.
4. Auto-crítica com evidências (screenshot quando o ambiente permitir); recuar decoração que não serve.

## Checklist de qualidade visual
- [ ] Paleta Montaê respeitada em todas as telas.
- [ ] Contraste WCAG 2.2 AA (texto normal >= 4.5:1, texto grande >= 3:1).
- [ ] Foco visível, navegação por teclado completa.
- [ ] Estados não dependem apenas de cor.
- [ ] Responsivo: mobile, tablet, desktop, ultrawide; sem overflow horizontal.
- [ ] `prefers-reduced-motion` respeitado.
- [ ] Sem dados fictícios; preços reais do catálogo; BRL em centavos inteiros via `lib/money.ts`.

## Referências
- `docs/design/DESIGN_BRIEF_MONTAE.md`, `docs/design/DESIGN_TOKENS.md`, `docs/ux/UX_GUIDE_MONTAE.md`,
  `docs/a11y/ACCESSIBILITY_GUIDE.md`, `docs/frontend/FRONTEND_ARCHITECTURE_GUIDE.md`,
  `docs/process/WORKFLOW_FRONTEND.md`, `docs/API_CONTRACT.md`.
- Skill complementar: `frontend-design` (direção visual distintiva) e `web-design-guidelines` (auditoria).
- Metodologia base: Frontend Design skill oficial da Anthropic (adaptação).
