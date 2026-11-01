# Montaê — MCP Setup Guide

## Configuração global (~/.config/opencode/opencode.json)
- rea (local, npx rea-agents@6.7.0) - reverse engineering (já configurado)
- context7 (remote) - documentação atualizada
- gh_grep (remote, mcp.grep.app) - busca de exemplos
- playwright (local) - automação browser

## Configuração projeto (opencode.json)
- playwright (local) - já presente

## Quando usar
- Context7: consultar docs de libs/frameworks antes de implementar
- Playwright: validar UI/responsividade/acessibilidade em browser
- gh_grep: procurar padrões/código real
- rea: apenas quando investigar binários/shipped artifacts

## Verificação
- Ferramentas devem aparecer no ambiente quando conectadas
- Playwright precisa ambiente browser funcional para verificação prática
- Não commitar chaves/tokens

## Status
- context7 (remote): configurado e **conectado** (docs atualizadas de libs/frameworks).
- gh_grep (remote): configurado e **conectado** (busca de exemplos no GitHub).
- playwright (local, `--browser chromium`): configurado e **operacional** em 2026-10-27
  (Chromium instalado em `/home/lucas/.cache/ms-playwright`; navegação validada com sucesso).
- rea (local): configurado e **conectado** (reverse engineering).

## Notas
- Servidores remotos podem requerer rede; locais dependem de npx/node.
- Sempre verificar estado real da conexão no ambiente (`opencode mcp list`).
- Playwright precisa ambiente browser funcional para verificação prática; instalar com
  `npx playwright install chromium` (ou `npx @playwright/mcp install-browser`) quando necessário.
- Não commitar chaves/tokens.

## Ferramentas por MCP
- Context7: consultar docs de React/Vite/TypeScript antes de implementar/adicionar código.
- Playwright: navegar, snapshot, screenshot, interações (clicks/teclado) para validar UI.
- gh_grep: procurar padrões/referências de código real no GitHub.
- rea: apenas para investigar binários/shipped artifacts.
