---
title: Onboarding tecnico
description: Architettura, ambiente, prima settimana
aesthetic: especime
category: operations
kind: Guida di onboarding
name: Onboarding nel team di Fatturazione
code: ONB-FAT-001
version: 0.1
---

::toc

::pagebreak

# Benvenuto

Questa guida è per chi entra nel team Piattaforma. Alla fine della prima settimana avrai il sistema in funzione sulla tua macchina, saprai dove si trova ogni pezzo e avrai pubblicato la tua prima modifica in produzione, con qualcuno accanto.

> [!TIP]
> Se qualcosa qui non funziona, l'errore è della guida. Correggila lo stesso giorno: è un'ottima prima modifica.

# Contesto

L'ERP di fatturazione riceve gli ordini chiusi in Protheus 12, emette la NF-e presso la SEFAZ-SP e conserva il protocollo di ogni nota. Serve Campinas, Santos e Recife, con picchi di **12 mila note all'ora** alla chiusura del mese. Una nota bloccata è un camion fermo: per questo la coda ha un allarme e un reperibile.

# L'architettura in una pagina

Il Portale Fiscale parla solo con l'API. L'API salva la nota e pubblica l'emissione in coda; l'Emittente NF-e consuma la coda, firma l'XML e chiama la SEFAZ. Il perché di ogni scelta è in DOC-ARQ-014.

::diagram

# Ambiente locale

Il venerdì prima di cominciare chiedi l'accesso a GitLab, alla VPN e al vault di collaudo. Senza il certificato di prova l'Emittente non parte.

```sh
git clone git@gitlab.interno:faturamento/fat-infra.git
cd fat-infra && make bootstrap
docker compose up -d postgres rabbitmq sefaz-simulada
```

```sh
cd ../fat-api && cargo run
cd ../emissor-nfe && cargo run -- --sefaz http://localhost:8089
```

Funziona quando un ordine di esempio (`fat-ops pedido criar --exemplo`) compare nel Portale come Autorizzata in meno di 10 s.

# Repository e servizi

| Repository | Che cos'è | Tecnologia | Responsabile |
|---|---|---|---|
| fat-api | Ordini, note e pubblicazione in coda | Rust · axum | Renata Albuquerque |
| emissor-nfe | Firma e trasmissione alla SEFAZ | Rust · tokio | Thiago Nogueira Bastos |
| portal-fiscal | Consultazione e riemissione | React 18 | Felipe Sant’Anna |
| fat-infra | Compose, Kubernetes e allarmi | YAML | Thiago Nogueira Bastos |
| fat-ops | Riga di comando per le operazioni | Rust | Team Piattaforma |

| Ambiente | Indirizzo | Chi può rilasciare |
|---|---|---|
| Locale | localhost:5173 | Tu |
| Collaudo | collaudo.fatturazione.interno | Chiunque nel team |
| Produzione | fatturazione.interno | La pipeline, con un'approvazione |

# Convenzioni

- Una modifica per merge request, piccola, con il motivo nella descrizione.
- Commit secondo Conventional Commits: `feat(api): …`, `fix(emissor): …`.
- Il test di contratto tra API ed Emittente è obbligatorio quando cambia il messaggio (vedi INC-2026-118).
- Una decisione difficile da annullare richiede un'ADR prima del codice.
- Niente rilasci il venerdì dopo le 15:00 né negli ultimi tre giorni del mese.

# Prima settimana

| Giorno | Attività | Fatto quando |
|---|---|---|
| 1 | Accessi, ambiente locale e pranzo con il team. | La nota di esempio viene autorizzata. |
| 2 | Leggere DOC-ARQ-014 e il rapporto INC-2026-118. | Sai spiegare la coda in cinque minuti. |
| 3 | Affiancare il reperibile e provare l'RB-FAT-006. | La coda di collaudo torna a zero. |
| 4 | Prendere un'attività etichettata prima-modifica. | Merge request aperta. |
| 5 | Rilasciare in produzione con il tuo tutor. | La modifica è online e hai annotato cosa mancava in questa guida. |

# A chi chiedere

| Argomento | Persona | Dove |
|---|---|---|
| Architettura e decisioni | Renata Albuquerque | #fat-arquitetura |
| Coda, rilasci e reperibilità | Thiago Nogueira Bastos | #fat-plataforma |
| Norme fiscali | Luíza Fernandes de Carvalho | #fiscal-duvidas |
| Dati e report | Marcos Vinícius Pereira | #fat-dados |
| Accessi e segreti | Felipe Sant’Anna | Ticket alla Sicurezza |

Sei bloccato da più di mezz'ora? Chiedi nel canale, con il comando che hai eseguito e l'errore. Nessuno si aspetta che ci arrivi da solo.

---

# Glossario

| Termine | Definizione |
|---|---|
| NF-e | Fattura elettronica, autorizzata dalla SEFAZ dello stato |
| SEFAZ | Ufficio delle imposte statale |
| SC5 | Tabella degli ordini di vendita di Protheus |
| Idempotenza | Un nuovo invio non emette una seconda nota |
| Tutor | Chi ti affianca nel primo mese |
