-- Comprobante que sube el dueño de una clínica para que el operador verifique su pago.
CREATE TABLE IF NOT EXISTS subscription.payment_proof
(
    id            uuid PRIMARY KEY,
    network_id    uuid        NOT NULL,
    file_name     TEXT        NOT NULL,
    content_type  VARCHAR(30) NOT NULL,
    content       BYTEA       NOT NULL,
    uploaded_by   uuid        NOT NULL,
    status        VARCHAR(10) NOT NULL DEFAULT 'PENDING',
    reject_reason TEXT,
    reviewed_by   uuid,        -- platform.operator
    reviewed_at   TIMESTAMPTZ,
    payment_id    uuid REFERENCES subscription.payment (id),
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),

    CONSTRAINT ck_payment_proof_status CHECK (status IN ('PENDING', 'APPROVED', 'REJECTED'))
);

CREATE INDEX IF NOT EXISTS idx_payment_proof_network
    ON subscription.payment_proof (network_id, id DESC);
