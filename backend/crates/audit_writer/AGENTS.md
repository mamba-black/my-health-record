# Escritura de Auditoría (`crates/audit_writer`)

* **Responsabilidad**: insertar un `AuditEvent` (de `crates/core`) con la función SQL `platform.record_audit`, dentro de la transacción del cambio que registra.
* **No es un Bounded Context**: es infraestructura compartida. Está aparte porque `crates/core` no puede depender de librerías de base de datos.
* **Quién la usa**: solo la capa `infrastructure` de los contextos (`administration`, `platform`, `subscription`). `domain` y `application` nunca la importan.
* **`Row`**: lector de las filas de SQL crudo que comparten `platform` y `subscription`.
