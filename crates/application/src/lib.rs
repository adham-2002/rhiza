#[cfg(feature = "writes")]
pub mod appearance;
#[cfg(feature = "writes")]
pub mod batch;
#[cfg(feature = "writes")]
pub mod clone;
#[cfg(feature = "writes")]
pub mod dashboard;
pub mod discovery;
#[cfg(feature = "writes")]
pub mod github_public;
pub mod health;
#[cfg(feature = "writes")]
pub mod launcher;
#[cfg(feature = "writes")]
pub mod provider_identity;
#[cfg(feature = "writes")]
pub mod publish;
pub mod readonly;
pub mod report;
pub mod scheduler;
#[cfg(feature = "writes")]
pub mod search;
#[cfg(feature = "writes")]
pub mod writes;

#[cfg(feature = "writes")]
pub use appearance::BackgroundImageData;
#[cfg(feature = "writes")]
pub use dashboard::{LocalInventoryService, SyncItemProgress};
pub use discovery::{
    DiscoveryServiceError, detach_root, register_root_checked, scan_and_persist_root,
};
pub use health::collect_health;
pub use scheduler::{
    DEFAULT_ACTION_SLOTS, DEFAULT_CLONE_SLOTS, DEFAULT_SCAN_SLOTS, GenerationGuard, JobEvent,
    JobEventKind, OperationScheduler, new_shared_scheduler,
};
