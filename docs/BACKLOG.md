# Montaê — Pendências fora do frontend

Registradas na reconstrução do frontend (2026-10-31). O frontend funciona corretamente sem nenhuma delas:
onde falta suporte, a interface diz isso em vez de simular o recurso.

| Id | Pendência | Impacto hoje no produto | O que o frontend fará quando existir |
| --- | --- | --- | --- |
| B1 | Concluída: a resposta 200 de `POST /mount/recommend` traz `generated_total` e `limit_reached`. | Nenhum. | Os resultados avisam quando a busca parou no limite. |
| B2 | Suporte real a `must_use_existing`. Hoje responde `422 UNSUPPORTED_OPTION`. | Montagem por peças não é avaliada: a interface mostra "Compatibilidade não verificada. O motor ainda não avalia montagens manuais." | `postRecommend` já aceita `mustUseExisting`, e o erro já é tratado. Falta ligar a ponte da página de peças. |
| B3 | Concluída: o resultado não depende da ordem do JSON. As listas são ordenadas por preço e `id`, a poda por orçamento acontece antes do produto, o limite é gasto primeiro em peças recomendáveis e dividido entre todas as CPUs e GPUs (ver "Busca e limite de combinações" em `docs/API_CONTRACT.md`). | Nenhum. | Nenhuma mudança necessária. |
| B4 | Concluída: `MONTADOR_CORS_ORIGINS` acrescenta origens às de desenvolvimento. Ver `docs/DEPLOY_RENDER.md`. | Nenhum. | Definir `VITE_API_BASE` no build. |
| B5 | Renovar os preços do catálogo periodicamente. Os registros atuais foram observados em 2026-12-20 (Fase 3 da missão de lançamento). | Eles passam a `aging` (com aviso "confira na loja") em 2027-01-19 e a `stale` (sem recomendação) em 2027-03-20. Pendências de dados em `docs/CATALOG_TODO.md`. | Nenhuma mudança necessária. |
| B6 | Autorização ou licença das fotos comerciais. | As fotos foram movidas de `frontend/public/` para `assets/product-images-unlicensed/` e não entram no build. A interface usa ilustrações por categoria. | Com autorização comprovada, seguir o `README.md` dessa pasta. |
| B7 | Concluída: contagens do catálogo corrigidas em `README.md` e `docs/API_CONTRACT.md`, campos `price_*`/`prices` documentados no contrato. | Nenhum. | Nenhuma mudança necessária. |
| B8 | Escolher o preço em destaque entre lojas do mesmo componente. Hoje vale o primeiro em BRL na ordem do arquivo, mesmo indisponível enquanto outra loja tem estoque. | Um componente com duas lojas pode virar "indisponível" por causa da ordem dos preços. No catálogo atual, o único com duas lojas tem as duas em estoque. | Nenhuma mudança necessária. |

## Observações encontradas durante o trabalho

- **Dado inconsistente no catálogo:** `mb-asus-prime-b550m-a-wifi` tem socket `AM4` e plataforma `amd_am5`. A
  divergência está em `spec_conflicts`, e a peça está em `data/catalog-archive.json` por não ter preço.
- **Cobertura de preço:** desde 2026-12-20 o catálogo ativo só tem peças com preço; as demais (inclusive CPUs em
  sockets sem placa-mãe compatível) foram para `data/catalog-archive.json`.
- **Logo laranja com identidade cobre:** o logo original (`assets/logo.png`) é laranja e foi preservado sem
  alteração, como pede o design brief. A cor destoa levemente do cobre `#B87333`. Recolorir é decisão de marca.
- **Compressão em produção:** o backend não comprime respostas e o `vite preview` também não. O catálogo tem cerca
  de 150 KB sem compressão. O reverse proxy de produção deve aplicar gzip ou brotli.

## Ideias de produto que dependem de novos contratos

Salvar e compartilhar montagens com o servidor, contas, favoritos e comparação persistida (`/mount/compare` responde
`501`) exigem persistência no backend. Quantidade maior que 1 de RAM ou armazenamento exige mudança no motor. Links de
afiliado já têm rota e validação (`docs/AFFILIATES.md`); falta o dono aprovar os programas e preencher `affiliate_url`. Cotação em tempo real e novas lojas dependem de coleta.
