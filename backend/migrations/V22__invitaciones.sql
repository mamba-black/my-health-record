-- Invitaciones por código para sumar personal (openspec: clinic-invitation-codes).
-- Del código solo se guarda su resumen. El estado se deriva de las columnas.
CREATE TABLE IF NOT EXISTS administration.clinic_invitation
(
    id              uuid PRIMARY KEY,
    organization_id uuid        NOT NULL,
    role            VARCHAR(20) NOT NULL, -- PRACTITIONER | RECEPTIONIST
    code_hash       TEXT        NOT NULL UNIQUE,
    expires_at      TIMESTAMPTZ NOT NULL,
    issued_by       uuid        NOT NULL,
    issued_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    redeemed_by     uuid,
    redeemed_at     TIMESTAMPTZ,
    revoked_by      uuid,
    revoked_at      TIMESTAMPTZ,

    CONSTRAINT ck_invitation_role CHECK (role IN ('PRACTITIONER', 'RECEPTIONIST')),
    CONSTRAINT fk_invitation_organization
        FOREIGN KEY (organization_id) REFERENCES administration.organization (id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_invitation_organization
    ON administration.clinic_invitation (organization_id);

-- Canjes fallidos, para limitar los intentos aunque haya varias réplicas.
CREATE TABLE IF NOT EXISTS administration.invitation_redeem_failure
(
    user_id   uuid        NOT NULL,
    failed_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_invitation_failure_user
    ON administration.invitation_redeem_failure (user_id, failed_at);
