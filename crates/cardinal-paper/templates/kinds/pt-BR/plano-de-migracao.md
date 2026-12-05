---
title: Plano de migração
description: Etapas, scripts, volta
aesthetic: especime
category: database
kind: Plano de migração
name: Particionar evento_sefaz
code: MIG-2026-04
version: 0.1
---

::toc

::pagebreak

# Objetivo

Executar a ADR-011: criar a tabela particionada, copiar 2,1 milhões de eventos e trocar os nomes dentro da janela de sábado, sem perder nenhum evento da SEFAZ.

# Janela e responsáveis

| Item | Valor |
|---|---|
| Janela | 13.12.2026, das 02:00 às 04:00 |
| Responsável | Marcos Vinícius Pereira |
| Executa | Thiago Nogueira Bastos |
| Emissão durante a janela | Em contingência (RB-FAT-006) |
| Ensaio em homologação | 06.12.2026, 1 h 12 min |

# Etapas

| Etapa | O que faz | Estimativa | Script |
|---|---|---|---|
| 1 | Pausar a fila nfe.emitir | 1 min | — |
| 2 | Backup de evento_sefaz | 15 min | 02_backup.sh |
| 3 | Criar a tabela particionada | 2 min | 03_criar.sql |
| 4 | Copiar os eventos | 48 min | 04_copiar.sql |
| 5 | Trocar os nomes | 1 min | 05_trocar.sql |
| 6 | Conferir | 10 min | 06_conferir.sql |
| 7 | Retomar a fila | 1 min | — |

## Criar a tabela particionada

```sql
BEGIN;
CREATE TABLE evento_sefaz_p (LIKE evento_sefaz INCLUDING ALL)
  PARTITION BY RANGE (recebido_em);
SELECT partman.create_parent('public.evento_sefaz_p', 'recebido_em',
  'native', 'monthly', p_premake := 3);
COMMIT;
```

## Copiar os eventos

```sql
INSERT INTO evento_sefaz_p
SELECT * FROM evento_sefaz
WHERE recebido_em >= '2021-12-01';
ANALYZE evento_sefaz_p;
```

## Trocar os nomes

```sql
BEGIN;
LOCK TABLE evento_sefaz IN ACCESS EXCLUSIVE MODE;
ALTER TABLE evento_sefaz RENAME TO evento_sefaz_antiga;
ALTER TABLE evento_sefaz_p RENAME TO evento_sefaz;
COMMIT;
```

# Verificação

| Conferência | Esperado | Ensaio de 6 dez. |
|---|---|---|
| COUNT(*) igual nas duas tabelas | 2.104.388 | 2.104.388 |
| Partições criadas | 61 | 61 |
| Consulta do portal, p95 | < 60 ms | 41 ms |

# Volta

Até a etapa 5, basta **descartar** evento_sefaz_p. Depois dela, renomear de volta; a tabela antiga fica 14 dias antes de ser apagada.

```sql
ALTER TABLE evento_sefaz RENAME TO evento_sefaz_p;
ALTER TABLE evento_sefaz_antiga RENAME TO evento_sefaz;
```

# Comunicação

- Aviso ao Fiscal e à expedição na quinta-feira anterior.
- Mensagem no canal #fat-mudancas ao abrir e ao fechar a janela.
- Resultado da conferência anexado à mudança GMUD-2026-0198.
