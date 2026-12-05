---
title: Plan de migración
description: Etapas, scripts, vuelta atrás
aesthetic: especime
category: database
kind: Plan de migración
name: Particionar evento_sefaz
code: MIG-2026-04
version: 0.1
---

::toc

::pagebreak

# Objetivo

Ejecutar la ADR-011: crear la tabla particionada, copiar 2,1 millones de eventos e intercambiar los nombres dentro de la ventana del sábado, sin perder ningún evento de la SEFAZ.

# Ventana y responsables

| Ítem | Valor |
|---|---|
| Ventana | 13.12.2026, de 02:00 a 04:00 |
| Responsable | Marcos Vinícius Pereira |
| Ejecuta | Thiago Nogueira Bastos |
| Emisión durante la ventana | En contingencia (RB-FAT-006) |
| Ensayo en homologación | 06.12.2026, 1 h 12 min |

# Etapas

| Etapa | Qué hace | Estimación | Script |
|---|---|---|---|
| 1 | Pausar la cola nfe.emitir | 1 min | — |
| 2 | Respaldo de evento_sefaz | 15 min | 02_backup.sh |
| 3 | Crear la tabla particionada | 2 min | 03_criar.sql |
| 4 | Copiar los eventos | 48 min | 04_copiar.sql |
| 5 | Intercambiar los nombres | 1 min | 05_trocar.sql |
| 6 | Verificar | 10 min | 06_conferir.sql |
| 7 | Reanudar la cola | 1 min | — |

## Crear la tabla particionada

```sql
BEGIN;
CREATE TABLE evento_sefaz_p (LIKE evento_sefaz INCLUDING ALL)
  PARTITION BY RANGE (recebido_em);
SELECT partman.create_parent('public.evento_sefaz_p', 'recebido_em',
  'native', 'monthly', p_premake := 3);
COMMIT;
```

## Copiar los eventos

```sql
INSERT INTO evento_sefaz_p
SELECT * FROM evento_sefaz
WHERE recebido_em >= '2021-12-01';
ANALYZE evento_sefaz_p;
```

## Intercambiar los nombres

```sql
BEGIN;
LOCK TABLE evento_sefaz IN ACCESS EXCLUSIVE MODE;
ALTER TABLE evento_sefaz RENAME TO evento_sefaz_antiga;
ALTER TABLE evento_sefaz_p RENAME TO evento_sefaz;
COMMIT;
```

# Verificación

| Comprobación | Esperado | Ensayo del 6 dic. |
|---|---|---|
| COUNT(*) igual en las dos tablas | 2.104.388 | 2.104.388 |
| Particiones creadas | 61 | 61 |
| Consulta del portal, p95 | < 60 ms | 41 ms |

# Vuelta atrás

Hasta la etapa 5, basta **descartar** evento_sefaz_p. Después de ella, renombrar de vuelta; la tabla antigua se conserva 14 días antes de borrarse.

```sql
ALTER TABLE evento_sefaz RENAME TO evento_sefaz_p;
ALTER TABLE evento_sefaz_antiga RENAME TO evento_sefaz;
```

# Comunicación

- Aviso a Fiscal y a despacho el jueves anterior.
- Mensaje en el canal #fat-mudancas al abrir y al cerrar la ventana.
- Resultado de la verificación adjunto al cambio GMUD-2026-0198.
