# Spec Delta

## Purpose

Define cómo se registran los pagos y cómo se restringe y recupera el servicio de una red, sin perder datos ni dejar sin acceso a la información de salud.

## ADDED Requirements

### Requirement: Registro manual de pagos
El operador SHALL registrar cada pago con monto en soles, medio, referencia, fecha y periodo cubierto. El mismo medio y referencia SHALL NOT registrarse dos veces mientras el primer pago siga vigente.

#### Scenario: Pago duplicado
- **WHEN** un operador registra dos veces la misma referencia de Yape
- **THEN** el segundo registro se rechaza y el periodo cubierto no cambia

### Requirement: Corrección de pagos
Un pago SHALL corregirse anulándolo con un motivo, nunca editándolo ni borrándolo. Al anularlo, la fecha cubierta SHALL recalcularse con los pagos vigentes.

#### Scenario: Pago anulado
- **WHEN** un operador anula el último pago de una red
- **THEN** el pago sigue visible como anulado y la etapa se calcula sin él

### Requirement: Pagos adelantados
Un pago cuyo periodo aún no empieza SHALL extender la fecha cubierta si es contiguo a lo ya cubierto. Si deja días sin cubrir, SHALL contar recién desde que empieza su periodo.

#### Scenario: Pago contiguo
- **WHEN** una red cubierta hasta el 31 de diciembre paga del 1 al 31 de enero
- **THEN** su fecha cubierta pasa a ser el 31 de enero

#### Scenario: Pago con hueco
- **WHEN** una red cubierta hasta el 30 de noviembre paga solo enero
- **THEN** en diciembre su etapa se calcula desde el 30 de noviembre, y el 1 de enero vuelve a estar al día

### Requirement: Etapas de impago
La etapa SHALL depender de los días transcurridos desde el último día cubierto, en hora de Lima: al día (0), en gracia (1 a 15), solo lectura (16 a 60) y de baja (61 o más). El plan Gratis SHALL estar siempre al día.

#### Scenario: Límites de cada etapa
- **WHEN** pasan 15, 16, 60 y 61 días desde el último día cubierto
- **THEN** la red está en gracia, en solo lectura, en solo lectura y de baja, respectivamente

#### Scenario: Plan Gratis
- **WHEN** una red Gratis no registra ningún pago
- **THEN** sigue al día

### Requirement: Periodo de gracia
En gracia, la red SHALL conservar todo lo que permite su plan, y el dueño SHALL ver cuándo pasará a solo lectura.

#### Scenario: Reserva en gracia
- **WHEN** un paciente reserva en una clínica cuya red está en gracia
- **THEN** la cita se crea

### Requirement: Solo lectura
En solo lectura, el personal SHALL poder consultar sus pacientes y su agenda, cancelar citas, registrar llegadas e inasistencias y suspender miembros. SHALL NOT poder crear ni reprogramar citas, registrar pacientes, crear clínicas, ampliar el personal ni cambiar horarios o configuración.

#### Scenario: Atender una cita ya reservada
- **WHEN** llega un paciente con cita a una clínica en solo lectura
- **THEN** recepción registra su llegada y el médico puede ver sus datos

#### Scenario: Crear una cita
- **WHEN** recepción intenta crear una cita en solo lectura
- **THEN** el servidor la rechaza indicando que el servicio está restringido

#### Scenario: Página pública
- **WHEN** un visitante abre la página de una clínica en solo lectura
- **THEN** ve la clínica sin cupos y sin mención al pago

### Requirement: Atención en curso
Cuando exista la historia clínica, una atención abierta antes de pasar a solo lectura SHALL poder completarse y cerrarse.

#### Scenario: Atención abierta al cambiar de etapa
- **WHEN** la red pasa a solo lectura con una atención abierta
- **THEN** el médico puede completarla y cerrarla, pero no abrir otra

### Requirement: Baja del servicio
De baja, solo el dueño SHALL poder entrar a la red, para ver su suscripción, exportar los datos y suspender miembros. SHALL NOT borrarse ningún dato, cancelarse citas ni liberarse el enlace o el dominio.

#### Scenario: Médico de una red de baja
- **WHEN** un médico intenta ver la agenda de una clínica de baja
- **THEN** el servidor la rechaza indicando que el servicio está restringido

#### Scenario: Dueño de una red de baja
- **WHEN** el dueño inicia sesión
- **THEN** llega a la página de suscripción, con las opciones de regularizar y exportar

### Requirement: Derechos del paciente en toda etapa
En cualquier etapa, el paciente SHALL poder ver y cancelar sus citas y acceder a sus propios datos. Los recordatorios de citas ya reservadas SHALL seguir enviándose.

#### Scenario: Paciente cancela en una red de baja
- **WHEN** un paciente cancela su cita futura en una clínica de baja
- **THEN** la cita queda cancelada

#### Scenario: Paciente reprograma en solo lectura
- **WHEN** un paciente intenta reprogramar su cita en una clínica en solo lectura
- **THEN** el servidor lo rechaza y la cita original se conserva

### Requirement: Recuperación del servicio
Al registrarse un pago que cubra la fecha actual, la red SHALL volver a estar al día desde la siguiente petición, con sus datos, miembros y configuración intactos.

#### Scenario: Pago tras la baja
- **WHEN** una red de baja paga un periodo que incluye hoy
- **THEN** su personal vuelve a trabajar sin configurar nada de nuevo

#### Scenario: Pago insuficiente
- **WHEN** se registra un pago cuyo periodo termina hace 20 días
- **THEN** la red queda en solo lectura

### Requirement: Avisos al dueño
El sistema SHALL avisar al dueño 7 días antes de vencer su periodo, al vencer, 3 días antes de pasar a solo lectura, al pasar a solo lectura, 7 días antes de la baja y al darse de baja. Cada aviso SHALL enviarse una sola vez por vencimiento.

#### Scenario: Reinicio del servidor
- **WHEN** el servidor se reinicia después de enviar un aviso
- **THEN** ese aviso no se vuelve a enviar

#### Scenario: Pago antes del aviso
- **WHEN** la red paga antes de la fecha de un aviso
- **THEN** ese aviso no se envía

### Requirement: Exportación del dueño
El dueño SHALL poder exportar en cualquier etapa los datos de cada una de sus clínicas: configuración, personal, pacientes, horarios y citas, en un formato legible por otros sistemas. Cada exportación SHALL quedar registrada con quién la hizo y cuándo.

#### Scenario: Exportar de baja
- **WHEN** el dueño de una red de baja exporta una clínica
- **THEN** obtiene un archivo con los datos de esa clínica y de ninguna otra

#### Scenario: Administrador intenta exportar
- **WHEN** un administrador que no es dueño intenta exportar
- **THEN** el servidor responde «permiso denegado»
