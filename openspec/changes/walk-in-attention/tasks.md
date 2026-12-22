# Tasks

## 1. Esquema y dominio

- [x] 1.1 Crear `backend/migrations/V10__sobrecupos.sql` (`kind`, `rejected_by` y `rejected_at` en `scheduling.appointment`; volver a crear `ex_appointment_practitioner_overlap` filtrando `kind = 'SCHEDULED'`; `max_walk_ins_per_day` en `scheduling.schedule`) (el DBML de `backend/ddl/` aún no modela el esquema `scheduling`). Verificar que el backend aplica la migración en el Postgres local (podman) y que las pruebas de integración de scheduling siguen en verde
- [x] 1.2 En el dominio de `crates/scheduling`: `AppointmentKind`, el estado `Rejected` con sus transiciones (solo `WALK_IN` desde `ARRIVED`), y que reprogramar o marcar «no asistió» un sobrecupo devuelvan error. Verificar con pruebas unitarias del dominio
- [x] 1.3 Añadir `max_walk_ins_per_day` (por defecto 3, entre 0 y 50) al horario del dominio, con su validación. Verificar con pruebas unitarias

## 2. Casos de uso y persistencia

- [x] 2.1 Caso de uso «registrar sobrecupo»: valida el turno vigente (bloque más excepciones, en la zona de la clínica), registra o reutiliza al paciente como `BookForPatient`, aplica la verificación de documento opcional como `CheckIn` y no crea recordatorio. Verificar con pruebas de `application/tests.rs` (fuera de turno, excepción, paciente nuevo o existente, verificación del DNI)
- [x] 2.2 Repositorio: insertar el sobrecupo en una transacción que bloquea la fila de `schedule` (`FOR UPDATE`) y cuenta los `WALK_IN` en `ARRIVED` del día antes de insertar. Verificar con una prueba de integración de dos registros simultáneos con un solo lugar libre (solo uno pasa)
- [x] 2.3 Excluir los sobrecupos del cálculo de disponibilidad pública. Verificar con una prueba: un sobrecupo no cambia los cupos libres
- [x] 2.4 Caso de uso «rechazar sobrecupo» (solo el médico dueño de la agenda, solo `WALK_IN` en `ARRIVED`), y cancelar un sobrecupo libera el límite. Verificar con pruebas unitarias e integración (rechazo propio, rechazo ajeno, rechazo de cita programada, límite liberado)
- [x] 2.5 Caso de uso «fijar el límite de sobrecupos» (`ConfigureClinic`: dueño o administrador, no el médico) sobre el horario existente del médico en la clínica. Verificar con una prueba de integración

## 3. Autorización y API

- [x] 3.1 Añadir `ACTION_REGISTER_WALK_IN = 25` y `ACTION_REJECT_WALK_IN = 26` a `proto/api.proto` y a `authorize`, con sus roles. Verificar con las pruebas de `access_control` (recepcionista sí y médico no para registrar; médico sí y recepcionista no para rechazar)
- [x] 3.2 RPC `RegisterWalkIn`, `RejectWalkIn` y `SetWalkInLimit`; `kind` en `AppointmentInfo`; `REJECTED` en `AppointmentStatus`; `max_walk_ins_per_day` en el horario. Verificar con una prueba gRPC de punta a punta en `bin/clickcare/tests/scheduling` (registrar, cuarto sobrecupo rechazado por límite, rechazo del médico)
- [x] 3.3 Actualizar `backend/crates/scheduling/AGENTS.md` y `docs/use_cases.md` con el sobrecupo. Verificar que `cargo clippy --workspace --all-targets -- -D warnings` pasa

## 4. Frontend

- [x] 4.1 Regenerar el cliente gRPC, añadir `registerWalkIn` y `rejectWalkIn` a `shared/api/scheduling`, y las acciones nuevas a `entities/profile/lib/catalog.ts`. Verificar con `bun run check`
- [x] 4.2 En `/clinic-agenda`: botón «Atender ahora» (médico de turno, paciente existente o nuevo, verificación del DNI) que muestra el aviso de límite o de fuera de turno, y la cola de llegados del día ordenada por hora de llegada con la etiqueta «Sobrecupo». Verificar con `bun run check` y a mano en el navegador
- [x] 4.3 En la agenda del médico: etiqueta de sobrecupo y acción «Rechazar»; los rechazados se muestran como tales a recepción. En la configuración del horario, el límite diario editable solo por el dueño o un administrador. Verificar con `bun run check`
- [ ] 4.4 e2e en `frontendts/e2e`: recepción registra un sobrecupo de un paciente sin cuenta, aparece en la cola, el médico lo rechaza y desaparece. Verificar con la suite e2e en verde

## Workflow follow-up

- Archivar `scheduling-appointments` antes de archivar este cambio, porque las especificaciones de este cambio parten de las suyas.
