use super::*;
use std::ffi::OsStr;
use teamy_cancellation::CancellationToken;
use teamy_git_jar::fixtures::counter;
use tempfile::TempDir;

fn fake(dir: &Path) -> Provider {
    Provider::new(
        dir.join(format!("java{EXE_SUFFIX}")),
        dir.join("configured.jar"),
    )
    .unwrap()
}

#[test]
fn provider_must_be_verified_before_running_java() -> Result<()> {
    let dir = TempDir::new()?;
    let config = fake(dir.path());
    File::create(&config.tool)?.set_len(TOOL_BYTES)?;
    let bytes = counter(false);
    let input = ClassInput {
        name: "demo/Counter",
        bytes: &bytes,
    };
    let err = CancellationToken::new()
        .with_scope(|scope| config.decompile(dir.path(), Some(input), None, &scope))
        .unwrap_err();
    assert!(err.to_string().contains("checksum"), "{err}");
    assert_eq!(fs::read_dir(dir.path())?.count(), 1);
    let _ = Provider::new("java".into(), config.tool).unwrap_err();
    Ok(())
}

#[test]
fn provider_never_uses_the_reviewed_file_as_a_class_path_or_argument() -> Result<()> {
    let dir = TempDir::new()?;
    let command = fake(dir.path()).command(dir.path());
    let args: Vec<_> = command.get_args().collect();
    let cp = args.iter().position(|s| *s == OsStr::new("-cp")).unwrap();
    assert_eq!(args[cp + 1], "provider.jar");
    assert_eq!(args.last().unwrap(), &OsStr::new("input.class"));
    assert!(
        args.iter()
            .all(|arg| !arg.to_string_lossy().contains("configured.jar"))
    );
    assert!(args.contains(&OsStr::new("-Xmx192m")));
    assert!(args.contains(&OsStr::new("--thread-count=1")));
    Ok(())
}

#[test]
fn source_response_checks_identity_and_completeness() -> Result<()> {
    let bytes = counter(false);
    let input = ClassInput {
        name: "demo/Counter",
        bytes: &bytes,
    };
    for invalid in [
        "error: no sources given\n",
        "==== Wrong.java ====\nclass C {}",
        "==== Counter.java ====\nnull\n",
        "==== Counter.java ====\nclass C {}\n==== second.java ====\n",
        "==== Counter.java ====\n   // $VF: Couldn't be decompiled\n",
    ] {
        let _ = input.decode(invalid.as_bytes()).unwrap_err();
    }
    let (body, rec) = input.decode(b"==== Counter.java ====\r\nclass Counter {}\r\n\r\n/*\r\nTokens:\r\n(1:7, 1:14) class [declaration] demo/Counter\r\n*/\r\n")?;
    assert_eq!(body.text, "class Counter {}\n");
    assert_eq!(rec.java_bytes, body.text.len());
    assert_eq!(rec.class_sha256, digest(&bytes));
    let oversized = vec![0; 1024 * 1024 + 1];
    let _ = ClassInput {
        name: "demo/Counter",
        bytes: &oversized,
    }
    .validate()
    .unwrap_err();
    Ok(())
}

#[test]
#[ignore = "requires explicitly configured local Vineflower 1.12.0 and Java 17+"]
fn configured_provider_processes_a_single_changed_class_on_each_side() -> Result<()> {
    let dir = TempDir::new()?;
    let provider = Provider::from_env()?;
    let a = counter(false);
    let b = counter(true);
    let evidence = CancellationToken::new().with_scope(|scope| {
        provider.decompile(
            dir.path(),
            Some(ClassInput {
                name: "demo/Counter",
                bytes: &a,
            }),
            Some(ClassInput {
                name: "demo/Counter",
                bytes: &b,
            }),
            &scope,
        )
    })?;
    assert!(evidence.base.as_ref().unwrap().text.contains("+ 1;"));
    assert!(evidence.head.as_ref().unwrap().text.contains("+ 2;"));
    let methods = &evidence.head.as_ref().unwrap().methods;
    assert_eq!(methods.len(), 2);
    assert_eq!(methods[0].name, "value");
    assert_eq!(methods[0].descriptor, "(I)I");
    assert_eq!(
        (methods[0].line, methods[0].column, methods[0].end_column),
        (4, 22, 27)
    );
    assert_eq!(methods[1].descriptor, "()I");
    assert_eq!(evidence.provenance.base.unwrap().class_sha256, digest(&a));
    assert_eq!(evidence.provenance.head.unwrap().class_sha256, digest(&b));
    assert_eq!(fs::read_dir(dir.path())?.count(), 0);
    Ok(())
}

#[test]
fn isolated_enum_switch_diagnostic_is_retained_while_other_errors_still_fail() -> Result<()> {
    let bytes = counter(false);
    let input = ClassInput {
        name: "demo/Counter",
        bytes: &bytes,
    };
    let msg = "ERROR: Unable to simplify switch on enum: missing helper";
    let output = "==== Counter.java ====\nclass Counter {}\n\n/*\nTokens:\n(1:7, 1:14) class [declaration] demo/Counter\n*/\n";
    let (java, record) = input.decode(format!("{msg}\r\n{msg}\r\n{output}").as_bytes())?;
    assert_eq!(record.diagnostics, [msg]);
    assert_eq!(java.text, "class Counter {}\n");
    let _ = input
        .decode(format!("ERROR: unresolved failure\n{output}").as_bytes())
        .unwrap_err();
    Ok(())
}
