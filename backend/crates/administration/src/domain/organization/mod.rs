// Módulo del agregado con el mismo nombre que su carpeta: el archivo de entidad vive dentro de `domain/<agregado>/`.
pub mod clinic_operation_repository;
#[allow(clippy::module_inception)]
pub mod organization;
pub mod organization_repository;

pub use organization::*;
