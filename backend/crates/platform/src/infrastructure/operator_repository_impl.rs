use crate::domain::error::PlatformError;
use crate::domain::operator::{LOCK_MINUTES, MAX_FAILED_ATTEMPTS, Operator, OperatorRole};
use crate::domain::repository::OperatorRepository;
use crate::infrastructure::db_error;
use app_core::domain::audit::AuditEvent;
use async_trait::async_trait;
use audit_writer::{Row, record_audit};
use jiff::ToSpan;
use toasty::Db;
use toasty::stmt::{Type, Value};
use uuid::Uuid;

/// Restricciones de V14.
const UNIQUE_EMAIL: &str = "uq_operator_email";
const UNIQUE_GOOGLE_SUB: &str = "operator_google_sub_key";

/// Columnas que lee [`operator`], en su orden.
const COLUMNS: &str = "id, email, google_sub, totp_secret_encrypted, totp_last_step, active, role";

fn operator(row: Value) -> Result<Operator, PlatformError> {
    let mut row = Row::new(row);
    Ok(Operator {
        id: row.required()?,
        email: row.required()?,
        google_sub: row.optional()?,
        encrypted_secret: row.optional()?.unwrap_or_default(),
        last_step: row.optional()?,
        active: row.required()?,
        role: OperatorRole::from_code(&row.required::<String>()?),
    })
}

pub(crate) struct OperatorRepositoryImpl {
    pub(crate) db: Db,
}

impl OperatorRepositoryImpl {
    /// Operador cuya columna única `column` vale `value`.
    async fn find(
        &self,
        column: &'static str,
        value: impl Into<Value>,
    ) -> Result<Option<Operator>, PlatformError> {
        toasty::sql::query(format!(
            "select {COLUMNS} from platform.operator where {column} = $1"
        ))
        .bind(value)
        .column_types([
            Type::Uuid,
            Type::String,
            Type::String,
            Type::Bytes,
            Type::I64,
            Type::Bool,
            Type::String,
        ])
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al leer el operador"))?
        .pop()
        .map(operator)
        .transpose()
    }
}

#[async_trait]
impl OperatorRepository for OperatorRepositoryImpl {
    async fn find_by_id(&self, id: &Uuid) -> Result<Option<Operator>, PlatformError> {
        self.find("id", *id).await
    }

    async fn find_by_email(&self, email: &str) -> Result<Option<Operator>, PlatformError> {
        self.find("email", email.to_string()).await
    }

    async fn insert(&self, operator: &Operator, event: &AuditEvent) -> Result<(), PlatformError> {
        let mut db = self.db.clone();
        let mut transaction = db
            .transaction()
            .await
            .map_err(db_error("Error al abrir el alta del operador"))?;
        toasty::sql::statement(
            "insert into platform.operator (id, email, totp_secret_encrypted, active, role) \
             values ($1, $2, $3, $4, $5)",
        )
        .bind(operator.id)
        .bind(operator.email.clone())
        .bind(operator.encrypted_secret.clone())
        .bind(operator.active)
        .bind(operator.role.code().to_string())
        .exec(&mut transaction)
        .await
        .map_err(|error| {
            if error.to_string().contains(UNIQUE_EMAIL) {
                PlatformError::OperatorAlreadyExists
            } else {
                db_error("Error al guardar el operador")(error)
            }
        })?;
        record_audit(&mut transaction, event).await?;
        transaction
            .commit()
            .await
            .map_err(db_error("Error al confirmar el alta del operador"))
    }

    async fn enroll(
        &self,
        id: &Uuid,
        encrypted_secret: &[u8],
        role: OperatorRole,
        event: &AuditEvent,
    ) -> Result<(), PlatformError> {
        let mut db = self.db.clone();
        let mut transaction = db
            .transaction()
            .await
            .map_err(db_error("Error al abrir el cambio de segundo factor"))?;
        toasty::sql::statement(
            "update platform.operator \
             set totp_secret_encrypted = $2, totp_last_step = null, active = true, \
                 failed_attempts = 0, first_failed_at = null, locked_until = null, \
                 updated_at = now(), role = $3 \
             where id = $1",
        )
        .bind(*id)
        .bind(encrypted_secret.to_vec())
        .bind(role.code().to_string())
        .exec(&mut transaction)
        .await
        .map_err(db_error("Error al cambiar el segundo factor"))?;
        record_audit(&mut transaction, event).await?;
        transaction
            .commit()
            .await
            .map_err(db_error("Error al confirmar el segundo factor"))
    }

    async fn disable(&self, id: &Uuid, event: &AuditEvent) -> Result<(), PlatformError> {
        let mut db = self.db.clone();
        let mut transaction = db
            .transaction()
            .await
            .map_err(db_error("Error al abrir la baja del operador"))?;
        toasty::sql::statement(
            "update platform.operator set active = false, updated_at = now() where id = $1",
        )
        .bind(*id)
        .exec(&mut transaction)
        .await
        .map_err(db_error("Error al desactivar el operador"))?;
        record_audit(&mut transaction, event).await?;
        transaction
            .commit()
            .await
            .map_err(db_error("Error al confirmar la baja del operador"))
    }

    async fn begin_attempt(&self, id: &Uuid, now: jiff::Timestamp) -> Result<bool, PlatformError> {
        let lock = LOCK_MINUTES.minutes();
        // Una sola sentencia: el bloqueo de la fila ordena los intentos simultáneos. El
        // contador vuelve a empezar cuando el primer fallo sale de la ventana.
        let updated = toasty::sql::statement(
            "update platform.operator o \
             set failed_attempts = c.attempts, \
                 first_failed_at = c.first_failed_at, \
                 locked_until = case when c.attempts >= $4 then $5 end \
             from (select id, \
                     case when first_failed_at > $3 then failed_attempts + 1 else 1 end attempts, \
                     case when first_failed_at > $3 then first_failed_at else $2 end first_failed_at \
                   from platform.operator where id = $1 for update) c \
             where o.id = c.id and o.active and (o.locked_until is null or o.locked_until <= $2)",
        )
        .bind(*id)
        .bind(now)
        .bind(now - lock)
        .bind(MAX_FAILED_ATTEMPTS)
        .bind(now + lock)
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al contar el intento de ingreso"))?;
        Ok(updated == 1)
    }

    async fn complete_sign_in(
        &self,
        id: &Uuid,
        step: i64,
        google_sub: &str,
        event: &AuditEvent,
    ) -> Result<bool, PlatformError> {
        let mut db = self.db.clone();
        let mut transaction = db
            .transaction()
            .await
            .map_err(db_error("Error al abrir el ingreso del operador"))?;
        let updated = toasty::sql::statement(
            "update platform.operator \
             set totp_last_step = $2, google_sub = $3, failed_attempts = 0, \
                 first_failed_at = null, locked_until = null, updated_at = now() \
             where id = $1 and active \
               and (totp_last_step is null or totp_last_step < $2) \
               and (google_sub is null or google_sub = $3)",
        )
        .bind(*id)
        .bind(step)
        .bind(google_sub.to_string())
        .exec(&mut transaction)
        .await;
        match updated {
            Ok(1) => {}
            Ok(_) => return Ok(false),
            // Esa cuenta de Google ya es de otro operador.
            Err(error) if error.to_string().contains(UNIQUE_GOOGLE_SUB) => return Ok(false),
            Err(error) => return Err(db_error("Error al completar el ingreso")(error)),
        }
        record_audit(&mut transaction, event).await?;
        transaction
            .commit()
            .await
            .map_err(db_error("Error al confirmar el ingreso"))?;
        Ok(true)
    }
}
