## MODIFIED Requirements

### Requirement: Acciones del médico
Un médico SHALL poder unirse a una clínica que lo invitó y activar su perfil cuando tenga los datos exigidos. Solo con membresía activa en una clínica activa SHALL poder:
- buscar y ver pacientes de esa clínica;
- ver su propia agenda, y reservar, cancelar y reprogramar citas en ella;
- ver los sobrecupos de su propia agenda y rechazarlos;
- registrar atenciones y recetas, y definir su horario y excepciones, si su colegiatura está confirmada.

SHALL NOT poder actuar sobre la agenda de otro médico, registrar llegadas o inasistencias, ni registrar sobrecupos.

#### Scenario: Médico de clínica pendiente
- **WHEN** un médico con membresía activa busca pacientes en una clínica pendiente de activación
- **THEN** el servidor responde que la clínica no está activa

#### Scenario: Médico con colegiatura sin confirmar
- **WHEN** un médico activo cuya colegiatura aún no confirma la clínica intenta registrar una receta
- **THEN** el servidor responde «precondición no cumplida» indicando que falta la confirmación de la colegiatura

#### Scenario: Médico define horario sin colegiatura confirmada
- **WHEN** un médico activo cuya colegiatura aún no confirma la clínica intenta guardar su horario
- **THEN** el servidor responde «precondición no cumplida» indicando que falta la confirmación de la colegiatura

#### Scenario: Médico cancela una cita de otro médico
- **WHEN** un médico activo intenta cancelar una cita de la agenda de otro médico de la misma clínica
- **THEN** el servidor responde «permiso denegado»

#### Scenario: Médico rechaza un sobrecupo propio
- **WHEN** un médico activo rechaza un sobrecupo de su propia agenda
- **THEN** el servidor autoriza el rechazo

#### Scenario: Médico intenta registrar un sobrecupo
- **WHEN** un médico sin membresía de dueño, administrador ni recepcionista intenta registrar un sobrecupo
- **THEN** el servidor responde «permiso denegado»

### Requirement: Acciones del recepcionista
Un recepcionista con membresía activa en una clínica activa SHALL poder registrar pacientes, incluso sin cuenta, y buscar y ver pacientes de su clínica. En la agenda SHALL poder:
- ver la agenda de todos los médicos de la clínica;
- reservar en nombre de un paciente, y cancelar y reprogramar cualquier cita futura de la clínica;
- registrar sobrecupos de atención inmediata y cancelarlos;
- registrar llegadas, verificaciones de documento e inasistencias;
- vincular a un paciente registrado sin cuenta con su cuenta.

SHALL NOT abrir ni registrar atenciones, emitir recetas, configurar la clínica, invitar personal, aprobar solicitudes, definir horarios ni el límite de sobrecupos, rechazar sobrecupos ni deshacer vínculos. Una membresía solicitada o pendiente SHALL NOT conceder ninguna de estas acciones.

#### Scenario: Recepcionista registra un paciente sin cuenta
- **WHEN** un recepcionista activo registra a un paciente con nombres, apellido paterno, documento y teléfono
- **THEN** el paciente queda en la clínica sin cuenta, y un segundo registro con el mismo documento se rechaza

#### Scenario: Solicitud sin aprobar
- **WHEN** un recepcionista cuya solicitud aún no se aprueba intenta registrar un paciente
- **THEN** el servidor responde «permiso denegado»

#### Scenario: Recepcionista intenta registrar una atención
- **WHEN** un recepcionista activo intenta registrar una atención
- **THEN** el servidor responde «permiso denegado»

#### Scenario: Recepcionista registra una llegada
- **WHEN** un recepcionista activo marca la llegada de una cita de hoy de su clínica
- **THEN** el servidor autoriza el registro

#### Scenario: Recepcionista registra un sobrecupo
- **WHEN** un recepcionista activo registra un sobrecupo para un médico de turno en su clínica
- **THEN** el servidor autoriza el registro

#### Scenario: Recepcionista intenta rechazar un sobrecupo
- **WHEN** un recepcionista activo intenta rechazar un sobrecupo
- **THEN** el servidor responde «permiso denegado»
