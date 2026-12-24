# Spec Delta

## Purpose

Permite al operador conocer y administrar las clínicas como clientes de la plataforma, sin ver información de sus pacientes.

## ADDED Requirements

### Requirement: Consulta administrativa de clínicas
El operador SHALL poder listar y buscar las clínicas de todas las redes y ver, de cada una, su nombre, RUC, enlace, dominio, estado, dueño, plan, etapa, datos de configuración faltantes y totales de médicos activos y citas del mes.

#### Scenario: Buscar por RUC
- **WHEN** un operador busca un RUC registrado
- **THEN** obtiene la clínica con su red, estado, plan y etapa

### Requirement: Sin datos de pacientes
Las operaciones de plataforma SHALL NOT devolver ni modificar datos de pacientes, citas individuales, historias, recetas ni colegiaturas, y SHALL NOT permitir actuar en nombre de otro usuario. La actividad SHALL mostrarse solo como totales.

#### Scenario: Detalle de una clínica con citas
- **WHEN** un operador abre el detalle de una clínica con citas del mes
- **THEN** ve la cantidad de citas y ningún paciente, médico, horario ni motivo asociado a ellas

### Requirement: Suspensión de una clínica
El operador SHALL poder suspender una clínica indicando un motivo. Mientras esté suspendida, sus acciones SHALL rechazarse porque la clínica no está activa, salvo la exportación del dueño. La suspensión SHALL ser independiente de la etapa de pago.

#### Scenario: Suspender sin motivo
- **WHEN** un operador intenta suspender una clínica sin indicar el motivo
- **THEN** el servidor rechaza la suspensión

#### Scenario: Pago de una clínica suspendida
- **WHEN** se registra el pago de una red que tiene una clínica suspendida por el operador
- **THEN** la clínica sigue suspendida

### Requirement: Reactivación de una clínica
El operador SHALL poder reactivar una clínica suspendida indicando un motivo, y la clínica SHALL volver al estado que tenía antes de suspenderse.

#### Scenario: Clínica pendiente
- **WHEN** se reactiva una clínica suspendida mientras estaba pendiente de activación
- **THEN** vuelve a quedar pendiente de activación, no activa

### Requirement: Dominio propio
El operador SHALL poder asignar, cambiar o quitar el dominio propio de una clínica indicando un motivo. Un dominio SHALL pertenecer a una sola clínica.

#### Scenario: Dominio ocupado
- **WHEN** un operador asigna a una clínica un dominio que ya usa otra
- **THEN** el servidor rechaza el cambio y conserva ambos dominios como estaban
