//! Transactional normalized ProLab migration; public API preserved.
mod model;
mod validation;
mod clients;
mod engine;
mod production;
mod finance;
mod inventory;
mod agenda;
pub use model::{Dataset,Report};
pub use engine::{preview_dataset,import_dataset};
pub use finance::reconciliation;
#[cfg(test)]
mod tests;
