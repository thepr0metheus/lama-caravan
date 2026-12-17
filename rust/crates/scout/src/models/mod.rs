//! The model cache on this machine: files downloaded from the controller, verified, and purged.

mod cache_move;
pub mod cache_off;
mod choice;
mod cleanup;
mod comparison;
mod copy;
pub mod engine_data;
pub mod fetcher;
pub mod files;
mod folder;
pub mod folders;
mod foreign;
mod held;
mod inventory;
pub mod keeper;
pub mod library_look;
mod manifest;
pub mod pace;
mod preview;
mod protection;
mod recovery;
pub mod relocate;
mod rename;
mod reservations;
mod room;
mod shared;
pub mod shelf;
pub mod space;
#[cfg(test)]
mod tests;
pub mod uses;
pub mod view;
mod work;
mod written;

pub use cache_off::CacheOff;
pub use engine_data::EngineData;
pub use fetcher::{Fetch, ModelFetcher, Progress, RoomMaker};
pub use files::{DownloadedFiles, Resolved, SplitGguf, Walk};
pub use folders::Folders;
pub use keeper::{CacheKeeper, CellsInUse};
pub use library_look::{LibraryLook, LibraryPlace};
pub use pace::CopyPace;
pub use shelf::{Shelf, ShelfParts};
pub use space::{Space, SpaceUnder, SystemDisks};
