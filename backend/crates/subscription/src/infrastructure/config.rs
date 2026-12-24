//! Conexión y repositorios del contexto de suscripciones.

use crate::application::subscription_usecase::SubscriptionUseCases;
use crate::domain::error::SubscriptionError;
use crate::domain::repository::{
    NoticeRepository, PaymentProofRepository, PaymentRepository, PlanRequestRepository,
    SubscriptionRepository,
};
use crate::infrastructure::db_error;
use crate::infrastructure::notice_repository_impl::NoticeRepositoryImpl;
use crate::infrastructure::payment_repository_impl::PaymentRepositoryImpl;
use crate::infrastructure::plan_request_repository_impl::PlanRequestRepositoryImpl;
use crate::infrastructure::proof_repository_impl::PaymentProofRepositoryImpl;
use crate::infrastructure::subscription_repository_impl::SubscriptionRepositoryImpl;
use std::sync::Arc;

/// Repositorios de la suscripción sobre Postgres.
#[derive(Clone)]
pub struct Repositories {
    pub subscriptions: Arc<dyn SubscriptionRepository>,
    pub payments: Arc<dyn PaymentRepository>,
    pub proofs: Arc<dyn PaymentProofRepository>,
    pub plan_requests: Arc<dyn PlanRequestRepository>,
}

/// Abre su propia conexión: la suscripción no comparte pool con otros contextos.
pub async fn repositories(database_url: &str) -> Result<Repositories, SubscriptionError> {
    let db = toasty::Db::builder()
        .models(toasty::models!())
        .connect(database_url)
        .await
        .map_err(db_error("Error en la conexión de la suscripción a la base"))?;
    Ok(Repositories {
        subscriptions: Arc::new(SubscriptionRepositoryImpl { db: db.clone() }),
        payments: Arc::new(PaymentRepositoryImpl { db: db.clone() }),
        proofs: Arc::new(PaymentProofRepositoryImpl { db: db.clone() }),
        plan_requests: Arc::new(PlanRequestRepositoryImpl { db }),
    })
}

/// Casos de uso de la suscripción sobre Postgres.
pub async fn use_cases(database_url: &str) -> Result<SubscriptionUseCases, SubscriptionError> {
    let Repositories {
        subscriptions,
        payments,
        proofs,
        plan_requests,
    } = repositories(database_url).await?;
    Ok(SubscriptionUseCases {
        subscriptions,
        payments,
        proofs,
        plan_requests,
    })
}

/// Repositorio de avisos, con su propia conexión.
pub async fn notice_repository(
    database_url: &str,
) -> Result<Arc<dyn NoticeRepository>, SubscriptionError> {
    let db = toasty::Db::builder()
        .models(toasty::models!())
        .connect(database_url)
        .await
        .map_err(db_error("Error en la conexión de los avisos a la base"))?;
    Ok(Arc::new(NoticeRepositoryImpl { db }))
}
