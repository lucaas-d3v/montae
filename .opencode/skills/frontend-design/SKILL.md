---
name: frontend-design
description: Direção visual distintiva para interfaces web (tipografia, cor, layout, motion). Use quando for definir a direção estética de uma tela, escolher tipografia/paleta/composição ou evitar designs genéricos/templated.
license: Apache-2.0
---

# Frontend Design

Abordagem de design para interfaces com identidade própria, não templates genéricos.

## Fonte e uso
- Skill oficial: Anthropic — Frontend Design (adaptação para o Montaê).
- Complementa a skill `montae-design` (regras e tokens do produto).

## Princípios
1. **Fundamentar no assunto**: contexto do produto/audiente orienta escolhas estéticas.
2. **Deliberação**: escolhas opiniáveis sobre cor, tipografia e layout; uma ideia forte por tela.
3. **Planejar antes de codificar**: plano com tokens (cores, tipo, layout) + ASCII wireframe.
4. **Revisar o plano contra o brief** antes de escrever código; o brief vence.
5. **Restrição**: boldar em um só lugar; corte decoração que não serve.

## Anti-patterns (templates genéricos)
- Fundos cream/quente com serif display + terracota (padrão default).
- Preto + acento verde ácido/vermelho-vermelho.
- Broadsheet layout, hairline rules, zero radius, colunas densas.
- SaaS-card kit: cards idênticos, um radius, sombras iguais, gradient washes decorativas.
- Eyebrow ALL-CAPS, meta strings com middle dots, labels 'WORD — fragment', mono para labels.
- Gradient washes, glow, glassmorphism, bordas em tudo.

## Implementação
- CSS selector specificity cuidadosa (evitar classes que se cancelam).
- Motion: apenas quando funcional; `prefers-reduced-motion`; sem animação decorativa pesada.

## Escrita
- Copy é conteúdo de design; voz conversacional, sentence case, CTA que descreve ação ("Salvar", não "Enviar").
- Erros não apologetizam; vazios são convites à ação.

## Referência
- Adaptação para o Montaê: tokens oficiais em `docs/design/DESIGN_TOKENS.md`; direção em `docs/design/DESIGN_BRIEF_MONTAE.md`.
