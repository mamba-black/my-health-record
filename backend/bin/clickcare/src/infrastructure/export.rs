//! Exportación de los datos de una clínica: un JSON por conjunto dentro de un ZIP.
//!
//! Se genera al vuelo y no se guarda copia en el servidor. Todo se filtra por la
//! clínica, y la descarga queda auditada.

use app_core::domain::audit::{AuditActor, AuditEvent};
use app_core::domain::error::ClickCareError;
use std::io::{Cursor, Write};
use toasty::Db;
use toasty::stmt::{Type, Value};
use uuid::Uuid;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

const OPERATION: &str = "CLINIC_DATA_EXPORTED";
/// Versión del formato de los archivos.
const FORMAT_VERSION: u32 = 1;

/// Cada consulta devuelve un arreglo JSON y recibe el id de la clínica. Los campos de
/// las cuentas se nombran uno a uno: nada de credenciales.
const DATASETS: [(&str, &str); 5] = [
    (
        "clinica",
        "select jsonb_agg(jsonb_build_object('id', id, 'name', name, 'subdomain', subdomain, \
           'custom_domain', custom_domain, 'tax_id', tax_id, 'legal_name', legal_name, \
           'trade_name', trade_name, 'ipress_code', ipress_code, 'timezone', timezone, \
           'address', address, 'status', status, 'created_at', created_at))::text \
         from administration.organization where id = $1",
    ),
    (
        "personal",
        "select jsonb_agg(jsonb_build_object('user_id', m.user_id, 'role', m.role, \
           'status', m.status, 'given_name', u.given_name, 'family_name', u.family_name, \
           'second_family_name', u.second_family_name, 'email', u.email, 'phone', u.phone, \
           'professional_body', u.professional_body, 'license_number', u.license_number, \
           'specialty', u.specialty) order by m.created_at)::text \
         from administration.membership m \
         join identity.user_account u on u.id = m.user_id \
         where m.organization_id = $1",
    ),
    (
        "pacientes",
        "select jsonb_agg(jsonb_build_object('id', id, 'user_id', user_id, 'active', active, \
           'person', person, 'created_at', created_at) order by created_at)::text \
         from administration.patient where organization_id = $1",
    ),
    (
        "horarios",
        "select jsonb_agg(to_jsonb(s) - 'network_id' || jsonb_build_object( \
           'blocks', (select coalesce(jsonb_agg(to_jsonb(b) - 'schedule_id'), '[]') \
                      from scheduling.schedule_block b where b.schedule_id = s.id), \
           'exceptions', (select coalesce(jsonb_agg(to_jsonb(e) - 'schedule_id'), '[]') \
                          from scheduling.schedule_exception e where e.schedule_id = s.id)))::text \
         from scheduling.schedule s where s.organization_id = $1",
    ),
    (
        "citas",
        "select jsonb_agg(to_jsonb(a) - 'network_id' order by lower(a.period))::text \
         from scheduling.appointment a where a.organization_id = $1",
    ),
];

pub struct ClinicExporter {
    db: Db,
}

/// Archivo listo para descargar.
pub struct ClinicArchive {
    pub file_name: String,
    pub content: Vec<u8>,
}

fn failed(error: impl std::fmt::Display) -> ClickCareError {
    ClickCareError::generic(format!("Error al exportar la clínica ({error})"))
}

impl ClinicExporter {
    pub async fn connect(database_url: &str) -> Result<Self, ClickCareError> {
        let db = toasty::Db::builder()
            .models(toasty::models!())
            .connect(database_url)
            .await
            .map_err(failed)?;
        Ok(Self { db })
    }

    pub async fn export(
        &self,
        owner_id: Uuid,
        network_id: Uuid,
        organization_id: Uuid,
        subdomain: &str,
    ) -> Result<ClinicArchive, ClickCareError> {
        let mut db = self.db.clone();
        // Una sola instantánea: los archivos no se contradicen entre sí.
        let mut transaction = db.transaction().await.map_err(failed)?;
        toasty::sql::statement("set transaction isolation level repeatable read")
            .exec(&mut transaction)
            .await
            .map_err(failed)?;

        let now = jiff::Timestamp::now();
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        let manifest = format!(
            "{{\"version\": {FORMAT_VERSION}, \"generated_at\": \"{now}\", \
             \"organization_id\": \"{organization_id}\"}}"
        );
        add(&mut zip, "manifiesto", manifest.as_bytes())?;
        for (name, query) in DATASETS {
            let row = toasty::sql::query(query)
                .bind(organization_id)
                .column_types([Type::String])
                .exec(&mut transaction)
                .await
                .map_err(failed)?
                .pop();
            // `jsonb_agg` sin filas devuelve nulo.
            let json = match row {
                Some(Value::Record(record)) => match record.into_iter().next() {
                    Some(Value::String(json)) => json,
                    _ => "[]".to_string(),
                },
                _ => "[]".to_string(),
            };
            add(&mut zip, name, json.as_bytes())?;
        }

        let mut event = AuditEvent::new(AuditActor::Owner(owner_id), OPERATION);
        event.network_id = Some(network_id);
        event.organization_id = Some(organization_id);
        audit_writer::record_audit(&mut transaction, &event).await?;
        transaction.commit().await.map_err(failed)?;

        Ok(ClinicArchive {
            file_name: format!("clickcare-{subdomain}-{}.zip", &now.to_string()[..10]),
            content: zip.finish().map_err(failed)?.into_inner(),
        })
    }
}

fn add(
    zip: &mut ZipWriter<Cursor<Vec<u8>>>,
    name: &str,
    content: &[u8],
) -> Result<(), ClickCareError> {
    zip.start_file(format!("{name}.json"), SimpleFileOptions::default())
        .map_err(failed)?;
    zip.write_all(content).map_err(failed)
}
