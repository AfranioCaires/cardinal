---
title: Registro de decisión (ADR)
description: Contexto, decisión, alternativas
aesthetic: especime
category: decisions
kind: Registro de decisión
name: Particionar los eventos de la SEFAZ por mes
code: ADR-011
version: 0.1
---

| Número | Estado | Fecha | Decidido por |
|---|---|---|---|
| ADR-011 | Propuesta | 02.12.2026 | Comité de arquitectura |

# Contexto

La tabla evento_sefaz tiene **2,1 millones** de filas y crece 71 mil por mes. La consulta del portal por nota tarda **380 ms** en el p95 y el VACUUM de la tabla pasó de 40 minutos.

La retención fiscal exige guardar 5 años, pero el portal solo consulta los últimos 90 días. La sucursal Recife **duplica el volumen** en febrero de 2027.

# Decisión

> Particionar evento_sefaz por rango de recebido_em, una partición por mes, creada 3 meses antes por pg_partman.

# Alternativas consideradas

| Alternativa | A favor | En contra | Veredicto |
|---|---|---|---|
| Partición mensual | Poda por fecha; VACUUM por partición; archivar es DETACH. | La clave primaria pasa a incluir recebido_em. | **Elegida** |
| Índice BRIN | Una línea de SQL; nada cambia en la aplicación. | No resuelve el VACUUM ni el archivado. | Rechazada |
| Mover al data lake | La base queda pequeña. | El portal pierde el historial; la auditoría fiscal consulta la base. | Rechazada |

# Consecuencias

**Ganancia.** La consulta de 90 días baja a cerca de 40 ms; las particiones con más de 5 años salen con DETACH y van al archivo frío.

**Costo.** La migración exige una ventana de 2 horas (MIG-2026-04) y toda clave foránea hacia evento_sefaz deja de existir.

# Revisión

| Revisor | Área | Voto |
|---|---|---|
| Renata Albuquerque | Arquitectura | Aprobado |
| Thiago Nogueira Bastos | Plataforma | Aprobado |
| Cláudia Regina Monteiro | Finanzas | Aprobado |
| Felipe Sant’Anna | Seguridad | Pendiente |

Revisar en **junio de 2027**, o antes si una partición supera los 5 millones de filas.

---

Relacionadas: ADR-007 (cola de emisión idempotente) y ADR-009 (conciliación en lote nocturno).
