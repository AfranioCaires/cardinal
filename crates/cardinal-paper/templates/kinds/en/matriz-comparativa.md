---
title: Comparison matrix
description: Options in columns, weighted criteria, decision at the end
aesthetic: especime
category: decisions
kind: Comparison matrix
name: Queue comparison
code: CMP-2026-009
version: 0.1
---

# Question

Which queue carries issuing orders from the API to the NF-e Issuer, given that SEFAZ-SP goes past 40 s during the closing periods and that the Recife branch doubles the volume in February 2027?

| Option | Where it runs |
|---|---|
| RabbitMQ 3.13 | On-premises, already in use |
| Amazon SQS | Managed, sa-east-1 |
| Postgres LISTEN | In the faturamento database |

# Criteria and scores

Scores from 1 to 5. The weights were fixed on November 12, before scoring, by the architecture committee.

| Criterion | Weight | RabbitMQ | SQS | Postgres |
|---|---|---|---|---|
| Delivery with acknowledgment | ×3 | 5, manual ack | 5, visibility timeout | 2, lost if nobody listens |
| Reprocess without duplicating | ×3 | 4, with ADR-007 key | 4, with ADR-007 key | 3, outbox table |
| Dead letters | ×2 | 5, native | 5, native | 1, write it by hand |
| Runs in the Campinas data center | ×2 | 5, yes | 1, cloud only | 5, yes |
| Peak of 12k per hour | ×2 | 5, rehearsed | 5, no useful limit | 3, load on the database |
| Monthly cost | ×1 | 4, existing VM | 4, about R$ 90 | 5, R$ 0 |
| Team already operates it | ×1 | 4, 2 of 5 people | 2, nobody | 5, everyone |
| **Weighted score** | | **4.6** | **3.9** | **3.1** |

# Left out before the matrix

| Option | Reason |
|---|---|
| Apache Kafka | Running a cluster for 12k messages per hour is disproportionate. |
| Redis Streams | The current Redis runs without disk persistence. |
| NATS JetStream | Nobody on the team or at the infrastructure vendor knows it. |

# Evidence

| Criterion | RabbitMQ | SQS | Postgres |
|---|---|---|---|
| Delivery with ack | 0 lost in 100k with the Issuer restarted 20 times. | Same test in a test account: 0 lost. | With the Issuer stopped, the NOTIFY is lost. |
| Peak with Recife | 12,400 per hour in the Nov. 27 rehearsal, p95 of 6.2 s. | No practical limit; latency of 18 ms. | The outbox adds 9% in writes at the close. |

# What if the weights were different

| Scenario | RabbitMQ | SQS | Postgres |
|---|---|---|---|
| Weights as above | 4.6 | 3.9 | 3.1 |
| Data center with weight 0 | 4.6 | 4.4 | 2.8 |
| Cost with weight 3 | 4.6 | 3.9 | 3.3 |
| Team with weight 3 | 4.6 | 3.7 | 3.3 |
| All weights equal | 4.6 | 3.7 | 3.4 |

# Decision

> RabbitMQ 3.13 on the VM that already runs in Campinas, with a dead-letter queue and the idempotency key from ADR-007.

**Why not SQS.** Even if we went to the cloud, it loses by 0.2. It stays as an alternative if the Campinas data center closes.

**Why not Postgres.** It is the cheapest, but NOTIFY does not keep the message; the outbox that would fix that is the queue we would be writing.

**Reopen if** the queue goes past 50k stalled messages, or if the VM needs more than one manual intervention per month.
