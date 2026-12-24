use crate::domain::organization::Organization;
use crate::domain::organization::clinic_operation_repository::{
    ActivePractitioners, ClinicOperationError, ClinicOperationRepository, ClinicSuspension,
    OperatedClinic,
};
use crate::infrastructure::repository::organization_repository_impl::OrganizationRecord;
use crate::infrastructure::repository::{db_error, uuid_column};
use app_core::domain::access::{ClinicStatus, MembershipRole, MembershipStatus};
use app_core::domain::audit::AuditEvent;
use app_core::domain::error::ClickCareError;
use async_trait::async_trait;
use audit_writer::{optional_text, record_audit};
use toasty::Db;
use toasty::sql::Statement;
use toasty::stmt::Type;
use uuid::Uuid;

/// Índice único de dominios propios (V13).
const UNIQUE_DOMAIN: &str = "organization_custom_domain_key";
/// Restricción de enlaces únicos (V1).
const UNIQUE_SUBDOMAIN: &str = "organization_subdomain_key";

impl TryFrom<OrganizationRecord> for OperatedClinic {
    type Error = ClickCareError;

    fn try_from(record: OrganizationRecord) -> Result<Self, Self::Error> {
        let reason = record.suspension_reason.clone();
        let at = record.suspended_at;
        // Sin estado previo (suspendida antes de V14), vuelve a pendiente.
        let previous_status = record
            .suspended_from_status
            .as_deref()
            .and_then(ClinicStatus::from_code)
            .unwrap_or(ClinicStatus::PendingSetup);
        let organization = Organization::try_from(record)?;
        let suspension =
            (organization.status == ClinicStatus::Suspended).then_some(ClinicSuspension {
                reason,
                at,
                previous_status,
            });
        Ok(OperatedClinic {
            organization,
            suspension,
        })
    }
}

pub(crate) struct ClinicOperationRepositoryImpl {
    pub(crate) db: Db,
}

impl ClinicOperationRepositoryImpl {
    /// Ejecuta `change` y registra `event` juntos. `change` debe afectar una fila.
    async fn apply(
        &self,
        change: Statement,
        event: &AuditEvent,
    ) -> Result<(), ClinicOperationError> {
        let mut db = self.db.clone();
        let mut transaction = db
            .transaction()
            .await
            .map_err(db_error("Error al abrir el cambio de la clínica".into()))?;
        let updated = change.exec(&mut transaction).await.map_err(|error| {
            if error.to_string().contains(UNIQUE_DOMAIN) {
                ClinicOperationError::DomainTaken
            } else if error.to_string().contains(UNIQUE_SUBDOMAIN) {
                ClinicOperationError::SubdomainTaken
            } else if error.to_string().contains("limit_practitioners") {
                ClinicOperationError::PractitionerLimit
            } else {
                db_error("Error al cambiar la clínica".into())(error).into()
            }
        })?;
        if updated != 1 {
            return Err(ClinicOperationError::Conflict);
        }
        record_audit(&mut transaction, event).await?;
        transaction.commit().await.map_err(db_error(
            "Error al confirmar el cambio de la clínica".into(),
        ))?;
        Ok(())
    }
}

#[async_trait]
impl ClinicOperationRepository for ClinicOperationRepositoryImpl {
    async fn search(
        &self,
        text: &str,
        before_id: Option<&Uuid>,
        limit: u32,
    ) -> Result<Vec<OperatedClinic>, ClinicOperationError> {
        let rows = toasty::sql::query(
            "select id from administration.organization \
             where ($1 = '' or tax_id = $1 \
                    or position(lower($1) in lower(concat_ws(' ', name, trade_name, legal_name, \
                                                             subdomain, custom_domain))) > 0) \
               and ($2 = '' or id < nullif($2, '')::uuid) \
             order by id desc \
             limit $3",
        )
        .bind(text.to_string())
        .bind(optional_text(before_id))
        .bind(i64::from(limit))
        .column_types([Type::Uuid])
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al buscar clínicas".into()))?;
        let ids = uuid_column(rows)?;
        if ids.is_empty() {
            return Ok(Vec::new());
        }
        OrganizationRecord::filter(OrganizationRecord::fields().id().in_list(ids))
            .order_by(OrganizationRecord::fields().id().desc())
            .exec(&mut self.db.clone())
            .await
            .map_err(db_error("Error al leer las clínicas".into()))?
            .into_iter()
            .map(|record| Ok(OperatedClinic::try_from(record)?))
            .collect()
    }

    async fn find(&self, id: &Uuid) -> Result<Option<OperatedClinic>, ClinicOperationError> {
        Ok(OrganizationRecord::filter_by_id(*id)
            .first()
            .exec(&mut self.db.clone())
            .await
            .map_err(db_error(format!("Error al consultar la clínica id={id}")))?
            .map(OperatedClinic::try_from)
            .transpose()?)
    }

    async fn active_practitioners(
        &self,
        organization_id: &Uuid,
        network_id: &Uuid,
    ) -> Result<ActivePractitioners, ClinicOperationError> {
        let unexpected = |detail: String| {
            ClinicOperationError::Unknown(ClickCareError::generic(format!(
                "Conteo de médicos inesperado ({detail})"
            )))
        };
        let row = toasty::sql::query(
            "select count(distinct m.user_id) filter (where o.id = $1), count(distinct m.user_id) \
             from administration.membership m \
             join administration.organization o on o.id = m.organization_id \
             where o.network_id = $2 and m.role = 'PRACTITIONER' and m.status = 'ACTIVE'",
        )
        .bind(*organization_id)
        .bind(*network_id)
        .column_types([Type::I64, Type::I64])
        .exec(&mut self.db.clone())
        .await
        .map_err(db_error("Error al contar los médicos activos".into()))?
        .into_iter()
        .next()
        .ok_or_else(|| unexpected("sin filas".to_string()))?;
        let counts = row
            .into_record()
            .fields
            .into_iter()
            .map(|value| {
                i64::try_from(value)
                    .map_err(|error| unexpected(error.to_string()))
                    .and_then(|count| {
                        u32::try_from(count).map_err(|error| unexpected(error.to_string()))
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        match counts[..] {
            [in_clinic, in_network] => Ok(ActivePractitioners {
                in_clinic,
                in_network,
            }),
            _ => Err(unexpected("columnas".to_string())),
        }
    }

    async fn suspend(
        &self,
        id: &Uuid,
        current: ClinicStatus,
        reason: &str,
        event: &AuditEvent,
    ) -> Result<(), ClinicOperationError> {
        let change = toasty::sql::statement(
            "update administration.organization \
             set suspended_from_status = status, status = 'SUSPENDED', active = false, \
                 suspended_at = now(), suspension_reason = $3, updated_at = now() \
             where id = $1 and status = $2 and status <> 'SUSPENDED'",
        )
        .bind(*id)
        .bind(current.code().to_string())
        .bind(reason.to_string());
        self.apply(change, event).await
    }

    async fn reactivate(
        &self,
        id: &Uuid,
        restored: ClinicStatus,
        event: &AuditEvent,
    ) -> Result<(), ClinicOperationError> {
        let change = toasty::sql::statement(
            "update administration.organization \
             set status = $2, active = ($2 = 'ACTIVE'), suspended_from_status = null, \
                 suspended_at = null, suspension_reason = null, updated_at = now() \
             where id = $1 and status = 'SUSPENDED' \
               and coalesce(suspended_from_status, 'PENDING_SETUP') = $2",
        )
        .bind(*id)
        .bind(restored.code().to_string());
        self.apply(change, event).await
    }

    async fn set_custom_domain(
        &self,
        id: &Uuid,
        current: Option<&str>,
        domain: Option<&str>,
        event: &AuditEvent,
    ) -> Result<(), ClinicOperationError> {
        let change = toasty::sql::statement(
            "update administration.organization \
             set custom_domain = nullif($2, ''), updated_at = now() \
             where id = $1 and coalesce(custom_domain, '') = $3",
        )
        .bind(*id)
        .bind(optional_text(domain))
        .bind(optional_text(current));
        self.apply(change, event).await
    }

    async fn set_membership_status(
        &self,
        id: &Uuid,
        membership_id: &Uuid,
        current: MembershipStatus,
        status: MembershipStatus,
        event: &AuditEvent,
    ) -> Result<(), ClinicOperationError> {
        // Nunca deja a la clínica sin un dueño activo.
        let change = toasty::sql::statement(
            "update administration.membership m set status = $4, updated_at = now() \
             where m.id = $1 and m.organization_id = $2 and m.status = $3 \
               and ($4 = 'ACTIVE' or m.role <> 'OWNER' or exists (\
                    select 1 from administration.membership o \
                    where o.organization_id = $2 and o.role = 'OWNER' \
                      and o.status = 'ACTIVE' and o.id <> $1))",
        )
        .bind(*membership_id)
        .bind(*id)
        .bind(current.code().to_string())
        .bind(status.code().to_string());
        self.apply(change, event).await
    }

    async fn invite_member(
        &self,
        id: &Uuid,
        user_id: &Uuid,
        role: MembershipRole,
        event: &AuditEvent,
    ) -> Result<(), ClinicOperationError> {
        let change = toasty::sql::statement(
            "insert into administration.membership (id, organization_id, user_id, role, status) \
             values ($1, $2, $3, $4, 'INVITED') \
             on conflict (organization_id, user_id, role) do nothing",
        )
        .bind(Uuid::now_v7())
        .bind(*id)
        .bind(*user_id)
        .bind(role.code().to_string());
        self.apply(change, event).await
    }

    async fn transfer_ownership(
        &self,
        id: &Uuid,
        current_owner: &Uuid,
        new_owner: &Uuid,
        event: &AuditEvent,
    ) -> Result<(), ClinicOperationError> {
        let failed = || db_error("Error al cambiar el dueño de la clínica".to_string());
        let mut db = self.db.clone();
        let mut transaction = db.transaction().await.map_err(failed())?;
        let updated = toasty::sql::statement(
            "update administration.organization set owner_user_id = $3, updated_at = now() \
             where id = $1 and owner_user_id = $2",
        )
        .bind(*id)
        .bind(*current_owner)
        .bind(*new_owner)
        .exec(&mut transaction)
        .await
        .map_err(failed())?;
        if updated != 1 {
            return Err(ClinicOperationError::Conflict);
        }
        toasty::sql::statement(
            "insert into administration.membership (id, organization_id, user_id, role, status) \
             values ($1, $2, $3, 'OWNER', 'ACTIVE') \
             on conflict (organization_id, user_id, role) \
             do update set status = 'ACTIVE', updated_at = now()",
        )
        .bind(Uuid::now_v7())
        .bind(*id)
        .bind(*new_owner)
        .exec(&mut transaction)
        .await
        .map_err(failed())?;
        toasty::sql::statement(
            "update administration.membership set status = 'SUSPENDED', updated_at = now() \
             where organization_id = $1 and user_id = $2 and role = 'OWNER'",
        )
        .bind(*id)
        .bind(*current_owner)
        .exec(&mut transaction)
        .await
        .map_err(failed())?;
        // La red sigue al dueño solo si no le queda otra clínica y el nuevo no tiene la suya.
        toasty::sql::statement(
            "update administration.clinical_network n set owner_user_id = $3 \
             from administration.organization c \
             where c.id = $1 and n.id = c.network_id and n.owner_user_id = $2 \
               and not exists (select 1 from administration.organization o \
                               where o.network_id = n.id and o.owner_user_id = $2) \
               and not exists (select 1 from administration.clinical_network x \
                               where x.owner_user_id = $3)",
        )
        .bind(*id)
        .bind(*current_owner)
        .bind(*new_owner)
        .exec(&mut transaction)
        .await
        .map_err(failed())?;
        toasty::sql::statement(
            "insert into identity.person_link (user_id, target_type, target_id) \
             values ($2, 'ORGANIZATION', $1) on conflict do nothing",
        )
        .bind(*id)
        .bind(*new_owner)
        .exec(&mut transaction)
        .await
        .map_err(failed())?;
        record_audit(&mut transaction, event).await?;
        transaction.commit().await.map_err(failed())?;
        Ok(())
    }

    async fn rename(
        &self,
        id: &Uuid,
        current_subdomain: &str,
        name: &str,
        subdomain: &str,
        event: &AuditEvent,
    ) -> Result<(), ClinicOperationError> {
        let change = toasty::sql::statement(
            "update administration.organization \
             set name = $3, trade_name = case when trade_name is null then null else $3 end, \
                 subdomain = $4, updated_at = now() \
             where id = $1 and subdomain = $2",
        )
        .bind(*id)
        .bind(current_subdomain.to_string())
        .bind(name.to_string())
        .bind(subdomain.to_string());
        self.apply(change, event).await
    }
}
