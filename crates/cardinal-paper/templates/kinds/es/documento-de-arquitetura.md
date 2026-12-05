---
title: Documento de arquitectura
description: Contexto, contenedores, decisiones y riesgos de un sistema, con los diagramas del proyecto.
aesthetic: especime
---

::toc

::pagebreak

# Introducción

Describe en pocas líneas **qué hace el sistema**, para quién y por qué existe. Este documento registra las decisiones de arquitectura y debe acompañar al sistema mientras cambie.

## Objetivos

1. El principal objetivo de negocio que la arquitectura debe cumplir.
2. Un objetivo de calidad, como disponibilidad, rendimiento o seguridad.
3. Un objetivo de evolución, como la facilidad de mantenimiento.

## Partes interesadas

| Rol | Persona o equipo | Expectativa |
|---|---|---|
| Producto | | Qué necesita saber de la arquitectura |
| Desarrollo | | Qué necesita saber de la arquitectura |
| Operación | | Qué necesita saber de la arquitectura |

# Restricciones

- Restricciones técnicas: lenguajes, plataformas y servicios obligatorios.
- Restricciones de la organización: plazos, presupuesto y procesos.
- Convenciones: estándares de código, de documentación y de versionado.

# Contexto

El sistema y las personas y sistemas externos con los que se comunica. Inserta abajo el diagrama de contexto del proyecto.

::diagram

# Contenedores

Las aplicaciones, las bases de datos y las colas que forman el sistema, con la tecnología de cada una y cómo se comunican.

::diagram

| Contenedor | Tecnología | Responsabilidad |
|---|---|---|
| | | |

# Decisiones

Registra cada decisión importante con el contexto, la opción elegida y las consecuencias.

> *Decisión 1.* Contexto, opción elegida, alternativas descartadas y consecuencias.

# Riesgos y deuda técnica

- Un riesgo conocido, su probabilidad, su impacto y la mitigación prevista.
- Una deuda técnica y cuándo debe pagarse.

---

# Glosario

| Término | Definición |
|---|---|
| | |
