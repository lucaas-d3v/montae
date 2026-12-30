## Painel 06 — Psicologia do consumidor e bem-estar financeiro

### Especialistas
- Helena Viana — economista comportamental: ancoragem, efeito decoy e aversão à perda em páginas de preço.
- Rafael Moura — psicólogo de decisão sob incerteza: paralisia de escolha e excesso de opção.
- Joana Batista — educadora financeira de jovens de baixa renda: parcelamento, cartão e endividamento.
- Tiago Arantes — pesquisador de dark patterns: o que NÃO fazer, e onde um site honesto escorrega sem perceber.
- Marina Kobayashi — confiança e autoridade percebida: fonte, data e coerência entre o preço mostrado e o clicado.
- Diego Fernandes — design de recompensa: progresso e conquista usados de forma saudável, sem cassino.
- Clara Nunes — psicóloga do gamer adolescente e da família que paga.
- Paulo Henrique Lima — carga cognitiva e leitura em celular de tela pequena.
- Beatriz Sales — satisfação pós-compra, arrependimento e devolução.
- Severino Costa — linguagem simples, pra quem não sabe o que é soquete.

### Achados (fatos)
- O próximo passo (`next_upgrade`) pode pedir até 50% acima do orçamento: `backend/crates/core/src/mounting/picks.rs:49` (`UPGRADE_MAX_OVER_PERCENT = 50`), `docs/DESEMPENHO.md:118`.
- Na API local, no modo Econômico/cartão, o próximo passo pede: R$ 1.500 → +R$ 741 (49%, placa de vídeo); R$ 2.000 → +R$ 860 (43%, CPU); R$ 2.500 → +R$ 996 (40%); R$ 4.000 → +R$ 1.790 (45%). No Seguro: R$ 2.000 → +R$ 290 (14%); R$ 3.000 → +R$ 631 (21%).
- **Escada de upgrades**: seguindo o botão "Ver com R$ X" (`NextUpgrade.tsx:33`), quem começa com R$ 1.500 vai a R$ 2.242, depois a R$ 3.131, depois a R$ 3.497: **+133% em três toques**, cada um "vale a pena" sozinho. Depois do primeiro toque o valor original some da tela (a folha passa a dizer "Sobram/São X a mais do que os seus R$ 2.242", `PickSheet.tsx:270`).
- O título do próximo passo é de ganho ("Com mais R$ 741,20, dá para levar RX 580 8 GB", `NextUpgrade.tsx:26`) e o texto diz "O resto fica igual ou melhor" (`:30`). Não diz o que a pessoa ganha na prática (FPS) nem lembra que o valor dela era um limite.
- Do lado bom: quando não há melhoria que valha, o site diz "Sobram R$ X… dá para guardar a diferença" (`RecommendResults.tsx:151`), e o `pix_upgrade` só aparece sem custo a mais e mostra o que piora (`PixUpgrade.tsx:55`, `upgradeLosses`). Isso é o padrão saudável a copiar.
- Atalhos de valor: R$ 2.000, 3.000, 4.000 e **8.000** (`BudgetForm.tsx:19`), e o campo vem com "3.000" de exemplo (`:90`). O público do dossiê é de R$ 1.000 a R$ 3.000, e a R$ 1.000 o Econômico já recomenda PC (R$ 848). Não há atalho de R$ 1.000 nem de R$ 1.500.
- De R$ 1.000 a R$ 1.800, no Econômico (o padrão, `lib/url.ts:36`), **toda** opção em destaque é o kit i5-3470/H61, cujo risco escrito é: "peças de 2012, sem Windows 11, medidas não informadas e vendedor nota 2,7", com aviso de que o vendedor não responde (`data/catalog.json`, kit `kit-i5-3470-h61-8gb`). A alternativa sem risco custa mais que o dobro: R$ 848 → R$ 1.736; R$ 914 → R$ 1.802 (campo `without_risk`). O Seguro só começa em R$ 1.877,80.
- O aviso de risco está antes do preço e é honesto ("Sai barato porque tem risco", `PickSheet.tsx:227`), mas não diz o que fazer pra se proteger nem qual é o pior caso.
- Preço mostrado ≠ loja do botão: "O preço da lista é o da loja escrita embaixo dele" (`lib/storeSearch.ts:70`); os botões abrem uma **busca** na Amazon/Shopee. A pessoa ancora em R$ 848 da KaBuM! e cai numa lista de anúncios com outros preços e vendedores.
- A seção "Com ressalva" mostra a contagem (`RecommendResults.tsx:227`): **47.578** montagens a R$ 1.000. Número enorme e inútil pra decidir.
- "Copiar lista" (`pickSummary.ts:225`, `listText`) leva risco, avisos e total, mas **não** leva "O que não entra nesta conta" (monitor, teclado, mouse, Wi-Fi) que a folha mostra (`PickSheet.tsx:286`). Quem manda a lista pro pai manda um custo incompleto.
- Nada no site fala de parcelamento; o modo é só "no cartão"/"no PIX" (`BudgetForm.tsx:120`). PIX vem desligado por padrão e a folha já mostra "Pagando no PIX" ao lado do total (`PickSheet.tsx:266`).
- Jargão na interface: "soquete" na home (`pages/Home.tsx:89`) e no método (`pages/Method.tsx:42`), "BIOS" e "dual channel" nos avisos (`lib/notices.ts`). Os avisos de BIOS são bem escritos ("o PC pode não ligar"), mas usam a palavra sem explicar.
- Contexto de mercado: a Serasa noticiou em ago/2025 que a negociação de dívidas entre jovens de 18 a 25 anos cresceu 49% (https://www.portaltela.com/noticias/economia/2025/08/15/negociacao-de-dividas-entre-jovens-de-18-a-25-anos-cresce-49-revela-serasa/; https://www.serasa.com.br/imprensa/geracao-z-e-o-publico-que-mais-cresce-nas-negociacoes-de-dividas/). O direito de arrependimento de 7 dias em compra online (CDC, art. 49) é a principal rede de segurança desse público (https://idec.org.br/consultas/dicas-e-direitos/os-direitos-dos-consumidores-que-realizam-compras-pela-internet).

### Debate (resumo)
1. **O próximo passo deve existir?** Tiago e Joana queriam remover: pra quem tem R$ 1.500 contados, "com mais R$ 741" é empurrão pro cartão. Helena e Diego defenderam manter: muita gente digita um valor redondo sem saber o que ele compra, e mostrar que uma placa de vídeo muda o PC é informação, não manipulação; o problema é o **tamanho** do salto e a **escada**. Fechou: manter, com teto baixo para orçamentos pequenos, um salto só, e o valor original sempre visível (P06-01, P06-02, P06-03). Joana votou NÃO no teto de 20% (queria 10%).
2. **Kit de vendedor nota 2,7 como única opção até R$ 1.800.** Marina e Beatriz: recomendar R$ 848 a um vendedor que "não responde" pra um adolescente é o maior risco de reputação do site; um golpe vira print no TikTok. Helena e Rafael: tirar o kit deixa R$ 1.000–1.800 sem resposta e manda a pessoa pra um anúncio pior, sem aviso nenhum. O dono já decidiu manter os dois modos com aviso. Fechou: manter o kit, mas transformar o aviso em **proteção prática** (P06-05) e mostrar o pior caso em reais; Tiago e Clara ainda preferiam o Seguro como padrão abaixo de R$ 2.000 (ficou registrado, perdeu de 7 a 3: o Seguro não tem resposta abaixo de R$ 1.877).
3. **Medo vs. segurança.** Tiago achou que "Pior caso: perder R$ 848" é aversão à perda usada como susto. Helena e Severino responderam que "tem risco" vago dá mais medo que um número, e que o número é o que o pai pergunta. Fechou: pior caso em reais, sempre seguido do que fazer (pagar pela plataforma, prazo de 7 dias), nunca contagem regressiva, nunca vermelho piscando.
4. **Parcelamento.** Helena queria mostrar "10x de R$ 85" porque é assim que o brasileiro compara. Joana e Clara vetaram: parcela encolhe o preço na cabeça e é exatamente o mecanismo de endividamento; e o site não sabe as condições de cada loja. Fechou: **sem calculadora de parcela**; uma linha honesta sobre juros (P06-09). Helena votou NÃO.
5. **Preço de referência que não paga vs. botão que paga.** Marina: se o usuário descobrir que o preço da folha é de uma loja e o botão leva a outra mais cara, a confiança morre. Diego lembrou a decisão do dono de priorizar lojas que pagam. Fechou: o link "visto na KaBuM!" continua (já existe e é o que sustenta a confiança), e o botão de busca ganha uma régua de preço (P06-08). Ninguém propôs esconder a loja de referência.
6. **Abrir na "Melhor" por padrão** (`Picks.tsx:26`). Rafael achou que abrir na mais cara é efeito padrão. Paulo mostrou que a diferença costuma ser pequena (R$ 848 vs R$ 914 a R$ 1.000) e trocar o padrão bagunça links compartilhados. Fechou: manter o padrão e mostrar a diferença em reais nas abas (P06-07).

### Propostas

#### P06-01 — Teto do próximo passo proporcional ao bolso
- Tipo: MUDAR
- O quê: em `picks.rs`, trocar o teto fixo de 50% por: até R$ 3.000 de orçamento, no máximo 20% ou R$ 400 (o que for menor); acima disso, 25%. Atualizar `docs/DESEMPENHO.md:118` e o teste `the_next_upgrade_is_the_best_value_and_never_worse`.
- Por quê: hoje a R$ 1.500 o site pede +R$ 741 (49%) e a R$ 2.000 +R$ 860 (43%). Pra jovem de baixa renda, 40% a mais é cartão. O contrato da API não fixa o percentual, então não quebra nada.
- Esforço: P. Quem faz: código.
- Risco/contra: em algumas faixas o próximo passo some (a R$ 1.500 não sobra placa de vídeo dentro de +R$ 300). Aí aparece o "Sobram… dá para guardar", que é o comportamento certo.
- Votos do painel: SIM 8 / NÃO 2 / ABST 0 — Joana e Tiago votaram NÃO: queriam 10%.

#### P06-02 — Um salto só, e o valor original sempre na tela
- Tipo: MUDAR
- O quê: o botão "Ver com R$ X" leva na URL o valor original (ex.: `&de=1500`). Com ele presente, a folha diz "Você começou com R$ 1.500. Esta montagem passa R$ 742 disso" e o resultado não mostra outro `next_upgrade`, só um link "Voltar para R$ 1.500".
- Por quê: a escada 1.500 → 2.242 → 3.131 → 3.497 (+133% em três toques) é um padrão de "pé na porta" que nenhum dos passos sozinho revela. Tirar a escada mantém a informação útil e corta o empurrão.
- Esforço: P a M. Quem faz: código (frontend; `lib/url.ts`, `NextUpgrade.tsx`, `PickSheet.tsx:270`).
- Risco/contra: mais um parâmetro de URL; links antigos sem `de` continuam iguais.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P06-03 — Texto do próximo passo: o que muda na prática, e permissão para não ir
- Tipo: MUDAR
- O quê: trocar "Com mais R$ X, dá para levar…" por "Se der para esticar R$ X: RX 580 8 GB (em testes, ~N FPS em <jogo>)" usando `fpsFor` que já existe, e fechar com "Se R$ 1.500 é o seu limite, o PC de cima já funciona." Botão como secundário, nunca maior que "Copiar lista".
- Por quê: "dá para levar" é linguagem de oferta. Mostrar o ganho em FPS é informação concreta; a frase final tira a culpa de não gastar (Clara: o adolescente usa esse card pra pressionar o pai).
- Esforço: P. Quem faz: código.
- Risco/contra: nem toda GPU tem teste em `lib/fps`; sem teste, omite o FPS.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 — Helena absteve (acha que a frase final pode reduzir cliques úteis).

#### P06-04 — "Compre agora, adicione depois" no lugar do "gaste mais agora"
- Tipo: ADICIONAR
- O quê: quando o próximo passo é só placa de vídeo, o motor confere se a fonte e o gabinete do PC escolhido aguentam essa placa; se sim, o card diz "Dá para pôr a RX 580 depois (hoje ~R$ X), sem trocar nada." Se a fonte não aguenta (caso de hoje: o PC de R$ 1.185 tem fonte de 400 W e o par com RX 580 usa 600 W), diz isso.
- Por quê: progresso em etapas é a forma saudável de recompensa (Diego): o PC cresce com a pessoa, sem dívida. Também cria motivo pra voltar ao site, o que ajuda a renda de afiliado sem empurrar gasto.
- Esforço: M. Quem faz: código (backend calcula; novo campo opcional precisa entrar em `docs/API_CONTRACT.md`).
- Risco/contra: mexe no contrato; preço "de hoje" da placa envelhece. Mostrar sempre com a data.
- Votos do painel: SIM 8 / NÃO 1 / ABST 1 — Paulo votou NÃO: mais um card na tela do celular; Rafael absteve.

#### P06-05 — Antes de pagar um kit de risco: o que fazer, não só o que temer
- Tipo: ADICIONAR
- O quê: dentro de "Sai barato porque tem risco" (`PickSheet.tsx:227`), três linhas fixas: "Pior caso: perder os R$ X do kit se o vendedor sumir." / "Pague só pelo site da loja, nunca por PIX direto ao vendedor nem por WhatsApp." / "Grave a abertura da caixa. Você tem 7 dias depois de receber para devolver (CDC, art. 49)." Mesmas linhas no texto do "Copiar lista".
- Por quê: de R$ 1.000 a R$ 1.800 o único destaque é um kit de vendedor nota 2,7 que "não responde". Risco vago gera medo ou indiferença; risco com ação gera segurança. Um golpe com usuário do site é o pior dano de confiança possível.
- Esforço: P. Quem faz: código (texto em `lib/notices.ts`/`PickSheet.tsx`).
- Risco/contra: texto jurídico errado vira problema; escrever "direito de arrependimento" sem prometer resultado.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P06-06 — Atalhos de valor do tamanho do público
- Tipo: MUDAR
- O quê: `PRESETS` de `[2000, 3000, 4000, 8000]` para `[1000, 1500, 2000, 3000]`; exemplo do campo de "3.000" para "1.500".
- Por quê: R$ 8.000 e o "3.000" de exemplo são âncoras altas pra quem tem R$ 1.000–3.000 (o público do dossiê). O catálogo atual nem usa R$ 8.000 (o melhor PC fica em ~R$ 3.600), então o atalho só ancora. R$ 1.000 já tem resposta no Econômico.
- Esforço: P. Quem faz: código (+ conferir testes de `pages.test.tsx`).
- Risco/contra: quem tem R$ 5.000+ digita o valor; perda pequena.
- Votos do painel: SIM 9 / NÃO 1 / ABST 0 — Helena votou NÃO: queria manter um valor alto como referência de teto ("4.000").

#### P06-07 — Diferença em reais nas abas
- Tipo: MUDAR
- O quê: nas abas de `Picks.tsx`, abaixo do preço de "Equilibrado" e "Melhor", mostrar "+R$ 66 que o mais em conta" e, na folha, o que esse valor compra ("SSD de 240 GB em vez de 120 GB").
- Por quê: torna visível o custo marginal, que é o que decide uma compra apertada (Helena e Rafael). Mantém o padrão atual de abrir na "Melhor" sem que ele vire empurrão.
- Esforço: P. Quem faz: código.
- Risco/contra: com uma só opção não há diferença; esconder a linha.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 — Paulo absteve (densidade da aba no celular).

#### P06-08 — Régua de preço no botão de busca
- Tipo: ADICIONAR
- O quê: sob os botões Amazon/Shopee, uma linha: "Referência: R$ 848 na KaBuM! em 24/12. Se achar bem mais caro, a referência ainda pode valer." Quando a referência passar de 7 dias, dizer "preço de 24/12, pode ter mudado".
- Por quê: o preço que a pessoa vê é de uma loja e o botão abre a busca de outra (`storeSearch.ts:70`). Sem régua, ela compra mais caro ou desconfia do site. Com régua, o site vira a referência confiável, que é o ativo que traz a pessoa de volta.
- Esforço: P. Quem faz: código.
- Risco/contra: pode mandar parte dos cliques pra KaBuM!, que não paga. O painel acha que esconder isso custaria mais em confiança do que rende em comissão.
- Votos do painel: SIM 8 / NÃO 1 / ABST 1 — Diego votou NÃO (conflito com a renda); Helena absteve.

#### P06-09 — Uma linha honesta sobre cartão parcelado, sem calculadora
- Tipo: ADICIONAR
- O quê: abaixo do total no cartão (`PickSheet.tsx:259`): "Parcelado com juros, o PC sai mais caro que este total. Se for parcelar, confira se é sem juros." Nada de "10x de R$ X".
- Por quê: o público é o que mais está renegociando dívida (Serasa, 2025). Parcela encolhe o preço na percepção; o site não deve fazer isso, mas também não deve fingir que ninguém parcela.
- Esforço: P. Quem faz: código.
- Risco/contra: alguém pode ler como moralismo; manter a frase curta e neutra.
- Votos do painel: SIM 8 / NÃO 2 / ABST 0 — Helena e Diego votaram NÃO: queriam mostrar a parcela, porque é como o brasileiro compara.

#### P06-10 — "Copiar lista" com o que fica de fora
- Tipo: MUDAR
- O quê: `listText` passa a incluir uma linha "Fora desta conta: monitor, teclado e mouse, fone, Wi-Fi" (o mesmo de `notIncluded`) e, em kit de risco, as linhas da P06-05.
- Por quê: a lista copiada é o que vai pro pai/responsável no WhatsApp (Clara). Hoje ela mostra um total sem o monitor: surpresa depois da compra é a causa nº 1 de arrependimento (Beatriz).
- Esforço: P. Quem faz: código (+ teste em `ConfigCard.test.tsx`/`recommend.test.tsx`).
- Risco/contra: a mensagem fica mais longa; manter em uma linha.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P06-11 — Tirar a contagem gigante de "Com ressalva"
- Tipo: REMOVER
- O quê: em `RecommendResults.tsx:227`, trocar "Com ressalva 47.578" por "Com ressalva" e, se quiser número, "mais de 1.000".
- Por quê: 47.578 opções não ajudam ninguém a decidir e passam a impressão de que a escolha certa está escondida no meio (excesso de opção, Rafael). O que decide já está nas três abas.
- Esforço: P. Quem faz: código.
- Risco/contra: perder a sensação de "o site varreu tudo"; a página de método já explica isso.
- Votos do painel: SIM 8 / NÃO 1 / ABST 1 — Marina votou NÃO (o número passa autoridade); Diego absteve.

#### P06-12 — Jargão traduzido onde aparece
- Tipo: MUDAR
- O quê: "soquete" → "encaixe do processador (soquete)" em `Home.tsx:89` e `Method.tsx:42/44`; na primeira menção de BIOS e dual channel nos avisos, um parêntese curto: "BIOS (o programa interno da placa-mãe)", "dual channel (os dois pentes trabalhando juntos)".
- Por quê: o público inclui quem nunca abriu um PC; termo sem explicação vira medo ou faz a pessoa pular o aviso.
- Esforço: P. Quem faz: código.
- Risco/contra: texto um pouco mais longo no celular.
- Votos do painel: SIM 10 / NÃO 0 / ABST 0.

#### P06-13 — Checklist dos 7 dias depois que as peças chegam
- Tipo: ADICIONAR
- O quê: no guia `/como-montar-pc` (já linkado em `PickSheet.tsx:327`), uma seção curta no topo: "Chegou? Nos primeiros 7 dias: confira modelo e etiqueta, grave a abertura, ligue o PC e teste a memória. Se algo vier errado, peça devolução dentro do prazo pelo site da loja."
- Por quê: transforma o prazo de arrependimento em hábito e reduz a chance de o kit barato virar prejuízo. Satisfação depois da compra é o que gera indicação boca a boca.
- Esforço: P. Quem faz: código (página estática em `frontend/guides`).
- Risco/contra: não dar conselho jurídico além do básico.
- Votos do painel: SIM 9 / NÃO 0 / ABST 1 — Paulo absteve (preferia na folha, não no guia).

### O que o painel NÃO promete
- Nenhuma destas mudanças aumenta a renda de afiliado sozinha; algumas (P06-01, P06-08) podem até reduzir cliques no curto prazo. A aposta é confiança e volta, que o painel não consegue medir sem dados de uso.
- Os avisos não eliminam o risco do kit de vendedor nota 2,7. Enquanto o catálogo não tiver uma opção barata e segura abaixo de R$ 1.800, esse é o ponto mais frágil do site.
- As citações do CDC e da Serasa são de fontes públicas, não parecer jurídico; o texto final precisa ser revisado antes de publicar.
