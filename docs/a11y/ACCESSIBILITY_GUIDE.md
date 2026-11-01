# Montaê — Accessibility Guide (WCAG 2.2 AA)

## Checklist
- [ ] Contraste adequado (texto normal >= 4.5:1, texto grande >= 3:1)
- [ ] Navegação completa por teclado, foco visível
- [ ] Semântica HTML correta
- [ ] Labels em inputs, mensagens de erro associadas
- [ ] Estados não dependem apenas de cor
- [ ] Áreas interativas >= 44x44px quando prático
- [ ] Texto alternativo adequado
- [ ] Hierarquia de títulos lógica
- [ ] Suporte a redução de movimento (`prefers-reduced-motion`)
- [ ] Leitores de tela testáveis
- [ ] Evitar elementos clicáveis não-semânticos

## Verificação
`frontend/e2e/visual-a11y.spec.ts` roda axe (WCAG 2.0, 2.1 e 2.2, níveis A e AA) em 14 telas e estados, nas larguras 360,
768, 1024 e 1440 px. `frontend/static-checks/tokens.test.ts` confere o contraste dos tokens. O axe não cobre tudo: um
leitor de tela real ainda não foi usado, e essa passada manual segue recomendada.

## Notas
- Verde comunica sucesso/compatibilidade positiva
- Não usar divs clicáveis no lugar de botões/links sem semântica/teclado
- Priorizar acessibilidade desde o início
