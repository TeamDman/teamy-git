//! Read-only comparison of local JARs and JVM class files.
//! Archive entries are treated as data and are never loaded by a JVM.
#![forbid(unsafe_code)]

mod archive;
mod comparison;
mod layout;
pub use archive::ArchiveInfo;
pub use archive::MAX_JAR_BYTES;
pub use archive::read_jar;
pub use comparison::EntryChange;
pub use comparison::JarInventory;
pub use comparison::compare_jars;
