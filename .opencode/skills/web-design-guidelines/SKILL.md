---
name: web-design-guidelines
description: Auditar e revisar código de interface web em busca de conformidade com as Web Interface Guidelines (acessibilidade, UX, performance, tipografia, navegação, etc.). Use quando solicitado para revisar UI, auditar design, checar acessibilidade ou validar UX.
metadata:
  author: vercel
  version: "1.0.0"
---

# Web Design Guidelines (Vercel)

Revisar arquivos de interface contra as Web Interface Guidelines.

## Como funciona
1. Buscar as guidelines mais recentes: `https://raw.githubusercontent.com/vercel-labs/web-interface-guidelines/main/command.md`
2. Ler os arquivos/padrões solicitados.
3. Checar contra todas as regras.
4. Emitir achados no formato terse `arquivo:linha` descrito nas guidelines.

## Como aplicar ao Montaê
- Alvo de acessibilidade: WCAG 2.2 AA (contraste, foco, teclado, semântica, labels, leitores de tela).
- Verificar tokens do Montaê (`--color-*`) e não valores mágicos.
- Estados de UI: loading, error, empty, success; feedback imediato; mensagens de erro claras.
- Responsividade e performance web (Core Web Vitals, imagens, fontes, JS).
- Internacionalização/BR: `Intl.NumberFormat('pt-BR')`, `Intl.DateTimeFormat`, locale pt-BR.

## Notas de uso
- Não reescrever estilos sem evidência; findings devem ser acionáveis e priorizados.
- Complementa a skill `montae-design` (implementação) com regras de auditoria.
- Source: vercel-labs/web-interface-guidelines (MIT).
