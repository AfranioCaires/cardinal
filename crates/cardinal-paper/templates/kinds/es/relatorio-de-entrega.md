---
title: Informe de entrega
description: Alcance, decisiones, calidad, firma
aesthetic: especime
category: operations
kind: Informe de entrega
name: Nuevo emisor de NF-e
code: ENT-FAT-2027-01
version: 0.1
---

::toc

::pagebreak

# Resumen

El nuevo Emisor NF-e está en producción en Campinas desde el **14 de enero de 2027** y reemplaza la emisión que se hacía dentro de Protheus. En su primer cierre de mes llegó a 9.870 notas por hora en el pico, sin ninguna atascada. Recife entra en la siguiente fase.

| Dato | Valor |
|---|---|
| Periodo | 05.10.2026 a 29.01.2027 |
| Versión entregada | 4.19.0 |
| Responsable | Renata Albuquerque |
| Estado | Entregado, con pendientes |

# Qué se entregó

- Emisión por cola idempotente, con reenvío seguro tras un tiempo de espera agotado.
- Portal Fiscal con consulta y reemisión de notas.
- Alertas de antigüedad de la cola y de mensajes rechazados, con el runbook RB-FAT-006.
- Migración de 2,1 millones de eventos de la SEFAZ sin pérdidas.

# Alcance frente al plan

| Entregable | Previsto | Real | Estado |
|---|---|---|---|
| Emisor en Campinas | 13.01 | 14.01 | Entregado |
| Portal Fiscal | 13.01 | 14.01 | Entregado |
| Anulación desde el Portal | 13.01 | — | Pasa a la fase 2 |
| Sucursal de Recife | feb. 2027 | — | Fuera de esta entrega |
| Cola de mensajes muertos | no previsto | 10.12 | Añadida tras INC-2026-118 |

# Decisiones

::adr

> *ADR-007 · Cola de emisión idempotente.* Cada emisión lleva una clave guardada antes de llamar a la SEFAZ; un reenvío consulta el protocolo en lugar de emitir otra vez.

> *ADR-011 · Particionar los eventos de la SEFAZ por mes.* Mantiene rápida la consulta del Portal y deja el archivado a 5 años en un solo comando.

# Arquitectura entregada

La API guarda la nota y la publica en la cola; el Emisor la consume, firma el XML y llama a la SEFAZ. El diagrama sigue el modelo del proyecto.

::diagram

# Modelo de datos

::diagram

::entities

# Calidad y pruebas

::check

| Comprobación | Objetivo | Resultado |
|---|---|---|
| Ensayo de carga | 12.000 notas/h | 12.400 notas/h, p95 de 6,2 s |
| Pruebas de contrato API ↔ Emisor | todas en el CI | 38 de 38 superadas |
| Notas duplicadas en el cierre | 0 | 0 |
| Tiempo de rollback ensayado | hasta 10 min | 7 min |

# Problemas conocidos

| N.º | Problema | Solución provisional | Plazo |
|---|---|---|---|
| 1 | Si la SEFAZ-SP tarda más de 40 s, la confirmación llega tarde a la pantalla. | El Portal muestra En emisión y se actualiza solo. | Sin fecha, depende de la SEFAZ |
| 2 | La anulación todavía se hace en Protheus. | Fiscal sigue el procedimiento anterior. | 26.02.2027 |
| 3 | El aviso del certificado A1 solo llega por correo. | Revisión semanal los lunes. | 12.02.2027 |

# Próximos pasos

1. Anulación desde el Portal Fiscal, antes del 26 de febrero.
2. Recife en producción antes del pico de volumen, tras un ensayo de 15 mil notas por hora.
3. Apagar el emisor antiguo de Protheus después de 30 días sin uso.

# Aceptación

| Nombre | Papel | Fecha | Dictamen |
|---|---|---|---|
| Cláudia Regina Monteiro | Patrocinadora | | |
| Luíza Fernandes de Carvalho | Fiscal | | |
| Thiago Nogueira Bastos | Operación | | |
| Renata Albuquerque | Responsable de la entrega | | |

Aceptar con reservas deja cada reserva anotada como punto en los próximos pasos.
