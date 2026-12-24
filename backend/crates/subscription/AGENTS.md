# Suscripciones Bounded Context (`crates/subscription`)

* **Responsabilidad**: lo que cada red clínica contrata y paga a ClickCare: planes, límites, pagos manuales y etapas de impago.
* **No confundir con `crates/billing`**, que es lo que la clínica cobra a sus pacientes.
* **Recursos FHIR**: ninguno.
* **Esquema**: `subscription` (`network_subscription`, `payment`, `monthly_usage`, `notice`), creado en V14.
* **Estado**: dominio, planes y pagos implementados (los gestiona el operador por `PlatformAdminApi`), incluido marcar un mes pagado (`MarkMonthPaid`) y la constancia numerada de cada pago (`GetPaymentReceipt`, no es un comprobante ante SUNAT). Aún no restringe a nadie: la aplicación en `authorize` y los límites están pendientes en [`platform-admin-and-subscriptions`](../../../openspec/changes/platform-admin-and-subscriptions/tasks.md).

| Módulo | Contenido |
|---|---|
| `domain/plan.rs` | `Plan`: capacidades, límites y si se puede asignar |
| `domain/stage.rs` | `stage`: etapa según el último día cubierto |
| `domain/payment.rs` | `Payment`: registro, anulación y `covered_through` |
| `domain/network_subscription.rs` | `NetworkSubscription`: lo contratado por una red |
| `domain/calendar.rs` | Fechas civiles en hora de Lima |

## Reglas de Dominio

* **Una suscripción por red** (`network_id`), que cubre todas sus clínicas. Un trigger la crea en plan Gratis con cada red nueva.
* **La etapa se calcula, nunca se guarda**: al día, en gracia (1–15 días), solo lectura (16–60) y de baja (61 o más). El plan Gratis está siempre al día.
* **Un pago no se edita ni se borra**: se anula con un motivo. Medio y referencia no se repiten entre pagos vigentes.
* **Los pagos adelantados cuentan solo si no dejan huecos**: un pago que empieza en el futuro extiende la cobertura si es contiguo a ella; si no, cuenta desde que empieza.
* **Nada borra datos de la clínica**, en ninguna etapa.
* `SubscriptionStage` y `Capability` viven en `app_core::domain::subscription`, porque los usará la regla de autorización.
