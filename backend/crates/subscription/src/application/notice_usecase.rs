//! Envío de los avisos de vencimiento. Cada uno sale una sola vez por vencimiento.

use crate::application::subscription_usecase::SubscriptionUseCases;
use crate::domain::calendar::{Instant, lima_date};
use crate::domain::error::SubscriptionError;
use crate::domain::notice::NoticeKind;
use crate::domain::plan::Plan;
use crate::domain::repository::NoticeRepository;
use async_trait::async_trait;
use std::sync::Arc;
use tracing::warn;
use uuid::Uuid;

/// Correo a una cuenta. Lo implementa `bin/clickcare`.
#[async_trait]
pub trait NoticeMailer: Send + Sync {
    async fn send(&self, user_id: &Uuid, subject: &str, body: String) -> Result<(), String>;
}

pub struct NoticeUseCases {
    pub subscriptions: Arc<SubscriptionUseCases>,
    pub notices: Arc<dyn NoticeRepository>,
    pub mailer: Arc<dyn NoticeMailer>,
}

impl NoticeUseCases {
    /// Envía lo que corresponda hoy. Lo que falle se reintenta en la siguiente pasada.
    pub async fn send_due(&self, now: Instant) -> Result<u32, SubscriptionError> {
        let owners = self.notices.paid_network_owners().await?;
        let networks: Vec<Uuid> = owners.iter().map(|(network, _)| *network).collect();
        let overviews = self.subscriptions.overviews(&networks, now).await?;
        let mut sent = 0;
        for (network_id, owner_id) in owners {
            let Some(overview) = overviews.get(&network_id) else {
                continue;
            };
            let Some(covered) = overview.covered_through else {
                continue;
            };
            if overview.subscription.plan == Plan::Free {
                continue;
            }
            let Some(kind) = NoticeKind::due(covered, lima_date(now)) else {
                continue;
            };
            if !self.notices.pending(&network_id, covered, kind).await? {
                continue;
            }
            let (subject, body) = kind.message(covered);
            match self.mailer.send(&owner_id, subject, body).await {
                Ok(()) => {
                    self.notices.mark_sent(&network_id, covered, kind).await?;
                    sent += 1;
                }
                Err(error) => warn!("No se envió el aviso a la red {network_id}: {error}"),
            }
        }
        Ok(sent)
    }
}
