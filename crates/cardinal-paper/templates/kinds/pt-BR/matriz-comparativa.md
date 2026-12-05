---
title: Matriz comparativa
description: Opções em colunas, critérios com peso, decisão no fim
aesthetic: especime
category: decisions
kind: Matriz comparativa
name: Comparativo de filas
code: CMP-2026-009
version: 0.1
---

# Pergunta

Qual fila leva os pedidos de emissão da API ao Emissor NF-e, sabendo que a SEFAZ-SP passa de 40 s nos fechamentos e que a filial Recife dobra o volume em fevereiro de 2027?

| Opção | Onde roda |
|---|---|
| RabbitMQ 3.13 | On-premise, já em uso |
| Amazon SQS | Gerenciado, sa-east-1 |
| Postgres LISTEN | No banco faturamento |

# Critérios e notas

Notas de 1 a 5. Os pesos foram fixados em 12 de novembro, antes de pontuar, pelo comitê de arquitetura.

| Critério | Peso | RabbitMQ | SQS | Postgres |
|---|---|---|---|---|
| Entrega com confirmação | ×3 | 5, ack manual | 5, visibility timeout | 2, perde se ninguém ouve |
| Reprocessar sem duplicar | ×3 | 4, com chave ADR-007 | 4, com chave ADR-007 | 3, tabela outbox |
| Mensagens mortas | ×2 | 5, nativa | 5, nativa | 1, escrever à mão |
| Roda no datacenter de Campinas | ×2 | 5, sim | 1, só nuvem | 5, sim |
| Pico de 12 mil por hora | ×2 | 5, ensaiado | 5, sem limite útil | 3, carga no banco |
| Custo mensal | ×1 | 4, VM existente | 4, cerca de R$ 90 | 5, R$ 0 |
| Equipe já opera | ×1 | 4, 2 de 5 pessoas | 2, ninguém | 5, todos |
| **Nota ponderada** | | **4,6** | **3,9** | **3,1** |

# Ficaram de fora antes da matriz

| Opção | Motivo |
|---|---|
| Apache Kafka | Operar um cluster para 12 mil mensagens por hora é desproporcional. |
| Redis Streams | O Redis atual roda sem persistência em disco. |
| NATS JetStream | Ninguém na equipe nem no fornecedor de infraestrutura conhece. |

# Evidências

| Critério | RabbitMQ | SQS | Postgres |
|---|---|---|---|
| Entrega com ack | 0 perdidas em 100 mil com o Emissor reiniciado 20 vezes. | Mesmo teste em conta de teste: 0 perdidas. | Com o Emissor parado, o NOTIFY se perde. |
| Pico com Recife | 12.400 por hora no ensaio de 27 nov., p95 de 6,2 s. | Sem limite prático; latência de 18 ms. | A outbox soma 9% de escrita no fechamento. |

# E se os pesos fossem outros

| Cenário | RabbitMQ | SQS | Postgres |
|---|---|---|---|
| Pesos como acima | 4,6 | 3,9 | 3,1 |
| Datacenter com peso 0 | 4,6 | 4,4 | 2,8 |
| Custo com peso 3 | 4,6 | 3,9 | 3,3 |
| Equipe com peso 3 | 4,6 | 3,7 | 3,3 |
| Todos os pesos iguais | 4,6 | 3,7 | 3,4 |

# Decisão

> RabbitMQ 3.13 na VM que já roda em Campinas, com fila de mensagens mortas e a chave idempotente da ADR-007.

**Por que não SQS.** Mesmo se fôssemos à nuvem, perde por 0,2. Fica como alternativa se o datacenter de Campinas fechar.

**Por que não Postgres.** É o mais barato, mas o NOTIFY não guarda a mensagem; a outbox que resolveria isso é a fila que estaríamos escrevendo.

**Reabrir se** a fila passar de 50 mil mensagens paradas, ou se a VM precisar de mais de uma intervenção manual por mês.
