-- Dominio propio de una clínica (p. ej. `miclinica.com`): al entrar por él, el login
-- ya sabe qué clínica es. En minúsculas, sin protocolo ni puerto. Por ahora lo registra
-- quien opera la plataforma, junto con el DNS y el certificado de ese dominio.
ALTER TABLE administration.organization
    ADD COLUMN IF NOT EXISTS custom_domain TEXT;

ALTER TABLE administration.organization
    ADD CONSTRAINT organization_custom_domain_lowercase
        CHECK (custom_domain = lower(custom_domain));

CREATE UNIQUE INDEX IF NOT EXISTS organization_custom_domain_key
    ON administration.organization (custom_domain);
