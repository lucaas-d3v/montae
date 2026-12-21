# Checklist de lançamento

Só o que depende do dono, em ordem de prioridade.

## 1. Bloqueia o lançamento

- [ ] **Integrar com a `main`.** Esta branch partiu de `a59bd82`; a `main` seguiu com o crate `core`, `POST /mount/check`,
      páginas legais e outra regra de validade de preço (7 dias para coleta manual). Decidir qual regra vale: com 7 dias,
      os preços de 20/12/2026 vencem em 27/12/2026.
- [ ] **Contas de afiliado.** Abrir e ter aprovadas as contas (Amazon Associados, KaBuM!, Mercado Livre). Passo a passo
      em `docs/AFFILIATES.md`.
- [ ] **IDs e links.** Preencher `affiliate_url` nos preços de `data/catalog.json`. Hoje são 0 de 50.
- [ ] **Hospedagem.** Ficar no Render ou ir para uma VPS (`docs/DEPLOY_VPS.md`, ainda não testado em servidor real).
- [ ] **Domínio.** Apontar `montae.site` e `www`. As URLs canônicas e o sitemap já usam `https://montae.site`.

## 2. Preços

- [ ] **Repor peças baratas.** Nove preços estavam indisponíveis, e por isso nada é recomendado até R$ 3.500. A lista
      está em `docs/CATALOG_TODO.md`.
- [ ] **Recoletar antes de 28/12/2026** os preços de campanha (a nota de cada registro diz qual) e todos os outros antes
      de 19/01/2027.
- [ ] Depois de cada coleta: `make test`, `bash frontend/scripts/capture-guides.sh` e novo build do frontend.

## 3. Logo depois de publicar

- [ ] **Analytics.** Subir um Umami, definir `VITE_ANALYTICS_SRC` e `VITE_ANALYTICS_WEBSITE_ID` e refazer o build. A
      página de privacidade da `main` descreve o site sem analytics: atualize-a no mesmo dia.
- [ ] **Google Search Console.** Verificar o domínio e enviar `https://montae.site/sitemap.xml`.
- [ ] **Monitor externo** em `https://montae.site/health`.
- [ ] **Exportar os cliques.** Os logs de `/r/` somem quando o container é recriado.
