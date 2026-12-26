//! The caravan's files: the settings it reads and the journal and the state it writes.
//!
//! `docs/architecture.md` says what lies under the data folder.

pub mod atomic;
pub mod credential_vault;
pub mod followed;
pub mod journal;
pub mod one_look;
pub mod reading;
pub mod settings;
pub mod unreadable;

pub use atomic::AtomicFile;
pub use credential_vault::{AuthField, CredentialVault, Obstacle, TokenRequest, VaultError};
pub use followed::{FollowedFile, Look};
pub use journal::Journal;
pub use reading::{Reading, Unread};
pub use settings::{Documents, Settings, SettingsFiles, SettingsSources};
pub use unreadable::Unreadable;
