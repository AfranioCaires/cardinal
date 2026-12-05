---
title: Preguntas y respuestas
description: Preguntas numeradas por tema, con estado y responsable
aesthetic: especime
category: decisions
kind: Preguntas y respuestas
name: Preguntas sobre la migración de Protheus
code: FAQ-MIG-002
version: 0.1
---

Lo que más preguntó el equipo de Facturación desde que Protheus 12 pasó a solo lectura, el 3 de noviembre. Respuestas breves; el detalle está en el plan MIG-2026-04.

::toc

::pagebreak

# Plazos y corte

## Q01 ¿Cuándo deja Protheus de emitir notas definitivamente?

El **28 de febrero de 2027**, a las 22:00. Después de eso sigue abierto solo para consulta.

*Respondida por Thiago Nogueira Bastos el 12.11.2026.*

## Q02 ¿Qué pasa con un pedido abierto en el cambio?

Los pedidos abiertos en Protheus a las 22:00 del día 28 se copian a Facturación en la carga del domingo y se emiten desde allí.

*Respondida por Marcos Vinícius Pereira el 14.11.2026.*

## Q03 ¿La sucursal Recife migra junto con las demás o después?

Aún no está decidido. Depende del ensayo de carga de enero.

*Abierta. Responsable: Renata Albuquerque. Plazo: 15.01.2027.*

# Datos

## Q04 ¿Las NF-e de los últimos 5 años pasan a la base nueva?

Pasan los XML y los campos que muestra el portal. El resto queda en Protheus, que sigue disponible para consulta.

*Respondida por Marcos Vinícius Pereira el 18.11.2026.*

## Q05 ¿Quién corrige los clientes duplicados antes de la carga?

Datos Maestros, con la lista que Plataforma genera todos los lunes. Hoy hay 1.137 duplicados.

*Respondida por Patrícia Lemos Duarte el 20.11.2026.*

# Fiscal

## Q06 ¿Quién firma con el certificado A1 después del corte?

**El Emisor nuevo, con el mismo certificado.** El A1 de cada sucursal sale del disco de la máquina antigua y pasa a la bóveda de claves.

*Respondida por Luíza Fernandes de Carvalho el 19.11.2026.*

## Q07 ¿La carta de corrección cambia de pantalla?

Todavía no lo sabemos. Si el Portal Fiscal no tiene la función antes del 15 de febrero, la carta de corrección sigue en Protheus por 60 días.

*Abierta. Responsable: Ana Beatriz Coutinho. Plazo: 15.02.2027.*

# Pre-mortem

## Q08 Si la migración sale mal en marzo, ¿cuál habrá sido el motivo?

Hicimos el ejercicio el 25 de noviembre con ocho personas. Las tres causas más citadas, con la señal que avisaría temprano:

| Causa probable | Votos | Señal temprana |
|---|---|---|
| La carga de 5 años de XML no termina en la ventana. | 6 de 8 | El ensayo del 12 ene. pasa de 4 h. |
| Comisión calculada sin las notas nuevas. | 5 de 8 | La vista previa de febrero sale menor que la de enero. |
| Certificado de Recife solo en el servidor viejo. | 3 de 8 | El Emisor no lista la sucursal REC1. |

*Respondida por Renata Albuquerque el 25.11.2026.*
