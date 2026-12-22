## Context

La agenda vive en `backend/crates/scheduling` y en el esquema `scheduling` (migración `V8__agenda.sql`). La cita (`scheduling.appointment`) tiene un `period TSTZRANGE`, un `status` (`BOOKED | ARRIVED | CANCELLED | NOSHOW`) y la restricción `ex_appointment_practitioner_overlap`. Esa restricción hace cumplir en Postgres que un médico no tenga dos citas activas que se crucen dentro de su red. El horario semanal (`scheduling.schedule` + `schedule_block`) ya impide que un médico tenga turnos cruzados entre clínicas de la red. Recepción reserva con `BookForPatient` y marca la llegada con `CheckIn`.

Ver proposal.md para la motivación y specs/ para los requisitos.

## Goals / Non-Goals

**Goals:**
- Reutilizar la cita existente para el sobrecupo, sin una tabla paralela, para que la cola, la llegada, la verificación del documento y el expediente sigan funcionando igual.
- Que el límite diario se cumpla también con registros simultáneos.

**Non-Goals:**
- Estimar tiempos de espera o reordenar la cola a mano.
- Lista de espera para cupos futuros.
- Que el paciente se registre como sobrecupo por su cuenta (solo recepción).

## Decisions

### 1. El sobrecupo es una cita con `kind = 'WALK_IN'`
Se añade `kind VARCHAR(10) NOT NULL DEFAULT 'SCHEDULED'` (`SCHEDULED | WALK_IN`) a `scheduling.appointment`. El sobrecupo nace con `status = 'ARRIVED'`, `arrived_at = now()` y `arrived_by = booked_by`. Así la cola de llegados es una sola consulta y el check-in con verificación del documento reutiliza la lógica actual.
*Alternativa descartada:* una tabla `walk_in` aparte. Duplicaría la llegada, la verificación y el vínculo con el expediente, y la cola tendría que unir dos tablas.

### 2. La restricción `EXCLUDE` ignora los sobrecupos
La migración vuelve a crear `ex_appointment_practitioner_overlap` con `WHERE (status IN ('BOOKED','ARRIVED') AND kind = 'SCHEDULED')`. La disponibilidad pública ya se calcula a partir de las citas programadas; se filtra por `kind` para que un sobrecupo no consuma cupos.
*Periodo del sobrecupo:* `[now, now + slot_minutes)` del bloque de horario vigente. Sirve para mostrarlo en la agenda; no reserva nada.

### 3. El turno se valida en la aplicación con el horario vigente
El caso de uso busca el bloque de `schedule_block` que cubre `now()` en esa clínica, para el día de la semana local de la clínica, y comprueba que ninguna `schedule_exception` lo anule. Como el horario ya no se cruza entre clínicas de la red, esto también garantiza que el médico no atiende sobrecupos en dos clínicas a la vez, sin otra restricción.

### 4. Límite diario en `scheduling.schedule`, cumplido con bloqueo de fila
Se añade `max_walk_ins_per_day SMALLINT NOT NULL DEFAULT 3 CHECK (max_walk_ins_per_day BETWEEN 0 AND 50)` a `scheduling.schedule`, que ya es por médico y clínica. Al registrar un sobrecupo, la transacción:
1. bloquea la fila del horario (`SELECT … FOR UPDATE`);
2. cuenta los sobrecupos del día con `kind = 'WALK_IN' AND status = 'ARRIVED'` (también los ya atendidos, que siguen en `ARRIVED`; los `REJECTED` y `CANCELLED` no cuentan);
3. inserta el sobrecupo si queda lugar.

El bloqueo serializa los registros simultáneos del mismo médico y clínica sin bloquear otras agendas.
*Alternativa descartada:* un contador en una tabla aparte. Habría que mantenerlo al rechazar o cancelar y puede desincronizarse.
El límite se edita con un RPC propio, `SetWalkInLimit(organization_id, practitioner_user_id, limit)`, autorizado con la acción existente `ACTION_CONFIGURE_CLINIC` (dueño o administrador). No se reutiliza `ACTION_MANAGE_SCHEDULE` porque solo la tiene el médico, y el médico no debe cambiarse el límite. Guardar el horario semanal no toca el límite (el `upsert` solo actualiza `slot_minutes`), y el médico sin horario en esa clínica no tiene límite que fijar.

### 5. Nuevo estado `REJECTED`
`status` admite `REJECTED`, con las columnas `rejected_by` y `rejected_at`. Solo se llega a él desde `ARRIVED` y solo con `kind = 'WALK_IN'`. `CancelAppointment` sigue sirviendo para el sobrecupo cuando el paciente se retira. `RescheduleAppointment` y `MarkNoShow` rechazan los sobrecupos.

### 6. Acciones y RPC
- `ACTION_REGISTER_WALK_IN = 25`: dueño, administrador o recepcionista activos.
- `ACTION_REJECT_WALK_IN = 26`: médico activo, solo sobre su agenda (comprobación de propiedad en el caso de uso, como `MANAGE_APPOINTMENT`).
- RPC nuevos: `RegisterWalkIn(RegisterWalkInRequest) returns (AppointmentInfo)`, con el paciente como `oneof` igual que `BookForPatientRequest` más un `DocumentCheck` opcional, y `RejectWalkIn(AppointmentIdRequest) returns (AppointmentInfo)`.
- `AppointmentInfo` añade `kind`, y `AppointmentStatus` añade `REJECTED`. `ScheduleResponse` añade `max_walk_ins_per_day`, y el RPC `SetWalkInLimit(SetWalkInLimitRequest) returns (ScheduleResponse)` lo cambia.

### 7. Recordatorios
El caso de uso no crea fila en `scheduling.reminder` para un sobrecupo.

## Risks / Trade-offs

- [Volver a crear la restricción `EXCLUDE` toma un bloqueo exclusivo de la tabla] → La tabla es pequeña en esta etapa; la migración corre al arrancar, antes de aceptar tráfico.
- [Un médico podría quedar con muchos «llegó» si nadie cierra las atenciones] → Mientras no exista el cierre de la atención (Encounter), el sobrecupo atendido sigue en `ARRIVED` y cuenta para el límite del día. Es el comportamiento deseado: el límite cuenta los sobrecupos atendidos.
- [Zona horaria del «día»] → El día y el bloque vigente se calculan en la zona de la clínica, la misma que ya usa la agenda para los cupos.

## Migration Plan

1. Migración `V10__sobrecupos.sql` (`clinic-invitation-codes` pasa a `V12`: refinery no admite una versión menor que la última aplicada): añade `kind`, `rejected_by` y `rejected_at` a `appointment`, vuelve a crear la restricción `EXCLUDE` con el filtro por `kind`, y añade `max_walk_ins_per_day` a `schedule`. Las filas existentes quedan como `SCHEDULED` y con límite 3.
2. Despliegue normal del backend y del frontend; los clientes viejos ignoran los campos nuevos.
3. Rollback: una migración inversa, solo si no hay sobrecupos, que borra las columnas y restaura la restricción original.
