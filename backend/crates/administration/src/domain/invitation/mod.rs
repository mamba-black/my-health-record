// Módulo del agregado con el mismo nombre que su carpeta, como los demás.
#[allow(clippy::module_inception)]
pub mod invitation;
pub mod invitation_repository;

pub use invitation::*;
