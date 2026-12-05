---
title: Matrice comparativa
description: Opzioni in colonne, criteri con peso, decisione in fondo
aesthetic: especime
category: decisions
kind: Matrice comparativa
name: Confronto tra code
code: CMP-2026-009
version: 0.1
---

# Domanda

Quale coda porta le richieste di emissione dall'API all'Emittente NF-e, sapendo che la SEFAZ-SP supera i 40 s nelle chiusure e che la filiale di Recife raddoppia il volume a febbraio 2027?

| Opzione | Dove gira |
|---|---|
| RabbitMQ 3.13 | On-premise, già in uso |
| Amazon SQS | Gestito, sa-east-1 |
| Postgres LISTEN | Nel database faturamento |

# Criteri e punteggi

Punteggi da 1 a 5. I pesi sono stati fissati il 12 novembre, prima di assegnare i punteggi, dal comitato di architettura.

| Criterio | Peso | RabbitMQ | SQS | Postgres |
|---|---|---|---|---|
| Consegna con conferma | ×3 | 5, ack manuale | 5, visibility timeout | 2, si perde se nessuno ascolta |
| Rielaborare senza duplicare | ×3 | 4, con chiave ADR-007 | 4, con chiave ADR-007 | 3, tabella outbox |
| Messaggi non recapitabili | ×2 | 5, nativa | 5, nativa | 1, da scrivere a mano |
| Gira nel datacenter di Campinas | ×2 | 5, sì | 1, solo cloud | 5, sì |
| Picco di 12 mila all'ora | ×2 | 5, provato | 5, nessun limite utile | 3, carico sul database |
| Costo mensile | ×1 | 4, VM esistente | 4, circa R$ 90 | 5, R$ 0 |
| Il team la gestisce già | ×1 | 4, 2 persone su 5 | 2, nessuno | 5, tutti |
| **Punteggio ponderato** | | **4,6** | **3,9** | **3,1** |

# Esclusi prima della matrice

| Opzione | Motivo |
|---|---|
| Apache Kafka | Gestire un cluster per 12 mila messaggi all'ora è sproporzionato. |
| Redis Streams | Il Redis attuale gira senza persistenza su disco. |
| NATS JetStream | Nessuno nel team né nel fornitore dell'infrastruttura lo conosce. |

# Evidenze

| Criterio | RabbitMQ | SQS | Postgres |
|---|---|---|---|
| Consegna con ack | 0 perse su 100 mila con l'Emittente riavviato 20 volte. | Stesso test in un account di prova: 0 perse. | Con l'Emittente fermo, il NOTIFY va perso. |
| Picco con Recife | 12.400 all'ora nella prova del 27 nov., p95 di 6,2 s. | Nessun limite pratico; latenza di 18 ms. | L'outbox aggiunge il 9% di scrittura nella chiusura. |

# E se i pesi fossero altri

| Scenario | RabbitMQ | SQS | Postgres |
|---|---|---|---|
| Pesi come sopra | 4,6 | 3,9 | 3,1 |
| Datacenter con peso 0 | 4,6 | 4,4 | 2,8 |
| Costo con peso 3 | 4,6 | 3,9 | 3,3 |
| Team con peso 3 | 4,6 | 3,7 | 3,3 |
| Tutti i pesi uguali | 4,6 | 3,7 | 3,4 |

# Decisione

> RabbitMQ 3.13 sulla VM che già gira a Campinas, con dead letter queue e la chiave idempotente dell'ADR-007.

**Perché non SQS.** Anche andando nel cloud, perde di 0,2. Resta come alternativa se il datacenter di Campinas chiude.

**Perché non Postgres.** È il più economico, ma il NOTIFY non conserva il messaggio; l'outbox che risolverebbe il problema è proprio la coda che staremmo scrivendo.

**Riaprire se** la coda supera i 50 mila messaggi fermi, o se la VM richiede più di un intervento manuale al mese.
