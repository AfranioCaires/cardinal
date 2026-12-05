---
title: Matriz comparativa
description: Opciones en columnas, criterios con peso, decisión al final
aesthetic: especime
category: decisions
kind: Matriz comparativa
name: Comparativo de colas
code: CMP-2026-009
version: 0.1
---

# Pregunta

¿Qué cola lleva los pedidos de emisión de la API al Emisor NF-e, sabiendo que la SEFAZ-SP supera los 40 s en los cierres y que la sucursal Recife duplica el volumen en febrero de 2027?

| Opción | Dónde corre |
|---|---|
| RabbitMQ 3.13 | On-premise, ya en uso |
| Amazon SQS | Gestionado, sa-east-1 |
| Postgres LISTEN | En la base faturamento |

# Criterios y notas

Notas de 1 a 5. Los pesos los fijó el comité de arquitectura el 12 de noviembre, antes de puntuar.

| Criterio | Peso | RabbitMQ | SQS | Postgres |
|---|---|---|---|---|
| Entrega con confirmación | ×3 | 5, ack manual | 5, visibility timeout | 2, se pierde si nadie escucha |
| Reprocesar sin duplicar | ×3 | 4, con clave ADR-007 | 4, con clave ADR-007 | 3, tabla outbox |
| Mensajes muertos | ×2 | 5, nativa | 5, nativa | 1, escribirla a mano |
| Corre en el datacenter de Campinas | ×2 | 5, sí | 1, solo nube | 5, sí |
| Pico de 12 mil por hora | ×2 | 5, ensayado | 5, sin límite útil | 3, carga en la base |
| Costo mensual | ×1 | 4, VM existente | 4, cerca de R$ 90 | 5, R$ 0 |
| El equipo ya lo opera | ×1 | 4, 2 de 5 personas | 2, nadie | 5, todos |
| **Nota ponderada** | | **4,6** | **3,9** | **3,1** |

# Quedaron fuera antes de la matriz

| Opción | Motivo |
|---|---|
| Apache Kafka | Operar un clúster para 12 mil mensajes por hora es desproporcionado. |
| Redis Streams | El Redis actual corre sin persistencia en disco. |
| NATS JetStream | Nadie en el equipo ni en el proveedor de infraestructura lo conoce. |

# Evidencias

| Criterio | RabbitMQ | SQS | Postgres |
|---|---|---|---|
| Entrega con ack | 0 perdidos en 100 mil con el Emisor reiniciado 20 veces. | Misma prueba en cuenta de prueba: 0 perdidos. | Con el Emisor detenido, el NOTIFY se pierde. |
| Pico con Recife | 12.400 por hora en el ensayo del 27 nov., p95 de 6,2 s. | Sin límite práctico; latencia de 18 ms. | La outbox suma 9% de escritura en el cierre. |

# Y si los pesos fueran otros

| Escenario | RabbitMQ | SQS | Postgres |
|---|---|---|---|
| Pesos como arriba | 4,6 | 3,9 | 3,1 |
| Datacenter con peso 0 | 4,6 | 4,4 | 2,8 |
| Costo con peso 3 | 4,6 | 3,9 | 3,3 |
| Equipo con peso 3 | 4,6 | 3,7 | 3,3 |
| Todos los pesos iguales | 4,6 | 3,7 | 3,4 |

# Decisión

> RabbitMQ 3.13 en la VM que ya corre en Campinas, con cola de mensajes muertos y la clave idempotente de la ADR-007.

**Por qué no SQS.** Aun si fuéramos a la nube, pierde por 0,2. Queda como alternativa si el datacenter de Campinas cierra.

**Por qué no Postgres.** Es el más barato, pero el NOTIFY no guarda el mensaje; la outbox que lo resolvería es la cola que estaríamos escribiendo.

**Reabrir si** la cola supera los 50 mil mensajes detenidos, o si la VM necesita más de una intervención manual por mes.
