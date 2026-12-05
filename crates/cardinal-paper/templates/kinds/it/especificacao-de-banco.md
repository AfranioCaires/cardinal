---
title: Specifica del database
description: Entità, indici, vincoli
aesthetic: especime
category: database
kind: Specifica del database
name: Specifica del database di fatturazione
code: DOC-BD-007
version: 0.1
---

::toc

::pagebreak

# Panoramica

Entità, chiavi, indici e vincoli del database **faturamento** su PostgreSQL 16, con il modello logico del progetto. Il database serve l'API di Fatturazione, l'Emittente NF-e e il Portale Fiscale; Protheus viene letto dalla replica e mai scritto.

| Voce | Quantità | Note |
|---|---|---|
| Entità | 14 | 5 coprono l'emissione |
| Relazioni | 19 | Tutte con chiave esterna, tranne evento_sefaz |
| Indici | 31 | 6 univoci |
| Vincoli | 46 | Oltre alle chiavi primarie ed esterne |

## Ambienti

| Ambiente | Server | Versione | Backup |
|---|---|---|---|
| Produzione | pg-fat-01.cps | PostgreSQL 16.4 | Continuo, RPO di 5 min |
| Collaudo | pg-fat-hml.cps | PostgreSQL 16.4 | Giornaliero |
| Sviluppo | Container locale | PostgreSQL 16 | Nessuno |

# Modello logico

Cinque delle 14 tabelle coprono l'emissione. **nota_fiscal** è l'unica con una chiave naturale, la chiave di accesso di 44 cifre che la SEFAZ restituisce all'autorizzazione.

::diagram

## Entità

| Tabella | Chiave primaria | Righe al mese | Conservazione |
|---|---|---|---|
| pedido | id | 48 mila | 5 anni |
| nota_fiscal | id | 52 mila | 5 anni |
| item_nota | id | 610 mila | 5 anni |
| evento_sefaz | id, recebido_em | 71 mila | 5 anni, partizionata per mese |
| cliente | id | 300 | Finché attivo |

## Relazioni

- **pedido 1 — N nota_fiscal**: un ordine può generare più di una nota quando la merce esce da due filiali.
- **nota_fiscal 1 — N item_nota**: le righe non cambiano mai dopo l'autorizzazione.
- **nota_fiscal 1 — N evento_sefaz**: autorizzazione, annullamento e lettera di correzione. Senza chiave esterna, a causa del partizionamento (ADR-011).

# Indici

| Tabella | Indice | Colonne | Tipo |
|---|---|---|---|
| nota_fiscal | nf_chave_uq | chave_acesso | UNIQUE |
| nota_fiscal | nf_pedido_ix | pedido_id | B-tree |
| nota_fiscal | nf_status_emitida_ix | status, emitida_em DESC | B-tree |
| item_nota | item_nota_nota_ix | nota_id | B-tree |
| evento_sefaz | evento_nota_tipo_ix | nota_id, tipo | B-tree |
| pedido | pedido_protheus_uq | filial, numero_protheus | UNIQUE |

L'indice **nf_status_emitida_ix** serve l'elenco del Portale Fiscale, che filtra sempre per stato e ordina per ora di autorizzazione.

# Vincoli

| Vincolo | Tabella | Regola |
|---|---|---|
| nf_serie_ck | nota_fiscal | serie BETWEEN 1 AND 889; le serie da 890 a 999 sono riservate al Fisco. |
| nf_numero_uq | nota_fiscal | Numero univoco per filiale e serie. |
| item_valor_ck | item_nota | valor_unit >= 0 e quantidade > 0. |
| evento_imutavel | evento_sefaz | Trigger che rifiuta UPDATE e DELETE. |

# Convenzioni

- Nomi di tabelle e colonne in portoghese, al singolare e in snake_case.
- Ogni tabella ha id di tipo uuid, criado_por e atualizado_em, quest'ultimo mantenuto da un trigger.
- Importi monetari in numeric(14,2); mai in float.
- Date e ore in timestamptz, salvate in UTC.
