---
title: Rapporto di incidente
description: Impatto, cronologia, azioni
aesthetic: especime
category: operations
kind: Rapporto di incidente
name: Note bloccate in emissione
code: INC-2026-118
version: 0.1
---

| Gravità | Data | Durata | Reperibile |
|---|---|---|---|
| SEV-2 | 03.12.2026 | 47 min | Thiago Nogueira Bastos |

# Sintesi

Una versione dell'API ha inviato la serie della nota come testo; l'Emittente l'ha rifiutata in silenzio e la coda si è fermata per 47 minuti. In questo intervallo non è stata emessa nessuna nota di Campinas.

> Nessun colpevole: questo rapporto descrive sistemi e decisioni, non persone.

# Impatto

| Misura | Valore |
|---|---|
| Ordini coinvolti | 1.284 |
| Note autorizzate dopo la rielaborazione | 1.191 |
| Messaggi scartati perché duplicati | 93 |
| Carichi partiti in ritardo | 37 |

# Cronologia

| Ora | Evento |
|---|---|
| 13:58 | Deploy dell'API di Fatturazione 4.18.0 a Campinas. |
| 14:06 | La prima nota resta In emissione per più di 5 min. |
| 14:11 | L'allarme fila_nfe_idade sopra i 300 s scatta per il reperibile. |
| 14:14 | Il reperibile conferma: l'Emittente rifiuta il messaggio e non fa ack. |
| 14:19 | Incidente aperto, SEV-2. Fiscale avvisato. |
| 14:26 | Causa individuata: campo serie inviato come testo dalla 4.18.0. |
| 14:31 | Avviato il rollback alla 4.17.2. |
| 14:38 | **Rollback completato; le nuove note vengono emesse normalmente.** |
| 14:45 | Rielaborazione dei 1.284 messaggi bloccati (RB-FAT-006). |
| 14:53 | Coda vuota. 1.191 note autorizzate, 93 scartate perché duplicate. |

# Causa radice

La versione 4.18.0 ha cambiato il serializzatore e ha iniziato a inviare "serie": "1" invece di "serie": 1. L'Emittente ha rifiutato il messaggio senza una dead letter queue, quindi negli errori non è comparso nulla.

Il test di contratto tra API ed Emittente **non esisteva**; il test unitario usava lo stesso serializzatore su entrambi i lati.

# Azioni

| N. | Azione | Responsabile | Scadenza | Stato |
|---|---|---|---|---|
| 1 | Dead letter queue per nfe.emitir. | Thiago N. Bastos | 10 dic. | Completata |
| 2 | Test di contratto API ↔ Emittente nella CI. | Renata Albuquerque | 17 dic. | In corso |
| 3 | Allarme sull'età della coda a 120 s, non 300 s. | Thiago N. Bastos | 6 dic. | Completata |
| 4 | Deploy canary solo a Campinas per 30 min. | Felipe Sant’Anna | 20 dic. | Aperta |
| 5 | Avviso al Fiscale oltre 100 note bloccate. | Luíza F. de Carvalho | 13 dic. | Aperta |
| 6 | Rivedere l'ADR-007 con il caso del messaggio rifiutato. | Renata Albuquerque | 15 dic. | Aperta |

# Cosa ha funzionato

- Il rollback ha richiesto 7 minuti, come previsto dal runbook.
- La rielaborazione non ha duplicato nessuna nota, grazie alla chiave idempotente dell'ADR-007.
- Il Fiscale è stato avvisato prima che telefonasse il primo cliente.
