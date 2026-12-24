---
schema_version: 9
id: cc-op5s
title: 'Operador: acceso temporal de soporte con permiso de la clínica'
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

Algo falla en la agenda o la configuración y la clínica pide ayuda.

## Propuesta

El dueño concede un acceso con caducidad a la configuración y agenda, sin datos clínicos; puede revocarlo.

## Por decidir

- ¿Qué pantallas ve y si puede editar o solo mirar.
- ¿La agenda muestra nombres de pacientes? Habría que ocultarlos.
- Revisar con asesoría legal (Ley 29733).

## Reglas comunes

- El operador nunca ve datos de pacientes.
- Toda acción pide un motivo y queda en el registro de auditoría.
- Se parte de `openspec/changes/platform-admin-and-subscriptions`, que hoy deja esto fuera de alcance.
