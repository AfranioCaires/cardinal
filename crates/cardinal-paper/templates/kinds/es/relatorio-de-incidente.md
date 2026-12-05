---
title: Informe de incidente
description: Impacto, línea de tiempo, acciones
aesthetic: especime
category: operations
kind: Informe de incidente
name: Notas atascadas en emisión
code: INC-2026-118
version: 0.1
---

| Severidad | Fecha | Duración | Guardia |
|---|---|---|---|
| SEV-2 | 03.12.2026 | 47 min | Thiago Nogueira Bastos |

# Resumen

Una versión de la API envió la serie de la nota como texto; el Emisor la rechazó en silencio y la cola se detuvo por 47 minutos. Ninguna nota de Campinas se emitió en ese intervalo.

> Sin culpables: este informe describe sistemas y decisiones, no personas.

# Impacto

| Medida | Valor |
|---|---|
| Pedidos afectados | 1.284 |
| Notas autorizadas tras el reprocesamiento | 1.191 |
| Mensajes descartados por duplicidad | 93 |
| Cargas que salieron con retraso | 37 |

# Línea de tiempo

| Hora | Evento |
|---|---|
| 13:58 | Despliegue de la API de Facturación 4.18.0 en Campinas. |
| 14:06 | La primera nota queda en En emisión por más de 5 min. |
| 14:11 | La alerta fila_nfe_idade por encima de 300 s se dispara para la guardia. |
| 14:14 | La guardia confirma: el Emisor rechaza el mensaje y no hace ack. |
| 14:19 | Incidente abierto, SEV-2. Fiscal avisado. |
| 14:26 | Causa encontrada: campo serie enviado como texto por la 4.18.0. |
| 14:31 | Se inicia el rollback a la 4.17.2. |
| 14:38 | **Rollback concluido; las notas nuevas se emiten con normalidad.** |
| 14:45 | Reprocesamiento de los 1.284 mensajes atascados (RB-FAT-006). |
| 14:53 | Cola vacía. 1.191 notas autorizadas, 93 descartadas por duplicidad. |

# Causa raíz

La versión 4.18.0 cambió el serializador y pasó a enviar "serie": "1" en lugar de "serie": 1. El Emisor rechazó el mensaje sin una cola de mensajes muertos, por lo que nada apareció en los errores.

La prueba de contrato entre la API y el Emisor **no existía**; la prueba unitaria usaba el mismo serializador en ambos lados.

# Acciones

| N.º | Acción | Responsable | Plazo | Estado |
|---|---|---|---|---|
| 1 | Cola de mensajes muertos para nfe.emitir. | Thiago N. Bastos | 10 dic. | Concluida |
| 2 | Prueba de contrato API ↔ Emisor en el CI. | Renata Albuquerque | 17 dic. | En curso |
| 3 | Alerta de antigüedad de la cola en 120 s, no 300 s. | Thiago N. Bastos | 6 dic. | Concluida |
| 4 | Despliegue canario solo en Campinas por 30 min. | Felipe Sant’Anna | 20 dic. | Abierta |
| 5 | Aviso a Fiscal con más de 100 notas atascadas. | Luíza F. de Carvalho | 13 dic. | Abierta |
| 6 | Revisar la ADR-007 con el caso de mensaje rechazado. | Renata Albuquerque | 15 dic. | Abierta |

# Qué funcionó

- El rollback tomó 7 minutos, como preveía el runbook.
- El reprocesamiento no duplicó ninguna nota, gracias a la clave idempotente de la ADR-007.
- Fiscal fue avisado antes de que llamara el primer cliente.
