# Spec Delta

## Purpose

Define qué ofrece cada plan a una red clínica y cómo se aplican sus límites sin interrumpir la atención en curso.

## ADDED Requirements

### Requirement: Una suscripción por red
Cada red clínica SHALL tener exactamente una suscripción, que cubre todas sus clínicas. Una red nueva SHALL nacer en el plan Gratis.

#### Scenario: Segunda clínica
- **WHEN** un dueño con plan Agenda crea otra clínica
- **THEN** la clínica nueva usa la misma suscripción y comparte sus límites

#### Scenario: Red nueva
- **WHEN** se crea la red de un dueño nuevo
- **THEN** su suscripción es Gratis y está al día

### Requirement: Catálogo de planes
El sistema SHALL ofrecer estos planes: Gratis (agenda, 1 médico activo y 50 citas al mes), Agenda (agenda sin tope de citas) y Clínica (agenda e historia clínica). Agenda y Clínica se cobran por médico activo contratado.

#### Scenario: Plan Agenda
- **WHEN** una red con plan Agenda al día supera las 50 citas del mes
- **THEN** puede seguir reservando

#### Scenario: Plan Clínica aún no disponible
- **WHEN** un operador intenta asignar el plan Clínica antes de que exista la historia clínica
- **THEN** el servidor rechaza la asignación

### Requirement: Límite mensual de citas
Una red SHALL NOT crear más citas en el mes que las que permite su plan. SHALL contar las reservas del paciente, las de recepción y los sobrecupos creados en el mes calendario de Lima, incluidas las canceladas. Reprogramar SHALL NOT contar de nuevo.

#### Scenario: Tope alcanzado
- **WHEN** una red Gratis con 50 citas creadas en el mes intenta crear otra
- **THEN** el servidor la rechaza indicando el límite de citas, y las citas existentes se siguen atendiendo

#### Scenario: Dos reservas simultáneas
- **WHEN** a una red Gratis con 49 citas le llegan dos reservas a la vez
- **THEN** solo una se crea

#### Scenario: Paciente frente al tope
- **WHEN** un paciente intenta reservar en una red que alcanzó su tope
- **THEN** ve que la clínica no recibe reservas en línea por ahora, sin detalles del plan ni de pagos

### Requirement: Límite de médicos activos
Una red SHALL NOT activar más médicos que los contratados. Un médico SHALL contar una sola vez aunque tenga membresía activa en varias clínicas de la red.

#### Scenario: Médico en dos clínicas de la red
- **WHEN** un médico activo se activa en otra clínica de la misma red
- **THEN** el número de médicos activos no cambia

#### Scenario: Sin cupo
- **WHEN** una red Gratis con un médico activo intenta activar a otro
- **THEN** el servidor rechaza la activación indicando el límite de médicos

### Requirement: Cambio de plan
El operador SHALL poder cambiar el plan y la cantidad de médicos contratados indicando un motivo. Reducirlos SHALL NOT suspender médicos ni borrar datos: solo SHALL impedir altas nuevas mientras se supere el límite.

#### Scenario: Reducción por debajo del uso
- **WHEN** una red con tres médicos activos pasa a un plan de un médico
- **THEN** los tres siguen activos y no se puede activar a un cuarto

### Requirement: Paso a un plan pagado
Al pasar de Gratis a un plan pagado, la red SHALL empezar en periodo de gracia, contado desde el día del cambio, hasta que se registre un pago que cubra la fecha actual.

#### Scenario: Cambio sin pago registrado
- **WHEN** un operador pasa una red Gratis al plan Agenda sin registrar un pago
- **THEN** la red usa el plan Agenda en gracia y ese es su primer día de gracia

### Requirement: Historias del plan Gratis
Cuando exista la historia clínica, su límite en el plan Gratis SHALL aplicarse solo a crear historias de pacientes nuevos, y SHALL NOT impedir leer ni continuar las existentes.

#### Scenario: Paciente con historia
- **WHEN** una red alcanza su límite de historias y atiende a un paciente que ya tiene una
- **THEN** puede leerla y registrar la atención

### Requirement: Uso visible para el dueño
El dueño SHALL poder ver su plan, su etapa, la fecha hasta la que está cubierto y su consumo frente a los límites. Los demás miembros SHALL ver solo que el servicio está restringido.

#### Scenario: Dueño consulta su plan
- **WHEN** el dueño abre la página de suscripción
- **THEN** ve plan, etapa, fecha cubierta, médicos activos y citas del mes

#### Scenario: Recepcionista consulta el plan
- **WHEN** un recepcionista pide los datos de la suscripción
- **THEN** el servidor responde «permiso denegado»
