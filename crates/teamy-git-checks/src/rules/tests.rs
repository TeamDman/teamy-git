use super::*;

#[test]
fn remove_division_guard_but_not_add_one() {
    let safe = ["return n==0 ? 0 : sum/n;"];
    let risky = ["return sum/n;"];
    assert_eq!(
        inspect_change(&safe, &risky, &[], true),
        [LineCheck {
            topic: Guard,
            on_head: false,
            offset: 0
        }]
    );
    assert_eq!(inspect_change(&risky, &safe, &[], true), []);
}

#[test]
fn range_and_loop_location_are_evidence() {
    assert_eq!(
        inspect_change(
            &["for(int i=0;i<items.length;i++){"],
            &["for(int i=0;i<=items.length;i++){"],
            &[],
            true
        ),
        [LineCheck {
            topic: Boundary,
            on_head: true,
            offset: 0
        }]
    );
    let load = ["var model = loadFromDisk();"];
    assert_eq!(
        inspect_change(&[], &load, &["for(var item : items) {"], true),
        [LineCheck {
            topic: LoopWork,
            on_head: true,
            offset: 0
        }]
    );
    assert_eq!(
        inspect_change(&[], &load, &["for(var item : items) {", "}"], true),
        []
    );
}

#[test]
fn skips_formatting_movement_and_edits_without_a_matching_rule() {
    let cases = [
        ("int answer=3;", "int answer = 3;"),
        ("assertTrue( x );", " assertTrue(x); "),
        ("logger.error(password);", " logger.error( password);"),
        ("process(job, true);", "process(job, false);"),
        ("if (x <= 10) {", "if (y < 5) {"),
        ("// temp", "// logger.info(password);"),
    ];
    for (before, after) in cases {
        assert!(
            inspect_change(&[before], &[after], &[], true).is_empty(),
            "{after}"
        );
    }
    assert_eq!(
        inspect_change(
            &["assert(x);", "throw new Error();"],
            &["throw new Error();", "assert(x);"],
            &[],
            true
        ),
        []
    );
    assert_eq!(
        inspect_change(
            &["See the instuctions."],
            &["See the instructions here."],
            &[],
            false
        ),
        []
    );
}

#[test]
fn flagged_lines_never_store_the_source() {
    let old = ["if (x == null) {", "   return;", "}", "assertTrue(used);"];
    let new = [
        "log.info(\"Password: \" + password);",
        "// TODO fix",
        "throw new Error();",
        "System.out.println(user);",
        "@Disabled",
        "} catch (IOException ex) {",
        "}",
        "<<<<<<< HEAD",
    ];
    let checks = inspect_change(&old, &new, &[], true);
    let actual: Vec<_> = checks
        .iter()
        .map(|hit| (hit.topic, hit.on_head, hit.offset))
        .collect();
    assert_eq!(
        actual,
        [
            (Guard, false, 0),
            (Tests, false, 3),
            (SensitiveLog, true, 0),
            (Unfinished, true, 1),
            (Failure, true, 2),
            (Console, true, 3),
            (Tests, true, 4),
            (EmptyCatch, true, 5),
            (Conflict, true, 7)
        ]
    );
    assert!(!format!("{checks:?}").contains("password"));
    assert_eq!(
        inspect_change(&old, &new, &[], false),
        [LineCheck {
            topic: Conflict,
            on_head: true,
            offset: 7
        }]
    );
}
