---
title: Incorporación técnica
description: Arquitectura, entorno, primera semana
aesthetic: especime
category: operations
kind: Guía de incorporación
name: Incorporación al equipo de Facturación
code: ONB-FAT-001
version: 0.1
---

::toc

::pagebreak

# Bienvenida

Esta guía es para quien se suma al equipo de Plataforma. Al terminar la primera semana tendrás el sistema corriendo en tu máquina, sabrás dónde vive cada pieza y habrás publicado tu primer cambio en producción, acompañado.

> [!TIP]
> Si algo de aquí no funciona, el error es de la guía. Corrígelo el mismo día: es un estupendo primer cambio.

# Contexto

El ERP de Facturación recibe los pedidos cerrados en Protheus 12, emite la NF-e en la SEFAZ-SP y guarda el protocolo de cada nota. Atiende a Campinas, Santos y Recife, con picos de **12 mil notas por hora** en el cierre de mes. Una nota atascada es un camión parado: por eso la cola tiene alarma y guardia.

# La arquitectura en una página

El Portal Fiscal habla solo con la API. La API guarda la nota y publica la emisión en la cola; el Emisor NF-e consume la cola, firma el XML y llama a la SEFAZ. El porqué de cada elección está en DOC-ARQ-014.

::diagram

# Entorno local

El viernes anterior pide acceso a GitLab, a la VPN y a la bóveda de preproducción. Sin el certificado de prueba, el Emisor no arranca.

```sh
git clone git@gitlab.interno:faturamento/fat-infra.git
cd fat-infra && make bootstrap
docker compose up -d postgres rabbitmq sefaz-simulada
```

```sh
cd ../fat-api && cargo run
cd ../emissor-nfe && cargo run -- --sefaz http://localhost:8089
```

Todo está bien cuando un pedido de ejemplo (`fat-ops pedido criar --exemplo`) aparece en el Portal como Autorizada en menos de 10 s.

# Repositorios y servicios

| Repositorio | Qué es | Tecnología | Responsable |
|---|---|---|---|
| fat-api | Pedidos, notas y publicación en la cola | Rust · axum | Renata Albuquerque |
| emissor-nfe | Firma y transmisión a la SEFAZ | Rust · tokio | Thiago Nogueira Bastos |
| portal-fiscal | Consulta y reemisión | React 18 | Felipe Sant’Anna |
| fat-infra | Compose, Kubernetes y alertas | YAML | Thiago Nogueira Bastos |
| fat-ops | Línea de comandos de operación | Rust | Equipo de Plataforma |

| Entorno | Dirección | Quién puede desplegar |
|---|---|---|
| Local | localhost:5173 | Tú |
| Preproducción | preprod.facturacion.interno | Cualquiera del equipo |
| Producción | facturacion.interno | El pipeline, con una aprobación |

# Convenciones

- Un cambio por merge request, pequeño y con el porqué en la descripción.
- Commits según Conventional Commits: `feat(api): …`, `fix(emissor): …`.
- La prueba de contrato entre API y Emisor es obligatoria cuando cambia el mensaje (ver INC-2026-118).
- Una decisión difícil de deshacer lleva una ADR antes que el código.
- Nada de despliegues el viernes después de las 15:00 ni en los tres últimos días del mes.

# Primera semana

| Día | Tarea | Listo cuando |
|---|---|---|
| 1 | Accesos, entorno local y comida con el equipo. | La nota de ejemplo queda autorizada. |
| 2 | Leer DOC-ARQ-014 y el informe INC-2026-118. | Explicas la cola en cinco minutos. |
| 3 | Acompañar la guardia y ensayar el RB-FAT-006. | La cola de preproducción vuelve a cero. |
| 4 | Tomar una tarea marcada como primer-cambio. | Merge request abierto. |
| 5 | Desplegar en producción con tu mentor. | El cambio está en marcha y anotaste lo que le faltaba a esta guía. |

# A quién preguntar

| Tema | Persona | Dónde |
|---|---|---|
| Arquitectura y decisiones | Renata Albuquerque | #fat-arquitetura |
| Cola, despliegues y guardia | Thiago Nogueira Bastos | #fat-plataforma |
| Reglas fiscales | Luíza Fernandes de Carvalho | #fiscal-duvidas |
| Datos e informes | Marcos Vinícius Pereira | #fat-dados |
| Accesos y secretos | Felipe Sant’Anna | Ticket de Seguridad |

¿Llevas más de media hora atascado? Pregunta en el canal, con el comando que ejecutaste y el error. Nadie espera que lo resuelvas solo.

---

# Glosario

| Término | Definición |
|---|---|
| NF-e | Factura electrónica, autorizada por la SEFAZ del estado |
| SEFAZ | Hacienda del estado |
| SC5 | Tabla de pedidos de venta de Protheus |
| Idempotencia | Reenviar no emite una segunda nota |
| Mentor | Quien te acompaña durante el primer mes |
