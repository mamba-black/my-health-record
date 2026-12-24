-- Cambio de plan que pide el dueño y aprueba o rechaza un operador.
CREATE TABLE IF NOT EXISTS subscription.plan_request
(
    id                       uuid PRIMARY KEY,
    network_id               uuid        NOT NULL,
    plan                     VARCHAR(10) NOT NULL,
    contracted_practitioners INTEGER     NOT NULL CHECK (contracted_practitioners >= 1),
    status                   VARCHAR(10) NOT NULL DEFAULT 'PENDING',
    requested_by             uuid        NOT NULL,
    reject_reason            TEXT,
    reviewed_by              uuid,        -- platform.operator
    reviewed_at              TIMESTAMPTZ,
    created_at               TIMESTAMPTZ NOT NULL DEFAULT now(),

    CONSTRAINT ck_plan_request_status
        CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED', 'REPLACED'))
);

-- Un solo pedido por revisar en cada red.
CREATE UNIQUE INDEX IF NOT EXISTS uq_plan_request_pending
    ON subscription.plan_request (network_id) WHERE status = 'PENDING';
CREATE INDEX IF NOT EXISTS idx_plan_request_network
    ON subscription.plan_request (network_id, id DESC);
