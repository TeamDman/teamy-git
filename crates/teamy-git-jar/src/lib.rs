//! Read-only comparison of local JARs and JVM class files.
//! Archive entries are treated as data and are never loaded by a JVM.
#![forbid(unsafe_code)]

mod archive;
mod class_change;
mod class_document;
mod class_file;
mod class_reader;
mod comparison;
mod constant_pool;
mod constant_text;
mod descriptor;
#[cfg(any(test, feature = "fixtures"))]
pub mod fixtures;
mod instructions;
mod jar_change;
mod layout;
mod line_proof;
mod listing;
mod method_code;
mod method_labels;
mod opcodes;
mod pool_indices;
#[cfg(test)]
mod pool_indices_tests;
mod references;
pub use archive::ArchiveInfo;
pub use archive::MAX_JAR_BYTES;
pub use archive::hash_archive;
pub use archive::read_jar;
pub use class_change::CatchChange;
pub use class_change::ClassEvidence;
pub use class_change::ClassInfo;
pub use class_change::CodeChanges;
pub use class_change::MethodEvidence;
pub use class_change::MethodKind;
pub use class_change::class_evidence;
pub use comparison::EntryChange;
pub use comparison::JarInventory;
pub use comparison::compare_jars;
pub use descriptor::readable_descriptor;
pub use descriptor::readable_descriptors;
pub use jar_change::JarChange;
pub use jar_change::JarCounts;
pub use jar_change::JarKind;
pub use layout::MAX_ENTRY as MAX_ENTRY_BYTES;
pub use pool_indices::PoolIndexChanges;

#[cfg(test)]
mod class_tests;

pub use class_document::ClassComparison;
pub use class_document::ClassDocument;
pub use class_document::bytecode_diff;
pub use class_document::raw_class_diff;
