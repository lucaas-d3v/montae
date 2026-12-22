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

Na bancada, quem junta duas peças além desse limite recebe um aviso (`gpu_outpaces_cpu`), sem bloqueio.

## Opções

- **Mais barato:** o menor total entre as recomendadas.
- **Equilibrado:** a maior nota gastando até a metade do caminho entre o mais barato e o melhor, com 16 GB de RAM e 480 GB
  de SSD.
- **Melhor até R$ X:** a maior nota dentro do orçamento; em empate, o menor preço.

Só entram montagens recomendadas, o que no modo Econômico inclui as de kit com risco avisado (`docs/API_CONTRACT.md`). Uma opção só aparece se a nota for maior que a da anterior, então pode haver uma ou duas.

## Próximo passo

A resposta pode sugerir gastar um pouco mais (`next_upgrade`). A sugestão é a montagem que mais ganha pontos por real a
mais que a melhor opção, desde que:

- passe do orçamento em até 50%;
- ganhe pelo menos 6 pontos, o de uma classe de placa de vídeo, e 5 pontos a cada R$ 1.000;
- não piore processador, RAM, SSD nem placa de vídeo;
- só falte caber no orçamento para ser recomendada.

A mais barata que melhora algo não serve: a R$ 2.500, ela sugeria uma RX 550 por R$ 625 quando a RX 580 custava R$ 1.000.

## Ao cadastrar uma peça

CPU e GPU novas precisam de classificação e base; o teste `picks.rs` cobra. Compare com as peças já classificadas e revise
as vizinhas se a nova ficar entre elas. A escala é relativa ao catálogo: quando entra uma placa melhor que todas, ela vira
a 10 e as outras descem.
