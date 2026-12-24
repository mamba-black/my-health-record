# Spec Delta

## Purpose

Deja constancia inalterable de lo que cada operador consulta y cambia, para poder rendir cuentas ante las clínicas.

## ADDED Requirements

### Requirement: Registro de cada operación
Cada consulta y cambio de un operador SHALL registrar quién lo hizo, cuándo, qué operación fue, sobre qué red o clínica y, en los cambios, el motivo y los valores anterior y nuevo. Si el registro no puede guardarse, la operación SHALL fallar sin aplicar cambios.

#### Scenario: Cambio registrado
- **WHEN** un operador suspende una clínica
- **THEN** queda un registro con el operador, la fecha, la clínica, el motivo y ambos estados

#### Scenario: Falla el registro
- **WHEN** no se puede guardar el registro de un cambio
- **THEN** el operador recibe un error y la clínica no cambia

### Requirement: Registro inalterable
El registro SHALL admitir solo inserciones. SHALL NOT existir una operación para editarlo o borrarlo, y la base de datos SHALL rechazar esos intentos.

#### Scenario: Intento de borrado
- **WHEN** la aplicación intenta borrar una fila del registro
- **THEN** la base de datos rechaza la operación

### Requirement: Consulta del registro
El operador SHALL poder consultar el registro filtrando por clínica, red, operador y fechas. Los registros SHALL NOT contener credenciales ni datos de pacientes.

#### Scenario: Historial de una clínica
- **WHEN** un operador consulta el registro de una clínica
- **THEN** ve sus operaciones de la más reciente a la más antigua
