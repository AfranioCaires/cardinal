---
title: Especificación de base de datos
description: Entidades, índices, restricciones
aesthetic: especime
category: database
kind: Especificación de base de datos
name: Especificación de la base de facturación
code: DOC-BD-007
version: 0.1
---

::toc

::pagebreak

# Visión general

Entidades, claves, índices y restricciones de la base **faturamento** en PostgreSQL 16, con el modelo lógico del proyecto. La base atiende a la API de Facturación, al Emisor NF-e y al Portal Fiscal; Protheus se lee desde la réplica y nunca se escribe.

| Ítem | Cantidad | Observación |
|---|---|---|
| Entidades | 14 | 5 de ellas cubren la emisión |
| Relaciones | 19 | Todas con clave foránea, excepto evento_sefaz |
| Índices | 31 | 6 únicos |
| Restricciones | 46 | Además de las claves primarias y foráneas |

## Entornos

| Entorno | Servidor | Versión | Respaldo |
|---|---|---|---|
| Producción | pg-fat-01.cps | PostgreSQL 16.4 | Continuo, RPO de 5 min |
| Homologación | pg-fat-hml.cps | PostgreSQL 16.4 | Diario |
| Desarrollo | Contenedor local | PostgreSQL 16 | Ninguno |

# Modelo lógico

Cinco de las 14 tablas cubren la emisión. **nota_fiscal** es la única con clave natural: la clave de acceso de 44 dígitos que la SEFAZ devuelve en la autorización.

::diagram

## Entidades

| Tabla | Clave primaria | Filas por mes | Retención |
|---|---|---|---|
| pedido | id | 48 mil | 5 años |
| nota_fiscal | id | 52 mil | 5 años |
| item_nota | id | 610 mil | 5 años |
| evento_sefaz | id, recebido_em | 71 mil | 5 años, particionada por mes |
| cliente | id | 300 | Mientras esté activo |

## Relaciones

- **pedido 1 — N nota_fiscal**: un pedido puede generar más de una nota cuando el stock sale de dos sucursales.
- **nota_fiscal 1 — N item_nota**: los ítems nunca cambian después de la autorización.
- **nota_fiscal 1 — N evento_sefaz**: autorización, cancelación y carta de corrección. Sin clave foránea, por causa del particionamiento (ADR-011).

# Índices

| Tabla | Índice | Columnas | Tipo |
|---|---|---|---|
| nota_fiscal | nf_chave_uq | chave_acesso | UNIQUE |
| nota_fiscal | nf_pedido_ix | pedido_id | B-tree |
| nota_fiscal | nf_status_emitida_ix | status, emitida_em DESC | B-tree |
| item_nota | item_nota_nota_ix | nota_id | B-tree |
| evento_sefaz | evento_nota_tipo_ix | nota_id, tipo | B-tree |
| pedido | pedido_protheus_uq | filial, numero_protheus | UNIQUE |

El índice **nf_status_emitida_ix** atiende la lista del Portal Fiscal, que siempre filtra por estado y ordena por la hora de autorización.

# Restricciones

| Restricción | Tabla | Regla |
|---|---|---|
| nf_serie_ck | nota_fiscal | serie BETWEEN 1 AND 889; las series 890 a 999 son del Fisco. |
| nf_numero_uq | nota_fiscal | Número único por sucursal y serie. |
| item_valor_ck | item_nota | valor_unit >= 0 y quantidade > 0. |
| evento_imutavel | evento_sefaz | Disparador que rechaza UPDATE y DELETE. |

# Convenciones

- Nombres de tablas y columnas en portugués, en singular y en snake_case.
- Toda tabla tiene id de tipo uuid, criado_por y atualizado_em, este último mantenido por disparador.
- Valores monetarios en numeric(14,2); nunca en float.
- Fechas y horas en timestamptz, guardadas en UTC.
