-- Roles de operador: ADMIN lo puede todo; SUPPORT solo las tareas de ayuda.
ALTER TABLE platform.operator
    ADD COLUMN IF NOT EXISTS role VARCHAR(10) NOT NULL DEFAULT 'ADMIN'
        CONSTRAINT ck_operator_role CHECK (role IN ('ADMIN', 'SUPPORT'));

-- Acceso temporal de soporte a la agenda de una clínica, sin datos de pacientes. Lo abre
-- el dueño con un botón (cualquier operador) o dictando un código (solo quien lo pidió).
CREATE TABLE IF NOT EXISTS platform.support_access
(
    id              uuid PRIMARY KEY,
    organization_id uuid        NOT NULL,
    operator_id     uuid,        -- nulo: cualquier operador
    reason          TEXT        NOT NULL,
    code_hash       TEXT,        -- solo en el acceso por código
    code_expires_at TIMESTAMPTZ,
    failed_codes    INT         NOT NULL DEFAULT 0,
    expires_at      TIMESTAMPTZ, -- nulo hasta que se confirma el código
    revoked_at      TIMESTAMPTZ,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_support_access_organization
    ON platform.support_access (organization_id, created_at DESC);
