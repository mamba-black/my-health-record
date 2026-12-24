---
schema_version: 9
id: cc-op4d
title: 'Operador: corregir datos y unir clínicas duplicadas'
priority: P2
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

Nombre o enlace mal escritos, o clínicas repetidas (las creadas automáticamente al registrarse).

## Propuesta

El operador corrige nombre y enlace. Para duplicadas, primero cerrar la vacía (ver `cc-e9mv`); unir datos queda para después.

## Por decidir

- ¿El enlace anterior queda en cuarentena?
- ¿Hace falta unir clínicas con datos, o basta con cerrar las vacías?

## Reglas comunes

- El operador nunca ve datos de pacientes.
- Toda acción pide un motivo y queda en el registro de auditoría.
- Se parte de `openspec/changes/platform-admin-and-subscriptions`, que hoy deja esto fuera de alcance.

## Avance

Implementado: corregir nombre y enlace. Falta: pruebas, cuarentena del enlace anterior y clínicas duplicadas.
