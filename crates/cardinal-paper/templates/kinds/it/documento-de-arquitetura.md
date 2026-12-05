---
title: Documento di architettura
description: Contesto, container, decisioni e rischi di un sistema, con i diagrammi del progetto.
aesthetic: especime
---

::toc

::pagebreak

# Introduzione

Descrivi in poche righe **cosa fa il sistema**, per chi e perché esiste. Questo documento registra le decisioni di architettura e deve accompagnare il sistema finché cambia.

## Obiettivi

1. Il principale obiettivo di business che l'architettura deve soddisfare.
2. Un obiettivo di qualità, come disponibilità, prestazioni o sicurezza.
3. Un obiettivo di evoluzione, come la facilità di manutenzione.

## Parti interessate

| Ruolo | Persona o team | Aspettativa |
|---|---|---|
| Prodotto | | Cosa deve sapere dell'architettura |
| Sviluppo | | Cosa deve sapere dell'architettura |
| Operazioni | | Cosa deve sapere dell'architettura |

# Vincoli

- Vincoli tecnici: linguaggi, piattaforme e servizi obbligatori.
- Vincoli dell'organizzazione: scadenze, budget e processi.
- Convenzioni: standard di codice, di documentazione e di versionamento.

# Contesto

Il sistema e le persone e i sistemi esterni con cui comunica. Inserisci qui sotto il diagramma di contesto del progetto.

::diagram

# Container

Le applicazioni, i database e le code che compongono il sistema, con la tecnologia di ciascuno e come comunicano.

::diagram

| Container | Tecnologia | Responsabilità |
|---|---|---|
| | | |

# Decisioni

Registra ogni decisione importante con il contesto, l'opzione scelta e le conseguenze.

> *Decisione 1.* Contesto, opzione scelta, alternative scartate e conseguenze.

# Rischi e debito tecnico

- Un rischio noto, la sua probabilità, il suo impatto e la mitigazione prevista.
- Un debito tecnico e quando va saldato.

---

# Glossario

| Termine | Definizione |
|---|---|
| | |
