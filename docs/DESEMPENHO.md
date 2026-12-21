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

| Parte | Pontos |
| --- | --- |
| Placa de vídeo | classificação × 6 |
| Processador | classificação × 2 |
| RAM | 12 com 16 GB ou mais |
| SSD | 8 com 480 GB ou mais; 3 com 240 GB ou mais |

## Opções

- **Mais barato:** o menor total entre as recomendadas.
- **Equilibrado:** a maior nota gastando até a metade do caminho entre o mais barato e o melhor, com 16 GB de RAM e 480 GB
  de SSD.
- **Melhor até R$ X:** a maior nota dentro do orçamento; em empate, o menor preço.

Só entram montagens recomendadas. Uma opção só aparece se a nota for maior que a da anterior, então pode haver uma ou duas.

## Ao cadastrar uma peça

CPU e GPU novas precisam de classificação e base; o teste `picks.rs` cobra. Compare com as peças já classificadas e revise
as vizinhas se a nova ficar entre elas.
