// Siembra una red nueva con una clínica activa y su dueño, para el panel de operadores.
// Uso: bun --env-file=../backend/.env e2e/support/seed-admin-clinic.ts [citas usadas este mes] [días de atraso]
// Imprime `{ "organizationId", "name", "taxId", "ownerEmail" }`.
const sql = new Bun.SQL(process.env.PG_URL as string);
const [networkId, organizationId, ownerId] = [
  Bun.randomUUIDv7(),
  Bun.randomUUIDv7(),
  Bun.randomUUIDv7(),
];
const suffix = organizationId.slice(-12);
const name = `Clínica Panel ${suffix}`;
const ownerEmail = `e2e.dueno.${suffix}@clickcare.test`;
const taxId = `20${String(Math.floor(Math.random() * 1e9)).padStart(9, "0")}`;

await sql`insert into administration.clinical_network (id, name) values (${networkId}, ${name})`;
await sql`
  insert into identity.user_account (id, network_id, given_name, email, preferred_role)
  values (${ownerId}, ${networkId}, 'Dueña E2E', ${ownerEmail}, 'CLINIC_OWNER')`;
const memberEmail = `e2e.personal.${suffix}@clickcare.test`;
await sql`
  insert into identity.user_account
    (id, network_id, given_name, family_name, phone, document_type, document_value, email, preferred_role)
  values (${Bun.randomUUIDv7()}, ${networkId}, 'Personal E2E', 'Prueba', '+51999888777', 'DNI',
    ${String(Math.floor(Math.random() * 1e8)).padStart(8, "0")}, ${memberEmail}, 'PATIENT')`;
await sql`
  insert into administration.organization
    (id, network_id, subdomain, name, tax_id, owner_user_id, status, active)
  values (${organizationId}, ${networkId}, ${`panel-${suffix}`}, ${name}, ${taxId}, ${ownerId}, 'ACTIVE', true)`;
await sql`
  insert into administration.membership (id, organization_id, user_id, role, status)
  values (${Bun.randomUUIDv7()}, ${organizationId}, ${ownerId}, 'OWNER', 'ACTIVE')`;
// Como en el alta real: la red es la raíz de su dueño.
await sql`update administration.clinical_network set owner_user_id = ${ownerId} where id = ${networkId}`;
const used = Number(process.argv[2] ?? 0);
if (used > 0) {
  await sql`
    insert into subscription.monthly_usage (network_id, month, appointments)
    values (${networkId}, date_trunc('month', now() at time zone 'America/Lima')::date, ${used})`;
}
const overdueDays = Number(process.argv[3] ?? 0);
if (overdueDays > 0) {
  await sql`
    update subscription.network_subscription
    set plan = 'AGENDA', contracted_practitioners = 1,
        courtesy_through = (now() at time zone 'America/Lima')::date - ${overdueDays}::int
    where network_id = ${networkId}`;
}
await sql.close();
console.log(
  JSON.stringify({ organizationId, name, subdomain: `panel-${suffix}`, taxId, ownerEmail, memberEmail }),
);
