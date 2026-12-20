use gix::Repository;
use gix::bstr::ByteSlice;
use gix::open::Options;
use std::env;
use std::fmt;
use std::path::Path;
use std::time::SystemTime;
use std::time::UNIX_EPOCH;

fn main() {
    add_build_script_inputs();
    add_exe_resources();
    delay_native_renderer();
    add_git_metadata();
    add_build_timestamp();
}

/// Cargo consumes these stdout instructions before the runtime logger exists.
#[expect(
    clippy::disallowed_macros,
    reason = "Build-script stdout is Cargo's instruction protocol, not runtime logging"
)]
fn cargo_instruction(instruction: fmt::Arguments<'_>) {
    println!("cargo:{instruction}");
}

/// Re-run the build script when normal binary inputs change so embedded build metadata stays fresh.
fn add_build_script_inputs() {
    cargo_instruction(format_args!("rerun-if-changed=build.rs"));
    cargo_instruction(format_args!("rerun-if-changed=Cargo.toml"));
    cargo_instruction(format_args!("rerun-if-changed=src"));
    if Path::new("crates").is_dir() {
        cargo_instruction(format_args!("rerun-if-changed=crates"));
    }
}

/// glutin imports WGL even when the executable only runs a CLI command.
/// Keep OpenGL out of CLI and CPU-only processes, including their teardown.
/// The native launcher loads the system library before the first WGL call.
fn delay_native_renderer() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc")
    {
        cargo_instruction(format_args!(
            "rustc-link-arg-bin=teamy-git=/DELAYLOAD:OPENGL32.dll"
        ));
        cargo_instruction(format_args!("rustc-link-arg-bin=teamy-git=delayimp.lib"));
    }
}

/// Embeds the Windows manifest and icon into binaries, examples, and tests.
fn add_exe_resources() {
    for path in [
        "resources",
        "resources/app.rc",
        "resources/app.manifest",
        "resources/main.ico",
    ] {
        cargo_instruction(format_args!("rerun-if-changed={path}"));
    }

    embed_resource::compile_for_everything("resources/app.rc", embed_resource::NONE)
        .manifest_required()
        .expect("failed to embed resources");
}

/// Use the package's own checkout, even when Cargo runs in a larger workspace.
/// An exported source tree may legitimately have no Git metadata.
fn add_git_metadata() {
    let options = Options::isolated()
        .filter_config_section(|_| false)
        .config_overrides([
            "core.useReplaceRefs=false",
            "gitoxide.objects.noReplace=true",
        ]);
    let repo = gix::open_opts(env!("CARGO_MANIFEST_DIR"), options).ok();
    if let Some(repo) = &repo {
        watch_repository(repo);
    }

    let repo = repo.as_ref();
    let rev = repo
        .and_then(|repo| repo.head_id().ok())
        .map_or_else(|| "unknown".to_owned(), |id| id.shorten_or_id().to_string());
    let branch = repo
        .and_then(branch_or_tag)
        .unwrap_or_else(|| "detached".to_owned());
    let repository = repo
        .and_then(origin)
        .or_else(|| env::var("CARGO_PKG_REPOSITORY").ok())
        .unwrap_or_else(|| "unknown".to_owned());
    let dirty = match repo.and_then(|repo| repo.is_dirty().ok()) {
        Some(false) => "clean",
        Some(true) => "dirty",
        None => "unknown",
    };

    cargo_instruction(format_args!("rustc-env=GIT_REVISION={rev}"));
    cargo_instruction(format_args!("rustc-env=GIT_BRANCH={branch}"));
    cargo_instruction(format_args!("rustc-env=GIT_REPOSITORY_URL={repository}"));
    cargo_instruction(format_args!("rustc-env=GIT_WORKTREE_STATUS={dirty}"));
}

fn branch_or_tag(repo: &Repository) -> Option<String> {
    if let Some(name) = repo.head_name().ok()? {
        return Some(name.shorten().to_string());
    }
    let head = repo.head_id().ok()?;
    let refs = repo.references().ok()?;
    refs.tags().ok()?.flatten().find_map(|reference| {
        let tag = reference.name().shorten().to_string();
        (reference.into_fully_peeled_id().ok()? == head).then_some(tag)
    })
}

fn origin(repo: &Repository) -> Option<String> {
    let config = repo.config_snapshot();
    let url = config.plumbing().string("remote.origin.url")?;
    let url = url.to_str().ok()?.trim();
    // Do not embed credentials, query parameters or extra Cargo instructions.
    if url.is_empty()
        || url.contains(['?', '#', '\n', '\r'])
        || url.strip_prefix("git@").unwrap_or(url).contains('@')
    {
        return None;
    }
    Some(url.to_owned())
}

fn watch_repository(repo: &Repository) {
    let watch = |path: &Path| {
        // A missing path would trigger a new build every time.
        if path.exists() {
            cargo_instruction(format_args!("rerun-if-changed={}", path.display()));
        }
    };
    for file in ["HEAD", "index", "config.worktree"] {
        watch(&repo.git_dir().join(file));
    }
    for file in ["config", "packed-refs"] {
        watch(&repo.common_dir().join(file));
    }
    if let Ok(Some(name)) = repo.head_name() {
        let path = repo.common_dir().join(name.to_string());
        if path.is_file() {
            watch(&path);
        } else if let Some(parent) = path.parent() {
            // A packed branch becomes a loose ref after the next commit.
            watch(parent);
        }
    } else {
        watch(&repo.common_dir().join("refs/tags"));
    }
}

/// Capture build time as a UTC instant so the runtime can render it in the user's local timezone.
fn add_build_timestamp() {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system clock should be after Unix epoch")
        .as_secs();

    cargo_instruction(format_args!("rustc-env=BUILD_TIMESTAMP_UNIX={timestamp}"));
}
