---
title: Dizionario dei dati
description: Colonna per colonna, con esempi
aesthetic: especime
category: database
kind: Dizionario dei dati
name: Dizionario dei dati della Fatturazione ERP
code: DIC-FAT-003
version: 0.1
---

::toc

::pagebreak

# Convenzioni

Tutte le colonne del database **faturamento**, tabella per tabella: tipo, se accetta il nulla, cosa significa e un esempio reale anonimizzato. Gli esempi vengono da settembre-novembre 2026, con CNPJ e nomi sostituiti.

| Voce | Quantità |
|---|---|
| Tabelle | 14 |
| Colonne | 212 |
| Indici | 31 |
| Tipi enumerati | 6 |

# Tabelle di emissione

## nota_fiscal

Una riga per ogni NF-e modello 55. Circa **52 mila** righe al mese; conservazione fiscale di **5 anni**. Chiave primaria id; chiave naturale filial, serie, numero.

| Colonna | Tipo | Nullo | Descrizione | Esempio |
|---|---|---|---|---|
| id | uuid | no | Identificatore interno. | 6f1c…a9e2 |
| pedido_id | uuid | no | Ordine di origine (pedido.id). | 0b77…41d0 |
| serie | smallint | no | Serie della NF-e nella filiale. | 1 |
| numero | int | no | Numero progressivo per serie. | 184302 |
| chave_acesso | char(44) | sì | Chiave della SEFAZ; nulla fino all'autorizzazione. | 3526 1204 … |
| status | nota_status | no | Stato attuale della nota. | autorizada |
| cfop_principal | char(4) | no | CFOP della riga di maggior valore della nota. | 5102 |
| valor_total | numeric(14,2) | no | Somma di item_nota.valor_total. | 12.480,90 |
| filial | char(4) | no | Filiale emittente. | CPS1 |
| protocolo | char(15) | sì | Protocollo di autorizzazione. | 135261204771839 |
| emitida_em | timestamptz | sì | Ora dell'autorizzazione. | 2026-12-03 14:52 |
| cancelada_em | timestamptz | sì | Ora dell'annullamento, se presente. | — |
| criado_por | text | no | Utente o servizio che l'ha creata. | svc-api-fat |
| atualizado_em | timestamptz | no | Ultima modifica, tramite trigger. | 2026-12-03 14:52 |

## item_nota

Una riga per ogni voce della nota. Circa **610 mila** righe al mese; la filiale di Recife dovrebbe raddoppiare il volume a febbraio 2027.

| Colonna | Tipo | Nullo | Descrizione | Esempio |
|---|---|---|---|---|
| id | uuid | no | Identificatore interno. | a40e…7c11 |
| nota_id | uuid | no | Nota a cui appartiene. | 6f1c…a9e2 |
| sku | text | no | Codice del prodotto in Protheus. | CX-ALC-70-1L |
| cfop | char(4) | no | CFOP della voce. | 6102 |
| quantidade | numeric(12,3) | no | Quantità nell'unità di vendita. | 24,000 |
| valor_unit | numeric(14,4) | no | Prezzo unitario al netto delle imposte. | 18,9000 |
| valor_total | numeric(14,2) | no | Quantità per prezzo, con sconti. | 453,60 |

## evento_sefaz

Una riga per ogni evento restituito dalla SEFAZ: autorizzazione, rifiuto, annullamento o lettera di correzione. Partizionata per mese a partire da gennaio 2027.

| Colonna | Tipo | Nullo | Descrizione | Esempio |
|---|---|---|---|---|
| id | uuid | no | Identificatore interno. | 91d3…02bf |
| nota_id | uuid | no | Nota dell'evento, senza chiave esterna. | 6f1c…a9e2 |
| tipo | evento_tipo | no | Tipo dell'evento. | autorizacao |
| codigo | smallint | no | Codice di risposta della SEFAZ. | 100 |
| recebido_em | timestamptz | no | Ora in cui è arrivata la risposta. | 2026-12-03 14:52 |

# Tipi enumerati

## nota_status

| Valore | Significato |
|---|---|
| rascunho | Creata dall'API, non ancora inviata. |
| em_emissao | In coda o in attesa della SEFAZ. |
| autorizada | Autorizzata; ha chiave e protocollo. |
| rejeitada | Rifiutata dalla SEFAZ; può essere corretta e reinviata. |
| cancelada | Annullata entro il termine di legge. |

## evento_tipo

| Valore | Significato |
|---|---|
| autorizacao | Risposta di autorizzazione. |
| rejeicao | Risposta di rifiuto, con il codice. |
| cancelamento | Annullamento omologato. |
| cce | Lettera di correzione elettronica. |

# Cronologia delle modifiche

| Versione | Data | Modifica |
|---|---|---|
| 5 | 01.12.2026 | evento_sefaz diventa partizionata (ADR-011). |
| 4 | 14.11.2026 | Colonna filial in nota_fiscal, per Recife. |
| 3 | 02.10.2026 | Il tipo evento_tipo acquisisce il valore cce. |
