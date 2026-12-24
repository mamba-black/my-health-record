-- Límites de cada plan, editables por el administrador. Sin fila, rigen los del código.
CREATE TABLE IF NOT EXISTS subscription.plan_limits
(
    plan                   VARCHAR(10) PRIMARY KEY,
    max_practitioners      INTEGER,     -- nulo: los médicos contratados
    appointments_per_month INTEGER,     -- nulo: sin límite
    updated_at             TIMESTAMPTZ NOT NULL DEFAULT now(),

    CONSTRAINT ck_plan_limits_plan CHECK (plan IN ('FREE', 'AGENDA', 'CLINIC')),
    CONSTRAINT ck_plan_limits_values CHECK (max_practitioners > 0 AND appointments_per_month > 0)
);
