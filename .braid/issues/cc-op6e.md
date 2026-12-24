---
schema_version: 9
id: cc-op6e
title: 'Operador: entregar los datos al dueño en baja o suspensión'
priority: P3
status: open
type: design
deps: []
tags:
- platform
- administration
owner: null
created_at: 2026-12-24T14:14:04Z
---

## Caso de uso

Una clínica suspendida o dada de baja necesita recuperar sus datos.

## Propuesta

La exportación ya la prevé el cambio de suscripciones para el dueño. El operador solo ayudaría a iniciarla, sin ver el contenido.

## Por decidir

- ¿Basta con la exportación del dueño?
- ¿Qué pasa si el dueño no tiene acceso (depende de `cc-op1w`)?

## Reglas comunes

- El operador nunca ve datos de pacientes.
- Toda acción pide un motivo y queda en el registro de auditoría.
- Se parte de `openspec/changes/platform-admin-and-subscriptions`, que hoy deja esto fuera de alcance.
