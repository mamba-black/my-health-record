# Design

## Context

Motivación en `proposal.md`; comportamiento en `specs/`. Lo que condiciona el diseño:

- `authorize` (`backend/crates/core/src/domain/access.rs`) es pura y evalúa membresía → estado de la clínica → datos. Varios llamadores arman `AccessTarget` con `..default()`.
- La red (`administration.clinical_network`) es la raíz del dueño. Desde V7 hay redes legadas con `owner_user_id` nulo.
- La sesión de usuario es un JWT con `network_id` y `typ`; el operador no pertenece a ninguna red.
- En `scheduling`, el paciente actúa sobre su propia cita por `actionable`, sin pasar por `authorize`.
- `ClinicStatus::Suspended` existe, pero ninguna RPC lo asigna. `clinical` y `legal_archive` son solo diseño.
- Sin `SMTP_HOST` (`my-health-record-vxm`) los correos solo quedan en el log.

## Goals / Non-Goals

**Goals:**
- Que olvidar la suscripción en un llamador deniegue, no que permita.
- Que la etapa sea correcta aunque ningún worker esté corriendo.

**Non-Goals:**
- Lo indicado como fuera de alcance en `proposal.md`.
- Prorrateos y deuda: el operador decide qué periodo cubre cada pago.

## Decisions

### 1. Dos crates nuevos: `platform` y `subscription`
`platform` contiene operadores, casos de uso administrativos y auditoría; `subscription`, planes, pagos y etapas. Ninguno depende de otro contexto: consumen puertos (`ClinicAdministration`, `UsageReader`, `AuditLog`) cuyos adaptadores se conectan en `bin/clickcare`.
*Alternativas:* usar `billing` (mezcla lo que cobra la clínica con lo que cobra ClickCare) o `clinic_admin` (es un rol interno de la clínica).

### 2. El operador ingresa con Google y TOTP
- Tabla `platform.operator` (correo, `google_sub` fijado en el primer ingreso, secreto TOTP, activo). Se reutiliza la validación del `id_token`.
- El secreto TOTP (RFC 6238) se guarda cifrado con AES-256-GCM y la clave `PLATFORM_TOTP_KEY`. Sin esa clave, las APIs de plataforma no arrancan. Se guarda el último paso usado para impedir la reutilización.
- Comandos: `clickcare operator add <correo>` (muestra una vez la URI de enrolamiento), `disable` y `reset-totp`. Quedan auditados con actor `CLI`.
- Token firmado con una clave distinta, `PLATFORM_SESSION_SECRET`, y `typ = "operator"`; 30 minutos, sin renovación. `operator.active` se comprueba en cada llamada.

*Alternativa:* un rol en `user_account`. Se descarta: ata al operador a una red y basta un error en una regla para darle acceso clínico.

### 3. La suscripción entra en `authorize`
Orden: membresía → estado de la clínica → suscripción → datos. En `core` se agrega `SubscriptionView { stage, capabilities }` y `AccessTarget.subscription: Option<SubscriptionView>`. Con `None`, toda acción que dependa de la suscripción falla con `SubscriptionUnavailable`. Variantes nuevas de `AccessDenied`: `SubscriptionRestricted { stage }`, `CapabilityNotIncluded`, `LimitReached` y `SubscriptionUnavailable`. En gRPC son `FAILED_PRECONDITION` con un detalle `SubscriptionDenial` (`RESOURCE_EXHAUSTED` para el límite), y el adaptador omite plan y etapa si quien llama no es dueño.

`CreateClinic` no tiene clínica objetivo: el caso de uso carga la suscripción de la raíz del dueño. Si aún no hay raíz, usa la vista de una red Gratis nueva.

### 4. Matriz acción × etapa
«Al día» y «en gracia» permiten todo lo que incluya el plan. El `match` es exhaustivo, sin `_`, para que una acción nueva obligue a decidir.

| Acción | Solo lectura | De baja |
|---|---|---|
| `SearchPatients`, `ViewPatient`, `ViewClinicAgenda` | ✅ | ❌ |
| `CheckIn` (incluye inasistencia), `RejectWalkIn` | ✅ | ❌ |
| `CancelAppointment` (nueva) | ✅ | ❌ |
| `RecordEncounter`, `IssuePrescription` | Solo en una atención ya abierta | ❌ |
| `UnlinkPatientAccount` | ✅ | ❌ |
| `SuspendMember` | ✅ | ✅ dueño |
| `ExportClinicData`, `ViewSubscription` (nuevas, solo dueño) | ✅ | ✅ |
| `ConfirmAppointment`, `BookForPatient`, `RegisterWalkIn`, `RescheduleAppointment` (nueva) | ❌ | ❌ |
| `RegisterPatient`, `LinkPatientAccount`, `OpenFirstEncounter` | ❌ | ❌ |
| `ManageSchedule`, `ConfigureClinic`, `ActivateClinic`, `CreateClinic` | ❌ | ❌ |
| `InviteStaff`, `RequestMembership`, `ApproveMember`, `JoinClinic`, `ActivatePractitioner`, `ConfirmLicense` | ❌ | ❌ |

- `ManageAppointment` se divide en `CancelAppointment` y `RescheduleAppointment`.
- Las acciones de agenda exigen la capacidad `SCHEDULING`; las de atención, `CLINICAL_RECORDS`.
- `ExportClinicData` y `ViewSubscription` proceden en cualquier `ClinicStatus`, incluso suspendida.
- El paciente ve, confirma asistencia y cancela lo suyo sin esta regla. Al reprogramar, `actionable` comprueba además la etapa.
- El listado de personal usa hoy un permiso de configuración: pasa a tratarse como lectura (dueño en baja, para poder suspender miembros).

### 5. La etapa se calcula, no se guarda
`stage(plan, covered_through, today_lima)` es una función pura. `covered_through` parte de la cobertura de cortesía y la extiende con los pagos vigentes cuyo periodo ya empezó o es contiguo a lo cubierto. Así un pago adelantado cuenta, pero uno que deja un hueco no lo tapa. Así un worker caído no regala ni quita servicio, y un pago surte efecto al instante. La vista se lee de la base en cada autorización, sin caché: es una fila por clave primaria.
Un plan pagado siempre tiene cortesía (`CHECK` en la base). Al pasar de Gratis a un plan pagado se fija en el día anterior: la red empieza en gracia hasta que se registre su primer pago, en vez de caer de baja por una cobertura antigua.
*Alternativa:* una columna `stage` actualizada por un worker. Se descarta por el riesgo de desfase.

### 6. Planes en código, contratación en la base
`Plan::capabilities()` y `Plan::limits()` viven en `subscription`; la fila `subscription.network_subscription` guarda plan, médicos contratados y cobertura de cortesía. Cambiar un tope exige desplegar, a cambio de tener tipos exhaustivos y pruebas. El precio no se fija: el operador registra el monto acordado. `CLINIC` existe, pero `is_assignable()` devuelve falso. El límite propuesto de 30 historias gratis se documenta, sin aplicarse.

### 7. Los límites se aplican en la transacción que consume
- **Citas:** `subscription.monthly_usage (network_id, month, appointments)`. En la misma transacción que inserta la cita se ejecuta un `INSERT … ON CONFLICT DO UPDATE … WHERE appointments < tope`; si no devuelve fila, se revierte. Cubre reserva propia, reserva de recepción y sobrecupo. Las canceladas cuentan, para que cancelar y volver a crear no evada el tope.
- **Médicos:** toda transición de una membresía `PRACTITIONER` a `ACTIVE` bloquea la fila de la suscripción con `FOR UPDATE`, cuenta `DISTINCT user_id` en la red y luego actualiza. Aplica a activar perfil, confirmar colegiatura y, cuando llegue, al canje de invitaciones.

El repositorio que ya posee la transacción recibe el tope como argumento; el SQL sobre `subscription` se encapsula en una función de la base (`subscription.consume_appointment`) para no acoplar crates.

### 8. Pagos inmutables
`subscription.payment`: `amount_cents` entero, `currency = 'PEN'`, medio, referencia, `paid_on`, `period_start`, `period_end`, operador, y anulación (`voided_at`, `voided_by`, `void_reason`). Índice único `(method, reference) WHERE voided_at IS NULL`. Monto positivo y `period_end >= period_start`.

### 9. Suspensión con estado previo
`organization` suma `suspended_from_status`, `suspended_at` y `suspension_reason`. Reactivar restaura el estado previo; las filas ya suspendidas (V5) sin estado previo vuelven a `PENDING_SETUP`. Son tres ejes distintos: `SUSPENDED` lo decide el operador, la etapa depende del pago y el futuro `CLOSED` (`cc-e9mv`) lo decide el dueño. Guardar la configuración de una clínica no puede sobrescribir una suspensión, y aceptar una invitación exige que la clínica no esté suspendida.

### 10. Auditoría en la misma transacción
`platform.audit_event`: UUIDv7, actor, operación, `network_id`, `organization_id`, motivo, `before` y `after` (JSONB con campos permitidos explícitamente) y fecha. Un trigger rechaza `UPDATE`, `DELETE` y `TRUNCATE`. Los cambios se escriben en la misma transacción que el evento; en las lecturas, el evento se guarda antes de responder. Las exportaciones usan la misma tabla, con el dueño como actor. No sustituye al `AuditEvent` clínico de `legal_archive`.
Como cada contexto abre su propia conexión, el evento se inserta con una función SQL (`platform.record_audit`, en la migración del grupo 2) que cada repositorio llama dentro de su transacción. La llamada vive en `crates/audit_writer`, porque `core` no depende de librerías de base de datos.
*Límite:* quien administre la base puede desactivar el trigger.

### 11. Avisos
Un worker horario calcula qué avisos tocan y los inserta en `subscription.notice` con clave única `(network_id, covered_through, kind)`; los pendientes se envían con reintento. La página de suscripción y el banner no dependen del correo.

### 12. Exportación
`ExportClinic` transmite por gRPC un ZIP con un JSON por conjunto de datos y un manifiesto con versión y fecha. Se genera al vuelo, sin guardar copias en el servidor, filtrando siempre por `organization_id`.

### 13. Panel en el mismo frontend
Rutas `/admin` con su propio almacén de sesión, solo en memoria. En producción se sirve en `admin.`, ya reservado, y el servidor rechaza las APIs de plataforma desde otros hosts con `PLATFORM_ALLOWED_HOSTS` (sin configurar, solo responden en `localhost`). Es una defensa adicional: la credencial es la que autoriza.

### 14. Topes y plazos aprobados (2026-12-24, con el humano)
Gratis: 1 médico y 50 citas al mes por red. Impago: gracia 1–15, solo lectura 16–60, baja desde el día 61. Transición de 90 días para las redes existentes. Sigue pendiente la validación legal antes de pasar a `enforce` en producción.

## Risks / Trade-offs

- [Restringir por impago afecta la atención] → Solo lectura conserva consulta, llegadas y cancelación; validar plazos con asesoría legal antes de activarlo.
- [Un llamador olvida cargar la suscripción] → `None` deniega y las pruebas cubren cada acción por etapa.
- [Un dueño reparte clínicas entre varias cuentas gratis] → El operador lo detecta por RUC repetido; no se bloquea automáticamente.
- [El contador se separa del número real de citas] → Se escribe en la misma transacción y hay una prueba de concurrencia.
- [Pérdida de `PLATFORM_TOTP_KEY`] → `operator reset-totp` vuelve a enrolar.
- [Conflicto con cambios sin archivar] → Solo se modifica un requisito de `action-authorization`, que `walk-in-attention` no toca.

## Migration Plan

1. Migración con el siguiente número libre: esquemas, tablas, trigger y función. Crea una suscripción para **todas** las redes, incluidas las que no tienen dueño, en plan Agenda, con cobertura de cortesía de 90 días y tantos médicos contratados como activos tenga (mínimo 1).
2. Un trigger sobre `clinical_network` crea la suscripción Gratis de cada red nueva, de modo que nunca exista una red sin ella.
3. Desplegar con `SUBSCRIPTION_ENFORCEMENT=observe`: calcula y registra en el log los rechazos, sin aplicarlos. Tras revisar, pasar a `enforce`. El valor por defecto es `enforce`. Los 90 días de V14 corren desde que se aplica, no desde que se restringe: justo antes de pasar a `enforce`, la cortesía de las redes en plan pagado sin pagos vigentes se fija de nuevo en la fecha de activación + 90. **No activar `enforce` sin este paso.**
4. Crear el primer operador por comando.

**Reversión:** volver a `observe` y, si hace falta, al binario anterior. Las tablas nuevas no afectan al código previo.

## Open Questions

- Precio por médico: se define con clínicas reales y no afecta al sistema, que registra montos acordados.
