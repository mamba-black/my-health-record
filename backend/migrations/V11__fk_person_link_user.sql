-- Clave foránea de `identity.person_link.user_id` hacia `identity.user_account(id)`.
--
-- Ambas tablas pertenecen al mismo Bounded Context (`identity`), por lo que la
-- integridad referencial dentro del esquema puede imponerse en PostgreSQL sin
-- acoplar contextos acotados externos.

DELETE FROM identity.person_link pl
WHERE NOT EXISTS (SELECT 1
                  FROM identity.user_account ua
                  WHERE ua.id = pl.user_id);

ALTER TABLE identity.person_link
    DROP CONSTRAINT IF EXISTS fk_person_link_user;

ALTER TABLE identity.person_link
    ADD CONSTRAINT fk_person_link_user
        FOREIGN KEY (user_id) REFERENCES identity.user_account (id) ON DELETE CASCADE;
