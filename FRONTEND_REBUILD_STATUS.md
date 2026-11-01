# Status da reconstrução do frontend

Atualizado em 2026-10-31.

**Concluído.** Todas as rotas, a bancada, os fluxos por orçamento e por peças, o catálogo e a página "Como funciona"
estão implementados e testados contra o backend Rust real. Nada foi commitado, por decisão do pedido.

## Backup

`/home/lucas/montador-pc-backup-20261031-180138.tar.gz`, criado antes de qualquer alteração. Contém o projeto inteiro,
sem `node_modules`, `target`, `dist`, `.venv`, caches, `.git`, `.env` e o arquivo `sys`. Conferido contra o estado
final: `backend/`, `data/`, `app/`, `tests/`, `tools/`, `docs/API_CONTRACT.md` e `pyproject.toml` estão idênticos.

## Resultados

Linha de base antes da reconstrução: build e lint passavam, com 8 testes no frontend e 201 no backend.

| Verificação | Comando | Resultado final |
| --- | --- | --- |
| Build de produção | `npm run build` | passou |
| Lint do frontend | `npm run lint` | sem avisos |
| Unitários, componentes e integração | `npm test` | 252 passaram em 19 arquivos |
| E2E contra o backend real | `npm run test:e2e` | 92 passaram |
| Lint completo | `make lint` | passou |
| Backend Rust | `make test` | 201 passaram, sem alteração |
| Backend Python | `.venv/bin/python -m pytest` | 193 passaram, sem alteração |

Os testes E2E incluem axe (WCAG 2.0, 2.1 e 2.2 A e AA), ausência de rolagem lateral e de erros de console em 14 telas e
estados, cada uma em 360, 768, 1024 e 1440 px. As 60 capturas ficam em `frontend/e2e/screenshots/<largura>/`.

### Lighthouse 13.6

Build de produção servido com gzip por um servidor temporário, contra o backend real. Melhores práticas: 100 em todas.

| Rota | Performance celular | Performance desktop | Acessibilidade |
| --- | --- | --- | --- |
| `/` | 100 | 100 | 100 |
| `/montar/orcamento?orcamento=300000` | 97 | 100 | 100 |
| `/montar/pecas` | 97 | 100 | 100 |
| `/catalogo?tipo=cpu` | 96 | 100 | 100 |
| `/catalogo/:id` | 97 | 100 | 100 |
| `/como-funciona` | 99 | 100 | 100 |

### JavaScript transferido, com gzip

| Rota | KB |
| --- | --- |
| `/` | 119,0 |
| `/montar/orcamento` | 131,6 |
| `/montar/pecas` | 128,8 |
| `/catalogo` | 127,5 |
| `/como-funciona` | 111,6 |

**Desvio documentado:** a meta de 120 KB é cumprida em `/` e `/como-funciona`. As páginas de montagem e catálogo
passam em cerca de 8 a 12 KB, porque somam a bancada e o catálogo à base de React e React Router (cerca de 110 KB). O
ganho de separar mais não compensa: a performance medida fica entre 96 e 100.

## Decisões que valem revisão

- **Fotos de produto** foram movidas para `assets/product-images-unlicensed/`, fora do build. Nada foi apagado.
- **`--color-text-muted`** é `#8E95A2`, em vez do `#737A86` proposto, que dava cerca de 4,3:1 e reprovava em AA.
- **Texto sobre o cobre** é escuro (`#0F1115`), porque branco sobre `#B87333` não alcança 4,5:1.
- **Tema claro** foi removido: a identidade aprovada é escura.
- **Mesma origem por padrão:** `VITE_API_BASE` vazio usa o proxy do Vite. Em produção, é preciso um reverse proxy ou
  definir a variável e incluir a origem no CORS do backend (B4).

## Removido

Páginas e estilos antigos, `ThemeContext`, resíduos do template Vite, imagens Unsplash da home e a cópia de 426 KB do
logo em `frontend/src/assets/`. O original continua em `assets/logo.png`, e tudo o que foi removido está no backup.

## Pendências

Fora do frontend, em `docs/BACKLOG.md` (B1 a B7). A principal para o produto é B2: sem ela, a montagem por peças não é
avaliada pelo motor. A mais urgente é B5: os preços vencem em 2026-11-24.

## Próximos passos

1. Revisar e fazer o commit, que o pedido deixou de fora. Boa parte do projeto, incluindo o backend, ainda não está no Git.
2. Decidir sobre a cor do logo.
3. Atualizar os preços antes de 2026-11-24.
