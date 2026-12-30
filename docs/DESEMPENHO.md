# Classificação de desempenho

Cada processador e placa de vídeo do catálogo ativo tem uma classificação própria do Montaê, de 0 a 10
(`performance_tier`), e uma frase dizendo em que ela se baseia (`performance_basis`). Ela serve só para comparar
montagens entre si e escolher as opções em destaque.

- **Não é um benchmark.** Não copiamos pontuação de terceiros: o PassMark não permite reaproveitar os dados do site, e o
  3DMark (UL) pede autorização para uso promocional.
- **É uma escolha editorial.** A ordem vem de geração, núcleos, frequência, cache, memória e consumo publicados e, quando
  citado, de análise publicada. A distância entre dois números é aproximada.
- **Vale para jogos e uso geral.** Para renderização ou servidor, um Xeon de 12 núcleos pode render mais do que a
  classificação sugere.

## Nota da montagem

Fica em `backend/crates/core/src/mounting/picks.rs` e vai de 0 a 100:

| Parte | Jogos (`games`) | Estudo e trabalho (`work`) |
| --- | --- | --- |
| Placa de vídeo | classificação × 6 | não vale pontos |
| Processador | classificação × 2 | classificação × 6 |
| RAM, com 16 GB ou mais | 12 | 24 |
| SSD, com 480 GB ou mais | 8 | 16 |
| SSD, com 240 GB ou mais | 3 | 8 |

Os pesos são uma escolha editorial, como a classificação. Em estudo e trabalho, a placa de vídeo só aparece quando o
processador não tem vídeo integrado. Quem edita vídeo ou usa 3D depende dela e deve escolher Jogos.

### Placa e processador no mesmo passo

A placa de vídeo conta só até **4 níveis acima do processador**. Com um Ryzen 3 3200G (3), uma RTX 5060 (10) vale como
7: em jogo, o processador não prepara quadros no ritmo dela. Sem esse limite, o "melhor" PC de R$ 6.000 no PIX juntava
as duas peças.

O número é editorial. Foi escolhido para não cortar pares usuais, como Ryzen 5 5500 (6) com RTX 5060 (10), que um teste
de dezembro de 2026 aponta como adequado em 1080p
(https://www.noobfeed.com/hardware/amd-ryzen-5-5500-bottleneck-test-rtx-5070-ti), e i3-12100 (5) com RTX 4060 (9).

O motor também não põe um par além desse limite em destaque nem como próximo passo. Só cortar os pontos não bastava: a
R$ 12.000 no modo Seguro, o equilibrado era um 3200G com RX 7600 (8), que empatava em nota com uma placa nível 7. A
exceção é quem já tem ou fixou as peças e não deixa alternativa no orçamento.

A bancada, a folha do PC e a lista completa avisam quando o par passa do limite (`gpu_outpaces_cpu`), sem bloqueio. A
lista completa mostra esses PCs porque eles funcionam, e alguém pode querer trocar o processador depois.

### O mínimo de SSD e memória

A nota da placa de vídeo compensava qualquer sacrifício: a R$ 6.000, o melhor PC sem kit era uma RTX 4060 com SSD de
120 GB, e a R$ 5.350 aparecia uma RTX 4060 com 8 GB de RAM. Duas regras valem agora, para todas as faixas de preço:

- **SSD de 240 GB ou mais.** O de 120 GB só fica em destaque no PC mais barato de todos, quando custa menos que qualquer
  outro com 240 GB. Em Jogos, nem isso se houver placa de vídeo. O próximo passo segue a mesma regra. O Windows 11 pede
  64 GB (https://www.microsoft.com/pt-br/windows/windows-11-specifications), e um jogo grande de hoje ocupa de 80 a 85 GB:
  Battlefield 6 recomenda 80 (https://ea.com/en/games/battlefield/battlefield-6/system-requirements) e Counter-Strike 2
  pede 85 (https://www.corsair.com/us/cf/explorer/gamer/gaming-pcs/counter-strike-2-system-requirements-and-recommended-specs/).
- **16 GB de RAM para placa de nível 4 ou mais.** Com menos, a placa de vídeo conta por inteiro só até o nível 3, e o que
  passa disso vale metade: a RTX 4060 (9) vale 6. O destaque vai para um PC com 16 GB. Battlefield 6 já pede 16 GB no mínimo, e um teste de janeiro de 2026
  concluiu que 8 GB, em geral, não bastam (https://www.techspot.com/review/3076-how-much-ram-2026/). Quando o orçamento dá
  para uma placa pelo menos tão boa com 16 GB, a de 8 GB nem entra nos destaques. Quando não dá, ela pode aparecer: ainda
  joga mais que uma placa de entrada com 16 GB.

- **Sem RX 550 em Jogos** quando o processador já tem vídeo integrado, ou quando o orçamento dá para uma placa de nível 2 ou
  mais com a memória que ela pede. Eram R$ 730 por uma placa de 2017 que quase não ganha do vídeo integrado. Ela continua
  servindo para dar imagem a processador sem vídeo, como o Ryzen 5 5500.

As páginas "X ou Y: qual comprar?" seguem as mesmas regras: o PC completo delas é o mais barato que cumpre os dois mínimos.

O que ficou de fora, de propósito:

- **RX 580 2048SP (3) ainda sai com 8 GB.** Nas faixas de entrada, exigir 16 GB trocaria a placa por vídeo integrado, que é
  pior para jogar. O PC vem com aviso antes do total.
- **480 GB não é obrigatório.** Com 240 GB cabem o sistema e um ou dois jogos grandes, e um segundo SSD é fácil de pôr
  depois. Exigir 480 GB custaria uma placa inteira em algumas faixas.
- **Peça fixada manda.** Quem já tem um SSD de 120 GB ou 8 GB de RAM continua recebendo opções. Se o orçamento só dá para
  o SSD pequeno, ele aparece, com aviso. Processador que acompanha a placa de vídeo vem antes do tamanho do SSD.

`backend/tests/minimums.rs` varre de R$ 700 a R$ 15.000 sobre o catálogo real, nos dois modos, no cartão e no PIX.

## Opções

- **Mais em conta** (`cheapest`): o menor preço que respeita o mínimo de SSD e ainda serve para o mesmo que o melhor:
  - tem pelo menos 60% da nota dele, ou fica a menos de 6 pontos;
  - em jogos, tem placa de vídeo se o melhor tem uma (vale também para o equilibrado);
  - custa pelo menos 10% a menos, a não ser que seja o PC mais barato de todos;
  - não traz mais avisos de risco que o melhor. Só se nada assim servir entra um com mais avisos.

  A regra anterior era o menor total entre as recomendadas. No modo Econômico, dava o mesmo PC de R$ 846, com processador de
  2012 e vendedor nota 2,7, para quem tinha R$ 900 e para quem tinha R$ 20.000. Os números são editoriais: com 60%, quem tem
  R$ 10.000 vê o PC de R$ 3.494 com RX 580, 16 GB e 480 GB; com 50%, veria um com SSD de 120 GB. O catálogo não guarda a nota
  dos vendedores em campo próprio, só no texto do risco dos kits, então o que conta é o número de avisos.
- **Melhor até R$ X:** a maior nota dentro do orçamento, desde que cada ponto a mais custe até R$ 1.000; em empate, o menor
  preço. Sem esse teto, a R$ 10.000 o melhor trocava a RTX 5060 por uma RTX 4060 em um PC R$ 2.972 mais caro, por 2 pontos.
- **Equilibrado:** o que rende mais pelo que custa entre os dois, com 16 GB de RAM e 480 GB de SSD. Numa reta de preço e
  nota entre o mais em conta e o melhor, é o PC que fica mais acima dela. Abaixo da reta, ir direto ao melhor seria melhor
  negócio, então não há equilibrado. A regra anterior, a maior nota até a metade do caminho, escolhia um PC para jogos de
  R$ 3.055 com RX 550 quando outro, de R$ 3.510, tinha RX 580.

O PC mais barato de todos não some: quando não é opção, sai em `cheapest_within_budget`, e o site o mostra em uma linha, com o
risco, o preço e o link.

Só entram montagens recomendadas, o que no modo Econômico inclui as de kit com risco avisado (`docs/API_CONTRACT.md`). Uma opção só aparece se a nota for maior que a da anterior, então pode haver uma ou duas.

## FPS por jogo

`frontend/src/lib/fps.ts` guarda FPS medido e publicado, com o link, a qualidade e a data. Aparece em `/fps-por-placa-de-video` e na
folha do PC. Regras: só número escrito na página do teste, poucos por fonte, sem estimar nem converter de outra placa, e só quando
a página diz a qualidade. Sites que geram FPS por fórmula (pc-builds, howmanyfps, technical.city em faixas) não valem. O FPS não
entra na nota.

## Mesmo valor no PIX

Quando a busca é no cartão, o motor refaz a conta com o preço no PIX e o mesmo orçamento. Se a melhor opção sobe pelo menos
6 pontos, o site avisa, dizendo também o que piora. Entre R$ 1.300 e R$ 3.300 não havia placa de vídeo que valesse a
pena em 23/12/2026 (a RTX 3050 de 8 GB custava R$ 2.476,82 no PIX e a RX 7600, R$ 2.799,99), então nessa faixa o PIX é o
que mais muda o resultado.

## Próximo passo

A resposta pode sugerir gastar um pouco mais (`next_upgrade`). A sugestão é a montagem que mais ganha pontos por real a
mais que a melhor opção, desde que:

- até R$ 3.000 de orçamento, custe no máximo 20% ou R$ 400 a mais, o que for menor; acima disso, até 25%. Eram 50%: a
  R$ 1.500, o site pedia mais R$ 741, e isso para quem tem o dinheiro contado é cartão;
- ganhe pelo menos 6 pontos, o de uma classe de placa de vídeo, e 5 pontos a cada R$ 1.000;
- não piore processador, RAM, SSD nem placa de vídeo;
- só falte caber no orçamento para ser recomendada.

A mais barata que melhora algo não serve: a R$ 2.500, ela sugeria uma RX 550 por R$ 625 quando a RX 580 custava R$ 1.000.

## Ao cadastrar uma peça

CPU e GPU novas precisam de classificação e base; o teste `picks.rs` cobra. Compare com as peças já classificadas e revise
as vizinhas se a nova ficar entre elas. A escala é relativa ao catálogo: quando entra uma placa melhor que todas, ela vira
a 10 e as outras descem.
