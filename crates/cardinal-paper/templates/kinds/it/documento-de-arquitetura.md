---
title: Documento di architettura
description: Contesto, container, dati, decisioni
aesthetic: especime
category: architecture
name: Architettura dell'ERP di fatturazione
code: DOC-ARQ-014
version: 0.1
---

::toc

::pagebreak

# Introduzione

L'ERP di fatturazione riceve gli ordini chiusi in Protheus 12, emette la NF-e presso la SEFAZ-SP e conserva il protocollo di ogni fattura. Serve le tre filiali (Campinas, Santos e Recife) e sostituisce l'emissione oggi eseguita dentro Protheus, che si blocca nelle chiusure di mese.

## Obiettivi

1. Emettere **12 mila fatture all'ora** in chiusura senza trattenere l'ordine in Protheus.
2. Non emettere mai la stessa fattura due volte, nemmeno quando la SEFAZ restituisce un timeout.
3. Cambiare l'emittente o la coda senza toccare l'API né il database.

## Parti interessate

| Ruolo | Persona o team | Aspettativa |
|---|---|---|
| Prodotto | Renata Albuquerque | Chiusura senza coda ferma in Protheus |
| Sviluppo | Team Piattaforma | Contratti stabili tra API, coda ed emittente |
| Operazioni | Thiago Nogueira Bastos | Reinvio sicuro e allarme prima che chiami il cliente |
| Fiscale | Cláudia Regina Monteiro | Protocollo e XML conservati per 5 anni |

# Vincoli

- Il certificato A1 di ogni filiale resta nel data center di Campinas e non ne esce.
- La SEFAZ-SP supera i 40 s di risposta nelle chiusure; nessuna chiamata del portale può attenderla.
- Rust per i servizi nuovi; PostgreSQL 16 e RabbitMQ 3.13, che le operazioni già mantengono.

# Contesto

L'analista fiscale usa il Portale Fiscale; Protheus 12 consegna gli ordini SC5 ogni 5 minuti; la SEFAZ-SP autorizza le fatture.

::diagram

# Container

Il Portale Fiscale parla solo con l'API. L'API salva la fattura e pubblica l'emissione nella coda; l'Emittente NF-e consuma la coda, firma l'XML e chiama la SEFAZ.

::diagram

| Container | Tecnologia | Responsabilità |
|---|---|---|
| Portale Fiscale | SPA · React 18 | Consultazione e riemissione |
| API di fatturazione | Rust · axum | Ordini, fatture e pubblicazione nella coda |
| Coda di emissione | RabbitMQ 3.13 | Emissioni in sospeso e messaggi morti |
| Emittente NF-e | Rust · tokio | Firma e trasmissione alla SEFAZ |
| Database di fatturazione | PostgreSQL 16 | Ordini, fatture, eventi e protocolli |

# Decisioni

> *ADR-007 · Coda di emissione idempotente.* Ogni emissione porta una chiave salvata prima della chiamata alla SEFAZ; un reinvio con la stessa chiave consulta il protocollo invece di emettere di nuovo. Accettata il 18.11.2026.

> *ADR-011 · Partizionare gli eventi della SEFAZ per mese.* La tabella evento_sefaz passa ad avere una partizione per mese, creata 3 mesi prima. Proposta il 02.12.2026.

# Rischi e debito tecnico

- La filiale di Recife raddoppia il volume a febbraio 2027; la prova del 27 novembre è arrivata a 12.400 fatture all'ora con un p95 di 6,2 s.
- Protheus consegna ancora gli ordini via file ogni 5 minuti; il passaggio agli eventi è rimandato al secondo trimestre.

---

# Glossario

| Termine | Definizione |
|---|---|
| NF-e | Fattura elettronica, autorizzata dalla SEFAZ dello stato |
| SC5 | Tabella degli ordini di vendita di Protheus |
| Protocollo | Numero che la SEFAZ restituisce quando autorizza la fattura |
