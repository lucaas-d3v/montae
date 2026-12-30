## Painel 03 — SEO e tráfego orgânico

### Especialistas
- Renata Okabe — SEO técnico: indexação, robots, sitemap, renderização, Core Web Vitals.
- Thiago Barros — SEO de conteúdo para e-commerce de hardware em pt-BR, pesquisa de palavras e intenção de compra.
- Camila Duarte — SEO programático: páginas geradas por orçamento, peça, jogo e comparação.
- Igor Saldanha — GEO/AEO: aparecer em respostas de IA, dados estruturados, llms.txt.
- Bianca Leme — Google Discover e páginas de promoção de hardware.
- Fábio Nunes — hospedagem estática para SEO (Render, Cloudflare Pages, Netlify).
- Júlia Prates — link building e divulgação em comunidades BR (fóruns, Reddit, Discord).
- Marcos Teixeira — YouTube SEO e Shorts como porta de entrada.
- Paula Rezende — Search Console, UTM, GoatCounter, atribuição de afiliado.
- Sérgio Amaral — editor de confiança: E-E-A-T, datas, autoria, promessas honestas.

### Achados (fatos)
- **Dormindo, o Render bloqueia o Google.** No plano grátis, o serviço dorme após 15 min sem tráfego. Enquanto dorme, o `/robots.txt` recebe automaticamente "disallow all", e esse pedido nem acorda o serviço ([render.com/docs/free](https://render.com/docs/free)). Um site novo, sem visitas, passa quase o dia todo dormindo. Na prática, o Google lê "proibido" na maior parte das tentativas.
- **O site estático está pronto, mas não foi publicado.** O build já gera 45 arquivos na raiz de `frontend/dist`, entre eles os guias, `404.html`, `sitemap.xml` (102 URLs) e `robots.txt`. `docs/DEPLOY_ESTATICO.md` traz o passo a passo, e o E2E já testa esse formato (`frontend/e2e/static-site.spec.ts`). Falta só criar o Static Site no painel (`docs/BACKLOG.md`, "Depois do plano de 21/12/2026").
- **O domínio montae.site não aparece em lugar nenhum do repositório.** `frontend/guides/render.ts:192` define `DEFAULT_SITE_URL = 'https://montae.onrender.com'`. O `render.yaml` não define `VITE_SITE_URL`. Por isso o canonical, o `og:url`, o `og:image`, o sitemap e o robots do build apontam todos para `montae.onrender.com` (`dist/robots.txt`, `dist/sitemap.xml`). Já `tools/indexnow.py:18` e `tools/kabum.py:30` apontam para um terceiro host, `montae-site.onrender.com`.
- **Os guias são HTML puro e leve.** `pc-ate-2000-reais.html` tem 14,5 KB, com title, description, canonical, og e BreadcrumbList. O conteúdo já vem no HTML, sem depender de JS. As páginas do app (home, /montar/*, /catalogo/*) também saem pré-renderizadas, com `<h1>` no HTML. Em renderização, não há problema.
- **Os dados estruturados são só Breadcrumb e WebSite/Organization.** Em `dist` há 94 BreadcrumbList, 1 WebSite e 1 Organization. Não há Article, ItemList, `dateModified` nem autor (`render.ts:508-520`).
- **As faixas de orçamento começam em R$ 2.000.** `frontend/scripts/capture-guides.mjs:7` define `BUDGETS_CENTS = [200_000 … 800_000]`. Não existe página para R$ 1.000 nem R$ 1.500, justamente a faixa do público do dossiê. A API local monta PC nessas faixas no modo Econômico: R$ 848,08 e R$ 914,07 (DOSSIE.md).
- **O título da home não tem termo de busca:** "Montaê: o melhor PC que cabe no seu bolso" (`dist/index.html`). Ninguém pesquisa "PC que cabe no bolso". As pessoas pesquisam "montar pc", "pc gamer barato" e "pc até X reais".
- **Os cliques de afiliado nos guias não são medidos.** No app, `src/lib/analytics.ts` conta `procurar-na-loja`. Nos guias estáticos há só o pixel de visita (`render.ts:637-638`) e o `acordar.js`, que apenas acorda a API (`render.ts:598-600`). Os botões Amazon/Shopee dos guias, que são a principal fonte de comissão, saem sem contagem.
- **A Shopee recebe sempre o mesmo `sub_id: 'montae'`** (`src/lib/storeSearch.ts:29`). A Amazon recebe sempre `tag=montae04-20`. No painel das lojas, não dá para saber qual página gerou a venda.
- **"Ver na KaBuM!/Terabyte" passa por `/r/` na API**, que segue dormindo mesmo com o site estático: o clique pode levar cerca de 1 minuto (`DEPLOY_ESTATICO.md`).
- **O conteúdo vai ficar velho e o Google vai ver.** Os guias dizem "preços vistos entre 22/12/2026 e 24/12/2026". O `lastmod` do sitemap é a data do preço, não a do build (`render.ts:696`). Sem o PR de preços, a data envelhece à vista do leitor e do Google.
- **llms.txt.** Há um rascunho pronto fora do repositório (`/mnt/project-files/montae-seo/llms.txt`), mas todo com URLs `montae.onrender.com`. O Google declarou que não usa llms.txt na Busca nem nos AI Overviews ([Search Engine Land](https://searchengineland.com/google-says-normal-seo-works-for-ranking-in-ai-overviews-and-llms-txt-wont-be-used-459422); [SERoundtable](https://www.seroundtable.com/google-llms-txt-files-hurt-help-41512.html)).
- **Cloudflare Pages grátis:** 500 builds/mês e 20.000 arquivos ([limites](https://developers.cloudflare.com/pages/platform/limits)). Cabe com folga.

### Debate (resumo)
1. **Render Static ou Cloudflare Pages.** Fábio queria o Cloudflare (CDN, banda sem limite publicado). Renata e Paula: o Render Static já está documentado e testado no E2E, e trocar exige refazer headers e conferir o 404. **Fechou:** Render Static agora, Cloudflare só se a banda estourar.
2. **Ping para manter a API acordada.** Fábio a favor: tira o minuto de espera no "Montar" e no `/r/`. Renata e Sérgio contra: consome a cota de horas grátis do workspace e, depois do site estático, o SEO não depende disso. **Fechou:** proposta à parte (P03-11), aprovada por maioria com condição.
3. **Faixas de R$ 6.000 e R$ 8.000.** Thiago quis tirar do índice, porque Ryzen 5 5500 + RTX 5060 decepciona quem busca R$ 8.000. Camila: não custam nada e mostram o catálogo com data. **Fechou:** manter, e o conteúdo novo vai para R$ 1.000 a R$ 3.000.
4. **Página de kit Xeon.** Júlia: tema muito procurado (percepção, sem número). Sérgio: o motor não recomenda nenhum Xeon (B19), e com link de compra a página pareceria isca. **Fechou:** só no formato honesto (P03-10).
5. **Schema Product/Offer.** Igor queria rich results de preço. Renata e Sérgio vetaram: preço manual e velho marcado arrisca ação manual. **Fechou:** Article + ItemList, sem Offer.
6. **Discover e promoções.** Bianca: exige foto grande licenciada (B6) e curadoria diária, que o dono recusou. **Fechou:** fora do plano (P03-15).

### Propostas

#### P03-01 — Publicar o site estático e tirar as páginas do serviço que dorme
- Tipo: MUDAR
- O quê: criar o Static Site `montae-site` no Render exatamente como em `docs/DEPLOY_ESTATICO.md`, passos 1 a 5, com `VITE_GOATCOUNTER` incluída. Depois rodar a bateria de `curl` da seção "Conferir antes de divulgar".
- Por quê: enquanto as páginas estiverem no web service grátis, o Google recebe "disallow all" sempre que o serviço dorme ([Render](https://render.com/docs/free)). Nenhuma outra proposta deste painel funciona sem isso.
- Esforço: P (1 noite). Quem faz: dono (painel do Render).
- Risco/contra: se `/pagina` não abrir `pagina.html`, criar a regra de rewrite que o próprio guia já prevê. A banda do workspace conta.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P03-02 — Um host só: montae.site como canonical, e 301 do onrender
- Tipo: MUDAR
- O quê:
  - Ligar `montae.site` ao Static Site (Custom Domains) e definir `VITE_SITE_URL=https://montae.site` nos dois serviços, com o domínio também em `MONTADOR_CORS_ORIGINS`.
  - Trocar `SITE` em `tools/indexnow.py:18` e o agente em `tools/kabum.py:30`, e refazer `public/og.png`.
  - No `frontend/nginx.conf` do serviço da API, responder 301 para `https://montae.site$request_uri` em tudo que não for `/api`, `/health` ou `/r/`.
- Por quê: hoje o build declara `montae.onrender.com` como página oficial (`render.ts:192`), o IndexNow avisa um terceiro host, e o domínio que o dono comprou não recebe crédito nenhum. Com três hosts, o Google divide os sinais ou escolhe o errado.
- Esforço: P. Quem faz: ambos (dono no painel/DNS, código no nginx e nos scripts).
- Risco/contra: escolher entre `www` e sem `www` e manter a escolha. O 301 só entra depois que o estático com domínio estiver respondendo 200.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P03-03 — Search Console, Bing Webmaster e IndexNow no domínio certo
- Tipo: ADICIONAR
- O quê:
  - Criar uma propriedade de domínio para montae.site no Search Console (TXT no DNS), enviar `/sitemap.xml` e pedir inspeção das 10 URLs principais: home, /montar/orcamento, os guias de R$ 2.000/2.500/3.000 e as páginas de placa-mãe.
  - Importar a propriedade no Bing Webmaster.
  - Rodar `tools/indexnow.py --enviar` a cada deploy de preço.
- Por quê: sem o Search Console não há como saber se as 102 URLs foram indexadas nem com quais buscas aparecem. É o único dado real de palavra-chave que o projeto pode ter de graça.
- Esforço: P. Quem faz: dono.
- Risco/contra: os dados levam dias para aparecer. Nas primeiras semanas, a maior parte das URLs fica como "detectada, não indexada", o que é normal para domínio novo.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P03-04 — Guias "PC até R$ 1.000" e "PC até R$ 1.500"
- Tipo: ADICIONAR
- O quê: acrescentar 100_000 e 150_000 a `BUDGETS_CENTS` em `capture-guides.mjs`. Para essas faixas, usar a montagem do modo Econômico, com o aviso de risco do kit visível no topo, como o app já faz. Título descritivo, sem prometer "gamer" a um i5-3470 com vídeo integrado: "PC até R$ 1.000: Core i5-3470 com 8 GB e SSD (kit H61)". Se duas faixas derem a mesma montagem, gerar uma página só.
- Por quê: o público do dossiê está entre R$ 1.000 e R$ 3.000, e as faixas de entrada não têm página nenhuma. A API já monta R$ 848 e R$ 914 nessas faixas (DOSSIE.md).
- Esforço: M. Quem faz: código.
- Risco/contra: a montagem com kit de risco exposta no Google pode virar reclamação se o kit vier com defeito. O aviso tem de estar acima da lista, não no rodapé.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1. Sérgio se absteve até ver o texto do aviso.

#### P03-05 — Título e description da home com o que as pessoas pesquisam
- Tipo: MUDAR
- O quê: trocar o `<title>` da home para algo como "Montar PC por orçamento: o PC completo que cabe no seu bolso · Montaê". Na description, citar "PC gamer barato", "peças compatíveis" e "lojas brasileiras". O `<h1>` da marca continua como está.
- Por quê: o título atual não contém nenhum termo de busca (`dist/index.html`). O título é o sinal on-page mais forte e mais barato.
- Esforço: P. Quem faz: código.
- Risco/contra: nenhum relevante. Medir no Search Console a CTR antes e depois.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1. Bianca se absteve por estar fora da área dela.

#### P03-06 — Saber qual página gera comissão (sub_id e tracking ID por origem)
- Tipo: MUDAR
- O quê: em `storeSearch.ts`, passar no `sub_id` da Shopee a origem do clique, como `guia-pc-2000`, `app-orcamento` ou `catalogo`, no formato aceito pelo painel de afiliado da Shopee (conferir lá o limite de caracteres e de sub_ids). Na Amazon, o dono cria no painel um tracking ID para os guias e outro para o app, e o código escolhe a tag conforme a página.
- Por quê: hoje toda venda aparece como `montae` (`storeSearch.ts:29`), e não há como saber se o tráfego orgânico gera dinheiro. Sem isso, nenhuma decisão de conteúdo tem base.
- Esforço: P. Quem faz: ambos.
- Risco/contra: tags novas da Amazon podem demorar a aparecer no relatório. Não usar nada que identifique a pessoa no sub_id.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P03-07 — Contar os cliques de loja nos guias estáticos
- Tipo: ADICIONAR
- O quê: estender o `acordar.js` (`render.ts:598`), que já é um script da própria origem e passa pela CSP, para registrar no GoatCounter os eventos `procurar-na-loja` e `ir-para-loja` com o caminho do guia. A regra é a mesma de `countStoreClicks` em `analytics.ts`, e continua respeitando DNT/GPC. Hoje o script só é emitido quando há `VITE_API_BASE`: emitir sempre.
- Por quê: os guias são a porta de entrada orgânica, e hoje nenhum clique de afiliado feito neles é contado (achado 9).
- Esforço: P. Quem faz: código.
- Risco/contra: atualizar o texto de `/privacidade` junto, porque passa a contar um evento a mais.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P03-08 — Data visível, autoria e Article/ItemList, sem Offer
- Tipo: ADICIONAR
- O quê: em cada guia, mostrar "Atualizado em DD/MM/AAAA" no topo, usando a mesma data do `lastmod`. Gerar JSON-LD `Article` com `dateModified` e `author` apontando para `/como-funciona` ou para uma seção "Quem faz o Montaê" (o dono decide se mostra o nome). Nos guias de faixa, acrescentar `ItemList` das peças. Não usar `Product`/`Offer`.
- Por quê: os guias falam de preço e compatibilidade, assunto de dinheiro do leitor, e o Google pesa autoria e data nesses casos. Hoje não há nenhum dos dois (achado 6). O Offer fica de fora pelo risco de preço velho (debate, item 5).
- Esforço: P a M. Quem faz: código (e decisão do dono sobre o nome).
- Risco/contra: uma data velha à mostra afasta o leitor. Isso depende de os preços voltarem a ser atualizados.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1. Bianca se absteve.

#### P03-09 — Prioridade de conteúdo: compatibilidade e faixa baixa, não ficha de peça
- Tipo: MUDAR
- O quê: o próximo conteúdo vai para buscas de cauda longa em que o Montaê tem dado próprio, como "placa-mãe para Ryzen 5 5500F", "i5-3470 aceita qual placa", "RX 580 ou integrado até R$ 2.000" e "PC pronto ou montar até R$ 2.000". As 69 páginas `/catalogo/*` continuam indexáveis, mas ninguém gasta tempo otimizando ficha de peça.
- Por quê: em "Ryzen 5 5500 preço" o site disputa com KaBuM!, Pichau, Zoom e Buscapé e perde. Na compatibilidade confirmada por BIOS (`cpu_support`, B12), quase ninguém publica dado verificado. É opinião do painel, sem volume medido.
- Esforço: M (por lote de páginas). Quem faz: código, gerado de `guides.json`.
- Risco/contra: páginas quase iguais viram conteúdo raso. Regra: uma página só existe se o conteúdo dela muda de verdade, com outra placa, outra peça ou outro total.
- Votos do painel: SIM 8 / NÃO 1 / ABST 1. Camila votou NÃO porque prefere gerar todas as combinações de uma vez. Bianca se absteve.

#### P03-10 — Página honesta sobre kit Xeon X99
- Tipo: ADICIONAR
- O quê: uma página estática dizendo o que conferir num kit X99 (lista de CPUs da placa, BIOS, quantidade de canais de memória, fonte, tamanho), por que o Montaê ainda não recomenda nenhum (B19) e quais montagens confirmadas custam o mesmo. A página não leva botão de compra de kit enquanto o motor não confirmar nenhum.
- Por quê: o tema é procurado (percepção, sem número), e a resposta honesta é algo que quase nenhum vendedor de kit publica.
- Esforço: M. Quem faz: código, com a revisão do texto pelo dono.
- Risco/contra: pode atrair tráfego que não compra. Quando o B19 for resolvido, a página precisa ser reescrita.
- Votos do painel: SIM 7 / NÃO 2 / ABST 1. Sérgio e Thiago votaram NÃO porque preferem esperar o B19 para não parecer isca. Bianca se absteve.

#### P03-11 — Monitor externo no /health da API
- Tipo: ADICIONAR
- O quê: um monitor de uptime grátis bate em `https://montae.onrender.com/health` a cada 5 a 10 min. Ele mantém a API acordada para o "Montar" e os `/r/`, e manda e-mail ao dono se ela cair.
- Por quê: depois da P03-01 as páginas abrem na hora, mas a ferramenta e o "Ver na loja" ainda podem esperar cerca de 1 minuto quando a API está dormindo, e muita gente desiste antes.
- Esforço: P. Quem faz: dono.
- Risco/contra: consome quase toda a cota mensal de horas grátis do workspace. Se houver outro serviço grátis no mesmo workspace, eles podem ser suspensos no fim do mês. Fazer só depois de conferir isso.
- Votos do painel: SIM 6 / NÃO 3 / ABST 1. Renata, Sérgio e Camila votaram NÃO: risco de suspensão, e o SEO não precisa disso. Igor se absteve.

#### P03-12 — llms.txt no build, com o domínio certo
- Tipo: ADICIONAR
- O quê: gerar `llms.txt` no `plugin.ts` a partir de `searchPages`, como o sitemap, com URLs `montae.site`, usando o rascunho de `/mnt/project-files/montae-seo/llms.txt` como texto-base.
- Por quê: o custo é de minutos. Não ajuda no Google ([SEL](https://searchengineland.com/google-says-normal-seo-works-for-ranking-in-ai-overviews-and-llms-txt-wont-be-used-459422)), mas pode ser lido por outros assistentes e explica com cuidado a nota, a fonte e a data do preço.
- Esforço: P. Quem faz: código.
- Risco/contra: o efeito é provavelmente nulo. Se for gerado à mão, fica desatualizado.
- Votos do painel: SIM 6 / NÃO 3 / ABST 1. Renata, Thiago e Paula votaram NÃO: tempo melhor gasto em outra coisa. Bianca se absteve.

#### P03-13 — Divulgação em comunidades com link para a página exata
- Tipo: ADICIONAR
- O quê: o dono responde dúvidas reais de montagem no Clube do Hardware, no fórum Adrenaline e em subreddits brasileiros de PC. Cada resposta útil leva no máximo 1 link, para a página que responde aquela dúvida (ex.: placa-mãe para Ryzen 5 5500), com UTM (`utm_source=clubedohardware&utm_medium=forum`). Ele diz que é o criador e segue as regras de autopromoção de cada lugar. Põe também o link do site no README do repositório.
- Por quê: um domínio novo sem nenhum link demora meses no Google. Respostas úteis trazem visita no mesmo dia e links naturais. As UTMs já são lidas pelo GoatCounter (BACKLOG, "Medição de visitas").
- Esforço: M, contínuo (cerca de 20 min por noite). Quem faz: dono.
- Risco/contra: banimento por spam se o link vier antes da ajuda. Nada de criar contas falsas ou combinar votos.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1. Bianca se absteve.

#### P03-14 — Shorts por faixa de preço
- Tipo: ADICIONAR
- O quê: um Short por guia de R$ 1.000 a R$ 3.000, no formato "o PC que cabe em R$ 2.000 hoje", com as peças, o total, a data e o aviso. O roteiro sai de `guides.json`. O link vai na descrição e no comentário fixado, com UTM. Título e descrição com o termo de busca ("pc até 2000 reais 2027").
- Por quê: o YouTube tem busca própria, independente da autoridade do domínio, e o guia já tem o roteiro pronto em dados.
- Esforço: M. Quem faz: ambos (script que gera o roteiro, gravação e postagem pelo dono).
- Risco/contra: o vídeo fica velho quando o preço muda. Mostrar a data na tela.
- Votos do painel: SIM 7 / NÃO 2 / ABST 1. Renata e Sérgio votaram NÃO: o vídeo mostra preço que envelhece e não pode ser corrigido depois de postado. Paula se absteve.

#### P03-15 — Tirar do plano: Discover e páginas de promoção
- Tipo: REMOVER
- O quê: não fazer páginas de "promoção do dia" nem buscar o Google Discover agora.
- Por quê: exigem curadoria manual diária (o dono recusou) e imagem grande licenciada (B6). A chance de entrar no Discover com um domínio novo é baixa.
- Esforço: P. Quem faz: dono (decisão).
- Risco/contra: perde um canal que poderia funcionar no futuro, com feed oficial de ofertas.
- Votos do painel: SIM 8 / NÃO 1 / ABST 1. Bianca votou NÃO: prefere rever quando houver API da AliExpress. Igor se absteve.

### Ordem sugerida
P03-01 → 02 → 03 (1 a 2 noites), depois 06 e 07 (medir), depois 05, 04 e 08. O resto é contínuo.

### O que o painel NÃO promete
- Domínio novo, sem links, num nicho dominado por lojas grandes: esperamos as primeiras visitas orgânicas em semanas e um volume que pague alguma coisa em meses, não dias. Não temos volume de busca medido. Os números virão do Search Console.
- Nada disso funciona se os preços pararem: com 30 dias sem atualização as páginas perdem as montagens, e com a data velha à mostra a confiança cai. O conserto do workflow de preços é pré-requisito, de outro painel.
- A comissão depende das buscas na Amazon e na Shopee, que abrem uma busca e não o produto. SEO traz a visita, não garante a venda.
