//! Opt-in, single-class source evidence. Only the verified provider is on
//! Java's class path. No input archive or archive entry name is passed to
//! the process and it receives no output directory.
mod java_file;
pub use java_file::JavaFile;
pub use java_file::MethodToken;
mod process;
mod provider;
mod source;
pub use provider::Provider;
use sha2::Digest;
use sha2::Sha256;
pub use source::ClassInput;
pub use source::SourcePair;
pub use source::SourceRecord;
pub use source::VineflowerProvenance;

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
