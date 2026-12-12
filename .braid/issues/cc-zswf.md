---
schema_version: 9
id: cc-zswf
title: Atención inmediata con sobrecupo (walk-in-attention)
priority: P1
status: open
type: meta
deps:
- cc-lt43
- cc-b7ph
- cc-razg
- cc-6l2u
tags:
- scheduling
owner: null
created_at: 2026-11-14T03:37:20.453343777Z
---

Implementar openspec/changes/walk-in-attention: recepción registra pacientes sin cita como sobrecupo del médico de turno (límite diario 3 por defecto, configurable), cola de llegados en /clinic-agenda y el médico puede rechazar sobrecupos. Archivar antes scheduling-appointments.