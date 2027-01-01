use crate::support::TestOutputExt;
use crate::support::project::ProjectBuilder;
use function_name::named;

const UNUSED_VARIABLE_CONTRACT: &str = r"
            fun main() {
                val x = 1;
            }
        ";

const USED_IGNORED_IDENTIFIER_CONTRACT: &str = r"
            fun main() {
                val _value = 1;
                val _aa = _value;
            }
        ";

const DEPRECATED_FUNCTION_CONTRACT: &str = r#"
            @deprecated("use bar instead")
            fun foo() {}

            fun main() {
                foo();
            }
        "#;

#[test]
#[named]
fn check_lint_json_cli_overrides_config_output_format() {
    let project = ProjectBuilder::new(&format!("check-{}", function_name!()))
        .contract("main", UNUSED_VARIABLE_CONTRACT)
        .with_lint_level("unused-variable", "warn")
        .with_lint_level("explicit-return-type", "allow")
        .with_lint_output_format("sarif")
        .build();

    project.acton().init().run().success();

    project
        .acton()
        .check()
        .arg("--output-format")
        .arg("json")
        .arg("--output-file")
        .arg(".acton/reports/from-cli.json")
        .run()
        .success()
        .assert_stderr_snapshot_matches(&format!(
            "integration/snapshots/check/lint_output_json_format/{}.stderr.txt",
            function_name!()
        ))
        .assert_file_snapshot_matches(
            ".acton/reports/from-cli.json",
            &format!(
                "integration/snapshots/check/lint_output_json_format/{}.report.json",
                function_name!()
            ),
        );
}

#[test]
#[named]
fn check_lint_json_stderr_output_works() {
    let project = ProjectBuilder::new(&format!("check-{}", function_name!()))
        .contract("main", UNUSED_VARIABLE_CONTRACT)
        .with_lint_level("unused-variable", "warn")
        .with_lint_level("explicit-return-type", "allow")
        .build();

    project.acton().init().run().success();

    project
        .acton()
        .check()
        .arg("--output-format")
        .arg("json")
        .run()
        .success()
        .assert_stderr_snapshot_matches(&format!(
            "integration/snapshots/check/lint_output_json_format/{}.stderr.json",
            function_name!()
        ))
        .assert_snapshot_matches(&format!(
            "integration/snapshots/check/lint_output_json_format/{}.stdout.txt",
            function_name!()
        ));
}

#[test]
#[named]
fn check_lint_json_uses_output_format_from_config() {
    let project = ProjectBuilder::new(&format!("check-{}", function_name!()))
        .contract("main", UNUSED_VARIABLE_CONTRACT)
        .with_lint_level("unused-variable", "warn")
        .with_lint_level("explicit-return-type", "allow")
        .with_lint_output_format("json")
        .build();

    project.acton().init().run().success();

    project
        .acton()
        .check()
        .run()
        .success()
        .assert_contains("\"diagnostics\"")
        .assert_contains("\"success\": true")
        .assert_not_contains("Checking");
}

#[test]
#[named]
fn check_lint_json_writes_report_to_output_file() {
    let project = ProjectBuilder::new(&format!("check-{}", function_name!()))
        .contract("main", UNUSED_VARIABLE_CONTRACT)
        .with_lint_level("unused-variable", "warn")
        .with_lint_level("explicit-return-type", "allow")
        .build();

    project.acton().init().run().success();

    project
        .acton()
        .check()
        .arg("--output-format")
        .arg("json")
        .arg("--output-file")
        .arg(".acton/reports/report.json")
        .run()
        .success()
        .assert_stderr_snapshot_matches(&format!(
            "integration/snapshots/check/lint_output_json_format/{}.stderr.txt",
            function_name!()
        ))
        .assert_file_snapshot_matches(
            ".acton/reports/report.json",
            &format!(
                "integration/snapshots/check/lint_output_json_format/{}.report.json",
                function_name!()
            ),
        );
}

#[test]
#[named]
fn check_lint_json_includes_secondary_annotations_help_and_applicability() {
    let project = ProjectBuilder::new(&format!("check-{}", function_name!()))
        .contract("main", USED_IGNORED_IDENTIFIER_CONTRACT)
        .with_lint_level("used-ignored-identifier", "warn")
        .with_lint_level("explicit-return-type", "allow")
        .build();

    project.acton().init().run().success();

    project
        .acton()
        .check()
        .arg("--output-format")
        .arg("json")
        .arg("--output-file")
        .arg(".acton/reports/metadata.json")
        .run()
        .success()
        .assert_stderr_snapshot_matches(&format!(
            "integration/snapshots/check/lint_output_json_format/{}.stderr.txt",
            function_name!()
        ))
        .assert_file_snapshot_matches(
            ".acton/reports/metadata.json",
            &format!(
                "integration/snapshots/check/lint_output_json_format/{}.report.json",
                function_name!()
            ),
        );
}

#[test]
#[named]
fn check_lint_json_includes_deprecated_annotation_tags() {
    let project = ProjectBuilder::new(&format!("check-{}", function_name!()))
        .contract("main", DEPRECATED_FUNCTION_CONTRACT)
        .with_lint_level("deprecated-symbol-use", "warn")
        .with_lint_level("explicit-return-type", "allow")
        .build();

    project.acton().init().run().success();

    project
        .acton()
        .check()
        .arg("--output-format")
        .arg("json")
        .arg("--output-file")
        .arg(".acton/reports/deprecated.json")
        .run()
        .success()
        .assert_stderr_snapshot_matches(&format!(
            "integration/snapshots/check/lint_output_json_format/{}.stderr.txt",
            function_name!()
        ))
        .assert_file_snapshot_matches(
            ".acton/reports/deprecated.json",
            &format!(
                "integration/snapshots/check/lint_output_json_format/{}.report.json",
                function_name!()
            ),
        );
}

#[test]
#[named]
fn check_lint_json_writes_report_to_output_file_even_when_exit_code_is_non_zero() {
    let project = ProjectBuilder::new(&format!("check-{}", function_name!()))
        .contract("main", UNUSED_VARIABLE_CONTRACT)
        .with_lint_level("unused-variable", "warn")
        .with_lint_level("explicit-return-type", "allow")
        .with_lint_max_warnings(0)
        .build();

    project.acton().init().run().success();

    project
        .acton()
        .check()
        .arg("--output-format")
        .arg("json")
        .arg("--output-file")
        .arg(".acton/reports/non-zero.json")
        .run()
        .failure()
        .assert_stderr_snapshot_matches(&format!(
            "integration/snapshots/check/lint_output_json_format/{}.stderr.txt",
            function_name!()
        ))
        .assert_file_contains(".acton/reports/non-zero.json", "\"success\": false")
        .assert_file_snapshot_matches(
            ".acton/reports/non-zero.json",
            &format!(
                "integration/snapshots/check/lint_output_json_format/{}.report.json",
                function_name!()
            ),
        );
}

#[test]
#[named]
fn check_lint_json_rejects_fix_with_non_plain_output() {
    let project = ProjectBuilder::new(&format!("check-{}", function_name!()))
        .contract("main", UNUSED_VARIABLE_CONTRACT)
        .with_lint_level("unused-variable", "warn")
        .with_lint_level("explicit-return-type", "allow")
        .build();

    project.acton().init().run().success();

    project
        .acton()
        .check()
        .arg("--output-format")
        .arg("json")
        .arg("--fix")
        .arg("--output-file")
        .arg(".acton/reports/fixed.json")
        .run()
        .failure()
        .assert_stderr_snapshot_matches(&format!(
            "integration/snapshots/check/lint_output_json_format/{}.stderr.txt",
            function_name!()
        ));

    assert!(
        !project.path().join(".acton/reports/fixed.json").exists(),
        "report file should not be created when --fix is rejected"
    );
    assert!(
        std::fs::read_to_string(project.path().join("contracts/main.tolk"))
            .expect("contract source should be readable")
            .contains("val x = 1;"),
        "contract source should not be fixed when --fix is rejected"
    );
}

#[test]
fn check_compiler_related_locations_in_other_files() {
    let project = ProjectBuilder::new("check-related-errors")
        .file("contracts/types", "struct Record { value: int }\n")
        .contract(
            "main",
            "import \"types\"\nfun main(): Record { return Record { unknown: 1 }; }\n",
        )
        .build();

    project.acton().init().run().success();

    project
        .acton()
        .check()
        .arg("main")
        .arg("--output-format")
        .arg("json")
        .arg("--output-file")
        .arg("report.json")
        .run()
        .failure()
        .assert_file_snapshot_matches(
            "report.json",
            "integration/snapshots/check/compiler_related_locations.json",
        );
}

#[test]
fn check_compiler_error_with_crlf() {
    let source = "// first\n// второй\nfun main() {\n    val a = ;\n}\n";
    for contents in [source.to_owned(), source.replace('\n', "\r\n")] {
        let project = ProjectBuilder::new("check-crlf")
            .raw_file("main.tolk", &contents)
            .build();
        project.acton().init().run().success();
        let stdout = project
            .acton()
            .check()
            .arg("main.tolk")
            .arg("--output-format")
            .arg("json")
            .run()
            .failure()
            .get_stdout();
        let report: serde_json::Value = serde_json::from_str(&stdout).unwrap();
        let error = report["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .find(|diagnostic| diagnostic["code"] == "C001")
            .unwrap();
        let range = &error["annotations"][0]["range"];
        expect_test::expect![[
            r#"{"end":{"character":13,"line":3},"start":{"character":12,"line":3}}"#
        ]]
        .assert_eq(&range.to_string());
    }
}

#[test]
fn check_compiler_related_declaration_in_same_file() {
    let project = ProjectBuilder::new("check-related-declaration")
        .contract(
            "main",
            "fun main() {\n    val storage = 0;\n    storage += 1;\n}\n",
        )
        .build();

    project.acton().init().run().success();

    project
        .acton()
        .check()
        .arg("main")
        .arg("--output-format")
        .arg("json")
        .arg("--output-file")
        .arg("report.json")
        .run()
        .failure()
        .assert_file_snapshot_matches(
            "report.json",
            "integration/snapshots/check/compiler_related_declaration.json",
        );
}
