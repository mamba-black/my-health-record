## Purpose

Define cómo la clínica atiende el mismo día a un paciente que llega sin cita, como sobrecupo del médico de turno, sin romper la agenda de citas programadas.

## ADDED Requirements

### Requirement: Registrar una atención inmediata
El dueño, un administrador o un recepcionista con membresía activa en una clínica activa (recepción) SHALL poder registrar a un paciente sin cita como sobrecupo de un médico activo de su clínica. El paciente SHALL elegirse entre los de la clínica o registrarse en ese momento con nombres, apellido paterno, documento y teléfono, aunque no tenga cuenta. El sobrecupo SHALL empezar en el momento del registro y quedar directamente como «llegó». Se SHALL registrar quién lo creó y a qué hora llegó el paciente. Al registrarlo, recepción SHALL poder indicar también la verificación presencial del documento, con el mismo efecto que en el registro de una llegada.

#### Scenario: Paciente sin cuenta llega sin cita
- **WHEN** un recepcionista registra como sobrecupo del médico de turno a un paciente nuevo con nombres, apellido, DNI y teléfono
- **THEN** el paciente queda registrado en la clínica y el sobrecupo aparece como «llegó» en la agenda de ese médico, con la hora de llegada

#### Scenario: Paciente que ya es de la clínica
- **WHEN** un administrador registra como sobrecupo a un paciente que ya está en la clínica
- **THEN** el sobrecupo usa el registro existente del paciente y no se crea otro

#### Scenario: Recepción verifica el DNI al registrar el sobrecupo
- **WHEN** un recepcionista registra el sobrecupo indicando que verificó el DNI físico de un paciente con cuenta
- **THEN** el documento del paciente queda verificado, igual que al registrar una llegada

### Requirement: El sobrecupo no ocupa cupo
Un sobrecupo SHALL NOT bloquear ni ser bloqueado por las citas programadas del médico: SHALL poder coincidir con ellas y con otros sobrecupos del mismo médico. Los cupos libres que se ofrecen para reservar SHALL seguir siendo los mismos que sin el sobrecupo.

#### Scenario: Médico con todos los cupos ocupados
- **WHEN** recepción registra un sobrecupo para un médico que tiene una cita programada a esa misma hora
- **THEN** el sobrecupo se registra y la cita programada sigue igual

#### Scenario: Disponibilidad no cambia
- **WHEN** un paciente consulta los cupos libres de un médico que hoy tiene un sobrecupo
- **THEN** ve los mismos cupos libres que vería sin ese sobrecupo

### Requirement: Solo con el médico de turno
Un sobrecupo SHALL registrarse solo si, en ese momento, el médico está dentro de un bloque de su horario semanal en esa clínica y no hay una excepción que lo anule. Como el horario de un médico no se cruza entre clínicas de su red, un sobrecupo SHALL NOT dejarlo atendiendo en dos clínicas a la vez.

#### Scenario: Médico fuera de turno
- **WHEN** recepción intenta registrar un sobrecupo para un médico que hoy no tiene turno en esa clínica a esa hora
- **THEN** el servidor rechaza la operación indicando que el médico no está de turno

#### Scenario: Médico con excepción de hoy
- **WHEN** recepción intenta registrar un sobrecupo para un médico que marcó una excepción que cubre la hora actual
- **THEN** el servidor rechaza la operación indicando que el médico no está de turno

### Requirement: Límite diario de sobrecupos
Cada médico SHALL tener un límite diario de sobrecupos por clínica, configurable por quien administra la clínica, con 3 por defecto. Solo los sobrecupos activos del día SHALL contar para el límite; los rechazados o cancelados no cuentan. Al alcanzar el límite, recepción SHALL NOT poder registrar otro sobrecupo para ese médico ese día, aunque lo intenten dos personas a la vez.

#### Scenario: Cuarto sobrecupo con el límite por defecto
- **WHEN** recepción intenta registrar el cuarto sobrecupo del día para un médico con el límite por defecto
- **THEN** el servidor rechaza la operación indicando que se alcanzó el límite de sobrecupos del médico

#### Scenario: Un rechazo libera el cupo diario
- **WHEN** el médico rechaza uno de sus tres sobrecupos del día y recepción registra otro
- **THEN** el nuevo sobrecupo se registra

#### Scenario: Dos registros simultáneos con un solo lugar libre
- **WHEN** dos recepcionistas registran a la vez un sobrecupo para un médico al que le queda un solo lugar en el límite
- **THEN** solo uno se registra y el otro recibe el aviso de límite alcanzado

#### Scenario: Clínica cambia el límite
- **WHEN** el dueño fija en 5 el límite de un médico
- **THEN** recepción puede registrar hasta 5 sobrecupos diarios para ese médico en esa clínica

### Requirement: Cola de llegados del día
La agenda de la clínica SHALL mostrar a recepción y al médico los pacientes que llegaron hoy y aún esperan, tanto los de cita como los de sobrecupo, ordenados por hora de llegada. Cada sobrecupo SHALL distinguirse con una etiqueta. Cada médico SHALL ver solo su propia cola.

#### Scenario: Cola mezclada
- **WHEN** a las 10:20 llegó el paciente de la cita de las 10:30 y a las 10:05 llegó un sobrecupo
- **THEN** la cola muestra primero el sobrecupo, con su etiqueta, y después al paciente de la cita

#### Scenario: Médico ve solo su cola
- **WHEN** un médico abre su agenda del día
- **THEN** ve sus sobrecupos y sus citas con llegada, y no los de otros médicos

### Requirement: El médico rechaza un sobrecupo
El médico SHALL poder rechazar un sobrecupo de su propia agenda mientras siga «llegó». El sobrecupo rechazado SHALL salir de la cola, dejar de contar para el límite diario y registrar quién lo rechazó y cuándo. Recepción SHALL ver que fue rechazado. Un médico SHALL NOT poder rechazar sobrecupos de otro médico ni rechazar citas programadas.

#### Scenario: Médico rechaza un sobrecupo
- **WHEN** el médico rechaza un sobrecupo de su cola
- **THEN** el sobrecupo queda «rechazado», sale de la cola y recepción lo ve como rechazado

#### Scenario: Rechazo de un sobrecupo ajeno
- **WHEN** un médico intenta rechazar un sobrecupo de otro médico de la misma clínica
- **THEN** el servidor responde «permiso denegado»

#### Scenario: Rechazo de una cita programada
- **WHEN** un médico intenta rechazar una cita programada
- **THEN** el servidor rechaza la operación indicando que solo se rechazan sobrecupos

### Requirement: Sobrecupo sin reprogramación ni recordatorio
Un sobrecupo SHALL NOT reprogramarse ni marcarse como «no asistió», y SHALL NOT generar recordatorio. Recepción SHALL poder cancelarlo si el paciente se retira antes de ser atendido; el sobrecupo cancelado deja de contar para el límite diario.

#### Scenario: Paciente se retira
- **WHEN** recepción cancela un sobrecupo porque el paciente se fue
- **THEN** el sobrecupo queda cancelado, sale de la cola y deja de contar para el límite

#### Scenario: Intento de reprogramar un sobrecupo
- **WHEN** recepción intenta reprogramar un sobrecupo
- **THEN** el servidor rechaza la operación indicando que un sobrecupo no se reprograma
