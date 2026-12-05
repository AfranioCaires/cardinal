---
title: Documento de arquitectura
description: Contexto, contenedores, datos, decisiones
aesthetic: especime
category: architecture
name: Arquitectura del ERP de Facturación
code: DOC-ARQ-014
version: 0.1
---

::toc

::pagebreak

# Introducción

El ERP de Facturación recibe los pedidos cerrados en Protheus 12, emite la NF-e en la SEFAZ-SP y guarda el protocolo de cada factura. Atiende a las tres sucursales (Campinas, Santos y Recife) y sustituye la emisión que hoy se hace dentro de Protheus, que se bloquea en los cierres de mes.

## Objetivos

1. Emitir **12 mil facturas por hora** en el cierre sin retener el pedido en Protheus.
2. No emitir nunca la misma factura dos veces, ni siquiera cuando la SEFAZ devuelve tiempo agotado.
3. Cambiar el emisor o la cola sin tocar la API ni la base de datos.

## Partes interesadas

| Rol | Persona o equipo | Expectativa |
|---|---|---|
| Producto | Renata Albuquerque | Cierre sin cola detenida en Protheus |
| Desarrollo | Equipo de Plataforma | Contratos estables entre API, cola y emisor |
| Operación | Thiago Nogueira Bastos | Reenvío seguro y alarma antes de que llame el cliente |
| Fiscal | Cláudia Regina Monteiro | Protocolo y XML guardados durante 5 años |

# Restricciones

- El certificado A1 de cada sucursal está en el centro de datos de Campinas y no sale de allí.
- La SEFAZ-SP supera los 40 s de respuesta en los cierres; ninguna llamada del portal puede esperarla.
- Rust para los servicios nuevos; PostgreSQL 16 y RabbitMQ 3.13, que operación ya mantiene.

# Contexto

El analista fiscal usa el Portal Fiscal; Protheus 12 entrega los pedidos SC5 cada 5 minutos; la SEFAZ-SP autoriza las facturas.

::diagram

# Contenedores

El Portal Fiscal habla solo con la API. La API graba la factura y publica la emisión en la cola; el Emisor NF-e consume la cola, firma el XML y llama a la SEFAZ.

::diagram

| Contenedor | Tecnología | Responsabilidad |
|---|---|---|
| Portal Fiscal | SPA · React 18 | Consulta y reemisión |
| API de Facturación | Rust · axum | Pedidos, facturas y publicación en la cola |
| Cola de emisión | RabbitMQ 3.13 | Emisiones pendientes y mensajes muertos |
| Emisor NF-e | Rust · tokio | Firma y transmisión a la SEFAZ |
| Base de facturación | PostgreSQL 16 | Pedidos, facturas, eventos y protocolos |

# Decisiones

> *ADR-007 · Cola de emisión idempotente.* Cada emisión lleva una clave grabada antes de la llamada a la SEFAZ; un reenvío con la misma clave consulta el protocolo en lugar de emitir de nuevo. Aceptada el 18.11.2026.

> *ADR-011 · Particionar los eventos de la SEFAZ por mes.* La tabla evento_sefaz pasa a tener una partición por mes, creada 3 meses antes. Propuesta el 02.12.2026.

# Riesgos y deuda técnica

- La sucursal de Recife duplica el volumen en febrero de 2027; el ensayo del 27 de noviembre llegó a 12.400 facturas por hora con un p95 de 6,2 s.
- Protheus todavía entrega los pedidos por archivo cada 5 minutos; el cambio a eventos queda para el segundo trimestre.

---

# Glosario

| Término | Definición |
|---|---|
| NF-e | Factura electrónica, autorizada por la SEFAZ del estado |
| SC5 | Tabla de pedidos de venta de Protheus |
| Protocolo | Número que devuelve la SEFAZ al autorizar la factura |
