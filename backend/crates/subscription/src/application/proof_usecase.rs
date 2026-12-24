//! Comprobantes: la clínica los sube y el operador los verifica.

use crate::application::subscription_usecase::{SubscriptionUseCases, operation};
use crate::domain::calendar::Instant;
use crate::domain::error::SubscriptionError;
use crate::domain::payment::{Payment, PaymentMethod};
use crate::domain::proof::{MAX_PENDING_PROOFS, PaymentProof, ProofStatus, content_type};
use app_core::domain::audit::{AuditActor, AuditEvent};
use uuid::Uuid;

impl SubscriptionUseCases {
    /// Comprobantes de la red, del más reciente al más antiguo.
    pub async fn proofs(&self, network_id: &Uuid) -> Result<Vec<PaymentProof>, SubscriptionError> {
        self.proofs.list(network_id).await
    }

    /// Redes con algún comprobante por revisar.
    pub async fn networks_with_pending_proofs(
        &self,
        network_ids: &[Uuid],
    ) -> Result<Vec<Uuid>, SubscriptionError> {
        self.proofs.pending_networks(network_ids).await
    }

    pub async fn upload_proof(
        &self,
        owner: Uuid,
        network_id: Uuid,
        file_name: &str,
        content: &[u8],
        now: Instant,
    ) -> Result<(), SubscriptionError> {
        let content_type = content_type(content)?;
        let pending = self
            .proofs
            .list(&network_id)
            .await?
            .iter()
            .filter(|proof| proof.status == ProofStatus::Pending)
            .count();
        if pending >= MAX_PENDING_PROOFS {
            return Err(SubscriptionError::TooManyProofs);
        }
        let proof = PaymentProof {
            id: Uuid::now_v7(),
            network_id,
            file_name: file_name.trim().chars().take(120).collect(),
            content_type: content_type.to_string(),
            status: ProofStatus::Pending,
            reject_reason: None,
            created_at: now,
        };
        let mut event = AuditEvent::new(AuditActor::Owner(owner), operation::PROOF_UPLOADED)
            .with_after("proof_id", proof.id.to_string());
        event.network_id = Some(network_id);
        self.proofs.insert(&proof, content, &owner, &event).await
    }

    /// El comprobante y su archivo, solo si es de esa red.
    pub async fn proof_file(
        &self,
        network_id: &Uuid,
        proof_id: &Uuid,
    ) -> Result<(PaymentProof, Vec<u8>), SubscriptionError> {
        let proof = self.proof(network_id, proof_id).await?;
        let content = self.proofs.content(proof_id).await?;
        Ok((proof, content))
    }

    /// Aprueba el comprobante y marca pagado el mes siguiente, todo junto.
    pub async fn approve_proof(
        &self,
        operator_id: Uuid,
        network_id: Uuid,
        proof_id: &Uuid,
        amount_cents: i64,
        method: PaymentMethod,
        now: Instant,
    ) -> Result<(), SubscriptionError> {
        self.pending_proof(&network_id, proof_id).await?;
        let new = self
            .next_month_payment(
                operator_id,
                network_id,
                amount_cents,
                method,
                format!("COMPROBANTE-{}", proof_id.simple()),
                now,
            )
            .await?;
        let payment = Payment::register(new)?;
        let event = self.registration_event(&payment, now).await?;
        self.proofs.approve(proof_id, &payment, &event).await
    }

    pub async fn reject_proof(
        &self,
        operator_id: Uuid,
        network_id: Uuid,
        proof_id: &Uuid,
        reason: &str,
        now: Instant,
    ) -> Result<(), SubscriptionError> {
        let reason = reason.trim();
        if reason.is_empty() {
            return Err(SubscriptionError::EmptyReason);
        }
        self.pending_proof(&network_id, proof_id).await?;
        let mut event =
            AuditEvent::new(AuditActor::Operator(operator_id), operation::PROOF_REJECTED)
                .with_after("proof_id", proof_id.to_string());
        event.network_id = Some(network_id);
        event.reason = Some(reason.to_string());
        self.proofs
            .reject(proof_id, &operator_id, reason, now, &event)
            .await
    }

    async fn proof(
        &self,
        network_id: &Uuid,
        proof_id: &Uuid,
    ) -> Result<PaymentProof, SubscriptionError> {
        self.proofs
            .list(network_id)
            .await?
            .into_iter()
            .find(|proof| proof.id == *proof_id)
            .ok_or(SubscriptionError::ProofNotFound)
    }

    async fn pending_proof(
        &self,
        network_id: &Uuid,
        proof_id: &Uuid,
    ) -> Result<PaymentProof, SubscriptionError> {
        let proof = self.proof(network_id, proof_id).await?;
        if proof.status == ProofStatus::Pending {
            Ok(proof)
        } else {
            Err(SubscriptionError::ProofAlreadyReviewed)
        }
    }
}
