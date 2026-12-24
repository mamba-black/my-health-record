//! Comprobante de pago que sube la clínica. El operador lo aprueba o lo rechaza.

use crate::domain::calendar::Instant;
use crate::domain::error::SubscriptionError;
use uuid::Uuid;

/// Tamaño máximo del archivo: cabe en un mensaje gRPC.
pub const MAX_PROOF_BYTES: usize = 3 * 1024 * 1024;
/// Comprobantes sin revisar que puede tener una red.
pub const MAX_PENDING_PROOFS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProofStatus {
    Pending,
    Approved,
    Rejected,
}

impl ProofStatus {
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "PENDING" => Some(ProofStatus::Pending),
            "APPROVED" => Some(ProofStatus::Approved),
            "REJECTED" => Some(ProofStatus::Rejected),
            _ => None,
        }
    }
}

/// Comprobante, sin su contenido.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaymentProof {
    pub id: Uuid,
    pub network_id: Uuid,
    pub file_name: String,
    pub content_type: String,
    pub status: ProofStatus,
    pub reject_reason: Option<String>,
    pub created_at: Instant,
}

/// Tipo del archivo según sus primeros bytes, nunca según lo que diga el cliente.
pub fn content_type(content: &[u8]) -> Result<&'static str, SubscriptionError> {
    if content.len() > MAX_PROOF_BYTES {
        return Err(SubscriptionError::InvalidProof);
    }
    if content.starts_with(b"%PDF-") {
        Ok("application/pdf")
    } else if content.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok("image/png")
    } else if content.starts_with(b"\xff\xd8\xff") {
        Ok("image/jpeg")
    } else {
        Err(SubscriptionError::InvalidProof)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case::pdf(b"%PDF-1.7", Some("application/pdf"))]
    #[case::png(b"\x89PNG\r\n\x1a\nx", Some("image/png"))]
    #[case::jpeg(b"\xff\xd8\xff\xe0", Some("image/jpeg"))]
    #[case::html(b"<html>", None)]
    #[case::vacio(b"", None)]
    fn solo_acepta_pdf_y_fotos(#[case] content: &[u8], #[case] expected: Option<&str>) {
        assert_eq!(content_type(content).ok(), expected);
    }
}
