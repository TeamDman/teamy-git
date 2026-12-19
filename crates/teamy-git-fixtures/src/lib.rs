//! Test helpers confined to fresh, disposable repositories.
//! Worktrees are small UTF-8 paths with regular files. Preserve every byte
//! including newlines, and never consult user configuration, hooks or filters.
use gix::Id;
use gix::ObjectId;
use gix::Repository;
use gix::ThreadSafeRepository;
use gix::actor::SignatureRef;
use gix::create;
use gix::hash::Kind;
use gix::index::write;
use gix::object::tree::Editor;
use gix::objs;
use gix::objs::tree::EntryKind;
use gix::open;
use gix::progress::Discard;
use gix::refs::transaction::PreviousValue;
use gix::worktree::add::Head;
use std::collections::BTreeMap;
use std::fs;
use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

fn options() -> open::Options {
    open::Options::isolated().config_overrides([
        "init.defaultBranch=main",
        "core.autocrlf=false",
        "user.name=Fixture",
        "user.email=test@example.invalid",
    ])
}

fn repository(root: &Path) -> Repository {
    ThreadSafeRepository::open_opts(root, options())
        .unwrap()
        .into()
}

fn actor() -> SignatureRef<'static> {
    SignatureRef {
        name: "Fixture".into(),
        email: "test@example.invalid".into(),
        time: "1577836800 +0000",
    }
}

/// Create an isolated repository on the main branch.
pub fn init(root: &Path) {
    init_with_hash(root, Kind::Sha1);
}

/// # Panics
/// The fixture directory must support fresh repository creation.
pub fn init_with_hash(root: &Path, hash: Kind) {
    ThreadSafeRepository::init_opts(
        root,
        create::Kind::WithWorktree,
        create::Options {
            object_hash: Some(hash),
            ..create::Options::default()
        },
        options(),
    )
    .unwrap();
}

fn add_files(root: &Path, dir: &Path, repo: &Repository, tree: &mut Editor<'_>) {
    for entry in fs::read_dir(dir).unwrap() {
        let entry = entry.unwrap();
        let path = entry.path();
        let kind = entry.file_type().unwrap();
        if entry.file_name() == ".git" {
            continue;
        }
        if kind.is_dir() {
            add_files(root, &path, repo, tree);
        } else {
            assert!(kind.is_file(), "unexpected fixture file type");
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            let blob = repo.write_blob(fs::read(&path).unwrap()).unwrap();
            tree.upsert(name.as_str(), EntryKind::Blob, blob).unwrap();
        }
    }
}

#[expect(
    clippy::default_trait_access,
    reason = "gix does not publicly export SharedPermissions on its stable API"
)]
fn write_index(repo: &Repository, tree: &ObjectId) {
    repo.index_from_tree(tree)
        .unwrap()
        .write(write::Options::default(), Default::default())
        .unwrap();
}

/// Commit the exact worktree contents, including an empty base if needed.
///
/// # Panics
/// Requires a fresh fixture repository containing only regular files.
#[must_use]
pub fn commit(root: &Path) -> String {
    let repo = repository(root);
    let mut tree = repo.empty_tree().edit().unwrap();
    add_files(root, root, &repo, &mut tree);
    let tree = tree.write().unwrap().detach();
    write_index(&repo, &tree);
    let parents = repo.head().unwrap().id().map(Id::detach);
    repo.commit_as(actor(), actor(), "HEAD", "fixture\n", tree, parents)
        .unwrap()
        .to_string()
}

/// Stage one change in an otherwise clean index.
///
/// # Panics
/// Requires a committed fixture and a readable file.
pub fn stage(root: &Path, path: &str) {
    let repo = repository(root);
    let mut tree = repo.head_tree().unwrap().edit().unwrap();
    let blob = repo.write_blob(fs::read(root.join(path)).unwrap()).unwrap();
    tree.upsert(path, EntryKind::Blob, blob).unwrap();
    write_index(&repo, &tree.write().unwrap().detach());
}

/// # Panics
/// Requires an existing revision or path.
#[must_use]
pub fn resolve(root: &Path, rev: &str) -> String {
    repository(root).rev_parse_single(rev).unwrap().to_string()
}

/// # Panics
/// Requires a new tag name in a repository with a commit.
pub fn annotated_tag(root: &Path, name: &str) {
    let repo = repository(root);
    repo.tag(
        name,
        repo.head_id().unwrap(),
        objs::Kind::Commit,
        Some(actor()),
        "start\n",
        PreviousValue::MustNotExist,
    )
    .unwrap();
}

/// # Panics
/// Requires a new reference and a resolvable revision.
pub fn reference(root: &Path, name: &str, target: &str) {
    let repo = repository(root);
    let id = repo.rev_parse_single(target).unwrap().detach();
    repo.reference(name, id, PreviousValue::MustNotExist, "fixture")
        .unwrap();
}

/// # Panics
/// Requires a writable fixture config.
pub fn append_config(root: &Path, text: &str) {
    let mut file = OpenOptions::new()
        .append(true)
        .open(root.join(".git/config"))
        .unwrap();
    writeln!(file, "\n{text}").unwrap();
}

/// # Panics
/// Requires a committed fixture and a new destination.
pub fn detached_worktree(root: &Path, destination: &Path) {
    let repo = repository(root);
    let head = Head::Detached(repo.head_id().unwrap().detach());
    repo.add_worktree(destination, head, Discard, &AtomicBool::new(false))
        .unwrap();
}

/// Capture every byte including metadata, to check read-only behavior.
///
/// # Panics
/// Requires readable fixture files.
#[must_use]
pub fn snapshot(dir: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut files = BTreeMap::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(snapshot(&path));
        } else {
            files.insert(path.clone(), fs::read(path).unwrap());
        }
    }
    files
}
