## Why

La agenda (`scheduling-appointments`) solo permite citas futuras en cupos libres. En la práctica, muchos pacientes llegan a la clínica sin cita y la recepción los atiende ese mismo día como **sobrecupo** del médico de turno. Hoy eso no se puede registrar: si el médico no tiene un cupo libre en ese momento, la reserva falla. Ese cambio dejó «lista de espera y sobrecupos» fuera de su alcance (Non-Goals); este cambio los incorpora.

## What Changes

- La recepción (dueño, administrador o recepcionista) registra una **atención inmediata**: un paciente sin cita, con o sin cuenta, queda como sobrecupo del médico, empieza «ahora» y ya cuenta como «llegó».
- Un sobrecupo **no ocupa cupo**: puede coincidir con citas del mismo médico. Solo se acepta si el médico está de turno en esa clínica en ese momento, según su horario y sus excepciones.
- **Límite diario de sobrecupos** por médico y clínica, configurable, con **3** por defecto. Al alcanzarlo, la recepción no puede registrar más.
- La agenda de la clínica (`/clinic-agenda`) muestra la **cola de llegados del día** ordenada por hora de llegada, con una etiqueta de sobrecupo y la acción «Atender ahora».
- El **médico ve sus sobrecupos** en su agenda y **puede rechazarlos**. Un sobrecupo rechazado sale de la cola y vuelve a liberar el cupo diario.
- Las nuevas acciones protegidas son registrar un sobrecupo (recepción) y rechazarlo (el médico, solo en su agenda).

## Capabilities

### New Capabilities
- `scheduling/walk-in-attention`: registro de la atención inmediata (sobrecupo), sus reglas de turno y de límite diario, la cola de llegados y el rechazo por el médico.

### Modified Capabilities
- `access-control/action-authorization`: el recepcionista (y el dueño o administrador) puede registrar sobrecupos; el médico puede rechazar los sobrecupos de su propia agenda.

## Impact

- **Dependencia:** este cambio se apoya en los requisitos que añade `scheduling-appointments` (agenda, cita, llegada y acciones de agenda). Hay que archivar `scheduling-appointments` antes de archivar este.
- **Base de datos:** una nueva migración en `backend/migrations/` (`V10`; `clinic-invitation-codes` pasa a `V11`) añade a `scheduling.appointment` el tipo de cita y el estado de rechazo, excluye los sobrecupos de la restricción `EXCLUDE` y añade el límite diario a `scheduling.schedule`.
- **Backend:** el crate `backend/crates/scheduling` (dominio, casos de uso y repositorio), la autorización de acciones en `bin/clickcare` y los nuevos RPC de `proto/api.proto`.
- **Frontend:** `/clinic-agenda` (registro del sobrecupo y cola de llegados), la agenda del médico (etiqueta y rechazo) y el catálogo de acciones protegidas.
- **Recordatorios:** un sobrecupo no genera recordatorio.
