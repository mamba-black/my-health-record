# Spec Delta

## Purpose

Define quién opera la plataforma ClickCare, cómo ingresa y por qué esa identidad nunca concede permisos dentro de una clínica ni acceso a datos de pacientes.

## ADDED Requirements

### Requirement: Identidad de operador separada
El operador SHALL tener una identidad propia, ajena a las cuentas y redes de las clínicas. Ser operador SHALL NOT conceder ninguna membresía ni acción de clínica, y ninguna membresía SHALL conceder acciones de operador.

#### Scenario: Operador llama a una operación de clínica
- **WHEN** un operador usa su sesión para buscar pacientes
- **THEN** el servidor responde «no autenticado»

#### Scenario: Dueño llama a una operación de plataforma
- **WHEN** el dueño de una clínica usa su sesión para listar todas las clínicas
- **THEN** el servidor responde «no autenticado»

### Requirement: Alta y baja de operadores
Los operadores SHALL darse de alta, desactivarse y recuperar su segundo factor solo por un comando del servidor. El sistema SHALL NOT ofrecer un registro público de operadores.

#### Scenario: Correo no autorizado
- **WHEN** alguien con una cuenta de Google válida que no es operador intenta ingresar al panel
- **THEN** el servidor rechaza el ingreso sin indicar si el correo existe

#### Scenario: Operador desactivado con sesión abierta
- **WHEN** se desactiva a un operador que tiene una sesión vigente
- **THEN** su siguiente petición se rechaza como no autenticada

### Requirement: Ingreso con segundo factor
El ingreso de un operador SHALL exigir su cuenta de Google verificada y un código temporal de segundo factor. Un código SHALL servir una sola vez.

#### Scenario: Ingreso sin segundo factor
- **WHEN** un operador se identifica con Google y no envía un código válido
- **THEN** no obtiene una sesión

#### Scenario: Código reutilizado
- **WHEN** se envía un código que ya se usó
- **THEN** el servidor rechaza el ingreso

#### Scenario: Cinco códigos fallidos
- **WHEN** un operador falla cinco códigos en 15 minutos
- **THEN** el servidor rechaza nuevos intentos durante 15 minutos

### Requirement: Sesión corta de operador
La sesión de operador SHALL vencer a los 30 minutos y SHALL NOT renovarse sin volver a ingresar.

#### Scenario: Sesión vencida
- **WHEN** pasan más de 30 minutos desde el ingreso
- **THEN** la siguiente petición se rechaza como no autenticada
