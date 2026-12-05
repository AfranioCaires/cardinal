---
title: Diccionario de datos
description: Columna a columna, con ejemplos
aesthetic: especime
category: database
kind: Diccionario de datos
name: Diccionario de datos de Facturación ERP
code: DIC-FAT-003
version: 0.1
---

::toc

::pagebreak

# Convenciones

Todas las columnas de la base **faturamento**, tabla por tabla: tipo, si acepta nulo, qué significa y un ejemplo real anonimizado. Los ejemplos son de septiembre a noviembre de 2026, con CNPJ y nombres cambiados.

| Ítem | Cantidad |
|---|---|
| Tablas | 14 |
| Columnas | 212 |
| Índices | 31 |
| Tipos enumerados | 6 |

# Tablas de emisión

## nota_fiscal

Una fila por NF-e modelo 55. Cerca de **52 mil** filas por mes; retención fiscal de **5 años**. Clave primaria id; clave natural filial, serie, numero.

| Columna | Tipo | Nulo | Descripción | Ejemplo |
|---|---|---|---|---|
| id | uuid | no | Identificador interno. | 6f1c…a9e2 |
| pedido_id | uuid | no | Pedido de origen (pedido.id). | 0b77…41d0 |
| serie | smallint | no | Serie de la NF-e en la sucursal. | 1 |
| numero | int | no | Número secuencial por serie. | 184302 |
| chave_acesso | char(44) | sí | Clave de la SEFAZ; nula hasta la autorización. | 3526 1204 … |
| status | nota_status | no | Situación actual de la nota. | autorizada |
| cfop_principal | char(4) | no | CFOP de la línea mayor de la nota. | 5102 |
| valor_total | numeric(14,2) | no | Suma de item_nota.valor_total. | 12.480,90 |
| filial | char(4) | no | Sucursal emisora. | CPS1 |
| protocolo | char(15) | sí | Protocolo de autorización. | 135261204771839 |
| emitida_em | timestamptz | sí | Hora de la autorización. | 2026-12-03 14:52 |
| cancelada_em | timestamptz | sí | Hora de la cancelación, si la hay. | — |
| criado_por | text | no | Usuario o servicio que la creó. | svc-api-fat |
| atualizado_em | timestamptz | no | Último cambio, por disparador. | 2026-12-03 14:52 |

## item_nota

Una fila por ítem de la nota. Cerca de **610 mil** filas por mes; la sucursal Recife debe duplicar el volumen en febrero de 2027.

| Columna | Tipo | Nulo | Descripción | Ejemplo |
|---|---|---|---|---|
| id | uuid | no | Identificador interno. | a40e…7c11 |
| nota_id | uuid | no | Nota a la que pertenece. | 6f1c…a9e2 |
| sku | text | no | Código del producto en Protheus. | CX-ALC-70-1L |
| cfop | char(4) | no | CFOP del ítem. | 6102 |
| quantidade | numeric(12,3) | no | Cantidad en la unidad de venta. | 24,000 |
| valor_unit | numeric(14,4) | no | Precio unitario sin impuestos. | 18,9000 |
| valor_total | numeric(14,2) | no | Cantidad por precio, con descuentos. | 453,60 |

## evento_sefaz

Una fila por evento devuelto por la SEFAZ: autorización, rechazo, cancelación o carta de corrección. Particionada por mes a partir de enero de 2027.

| Columna | Tipo | Nulo | Descripción | Ejemplo |
|---|---|---|---|---|
| id | uuid | no | Identificador interno. | 91d3…02bf |
| nota_id | uuid | no | Nota del evento, sin clave foránea. | 6f1c…a9e2 |
| tipo | evento_tipo | no | Tipo del evento. | autorizacao |
| codigo | smallint | no | Código de retorno de la SEFAZ. | 100 |
| recebido_em | timestamptz | no | Hora en que llegó la respuesta. | 2026-12-03 14:52 |

# Tipos enumerados

## nota_status

| Valor | Significado |
|---|---|
| rascunho | Creada por la API, aún no enviada. |
| em_emissao | En cola o esperando a la SEFAZ. |
| autorizada | Autorizada; tiene clave y protocolo. |
| rejeitada | Rechazada por la SEFAZ; puede corregirse y reenviarse. |
| cancelada | Cancelada dentro del plazo legal. |

## evento_tipo

| Valor | Significado |
|---|---|
| autorizacao | Respuesta de autorización. |
| rejeicao | Respuesta de rechazo, con el código. |
| cancelamento | Cancelación homologada. |
| cce | Carta de corrección electrónica. |

# Historial de cambios

| Versión | Fecha | Cambio |
|---|---|---|
| 5 | 01.12.2026 | evento_sefaz pasa a estar particionada (ADR-011). |
| 4 | 14.11.2026 | Columna filial en nota_fiscal, para Recife. |
| 3 | 02.10.2026 | El tipo evento_tipo gana el valor cce. |
