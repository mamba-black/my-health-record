//! Conexión y repositorios del contexto de suscripciones.

use crate::application::subscription_usecase::SubscriptionUseCases;
use crate::domain::error::SubscriptionError;
use crate::domain::repository::{PaymentRepository, SubscriptionRepository};
use crate::infrastructure::db_error;
use crate::infrastructure::payment_repository_impl::PaymentRepositoryImpl;
use crate::infrastructure::subscription_repository_impl::SubscriptionRepositoryImpl;
use std::sync::Arc;

/// Repositorios de la suscripción sobre Postgres.
#[derive(Clone)]
pub struct Repositories {
    pub subscriptions: Arc<dyn SubscriptionRepository>,
    pub payments: Arc<dyn PaymentRepository>,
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
        payments: Arc::new(PaymentRepositoryImpl { db }),
    })
}

/// Casos de uso de la suscripción sobre Postgres.
pub async fn use_cases(database_url: &str) -> Result<SubscriptionUseCases, SubscriptionError> {
    let Repositories {
        subscriptions,
        payments,
    } = repositories(database_url).await?;
    Ok(SubscriptionUseCases {
        subscriptions,
        payments,
    })
}
