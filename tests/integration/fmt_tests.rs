use crate::support::TestOutputExt;
use crate::support::project::ProjectBuilder;
use std::fs;

const UNFORMATTED_TOLK: &str = r"
fun onInternalMessage(in:InMessage){
val x=1;
    val y = 2;
}
";

const FORMATTED_TOLK: &str = r"fun onInternalMessage(in: InMessage) {
    val x = 1;
    val y = 2;
}
";

const RANGE_UNFORMATTED_TOLK: &str = r"fun onInternalMessage(in: InMessage) {
    val   x   =   1;
    val   y   =   2;
    val   z   =   3;
}
";

const RANGE_WITH_HEADER_TOLK: &str = r"// file header
// second header line

fun onInternalMessage(in: InMessage) {
    val   x   =   1;
    val   y   =   2;
}
";

const IMPORTS_UNFORMATTED_TOLK: &str = r#"import "./b"
import "@acton/io"
import "@stdlib/reflection"
import "../z"
import "./a"
import "../a"
import "@contracts/types"
fun main() {}
"#;

#[test]
fn test_fmt_simple() {
    let project = ProjectBuilder::new("fmt-simple")
        .contract("simple", UNFORMATTED_TOLK)
        .build();

    let contract_path = project.path().join("contracts/simple.tolk");

    assert_eq!(
        fs::read_to_string(&contract_path).unwrap(),
        UNFORMATTED_TOLK
    );

    project
        .acton()
        .fmt()
        .run()
        .success()
        .assert_snapshot_matches("integration/snapshots/formatter/test_fmt_simple.stdout.txt");

    assert_eq!(fs::read_to_string(&contract_path).unwrap(), FORMATTED_TOLK);
}

#[test]
fn test_fmt_check_failure() {
    let project = ProjectBuilder::new("fmt-check-fail")
        .contract("simple", UNFORMATTED_TOLK)
        .build();

    project
        .acton()
        .fmt()
        .arg("--check")
        .run()
        .failure()
        .assert_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_check_failure.stdout.txt",
        );
}

#[test]
fn test_fmt_check_success() {
    let project = ProjectBuilder::new("fmt-check-success")
        .contract("simple", FORMATTED_TOLK)
        .build();

    project
        .acton()
        .fmt()
        .arg("--check")
        .run()
        .success()
        .assert_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_check_success.stdout.txt",
        );
}

#[cfg(unix)]
#[test]
fn test_fmt_check_unreadable_subdirectory() {
    use std::os::unix::fs::PermissionsExt;

    let project = ProjectBuilder::new("fmt-unreadable-subdirectory")
        .file("ok", FORMATTED_TOLK)
        .file("nested/helper", UNFORMATTED_TOLK)
        .build();
    let nested = project.path().join("nested");
    let permissions = fs::metadata(&nested).unwrap().permissions();
    fs::set_permissions(&nested, fs::Permissions::from_mode(0o000)).unwrap();

    // Privileged users can still read directories with no permission bits.
    let can_read = fs::read_dir(&nested).is_ok();
    let output = project.acton().fmt().arg("--check").arg(".").run();
    fs::set_permissions(&nested, permissions).unwrap();
    if can_read {
        return;
    }

    output
        .failure()
        .assert_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_check_unreadable_subdirectory.stdout.txt",
        )
        .assert_stderr_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_check_unreadable_subdirectory.stderr.txt",
        );
}

#[test]
fn test_fmt_specific_file() {
    let project = ProjectBuilder::new("fmt-specific")
        .contract("simple1", UNFORMATTED_TOLK)
        .contract("simple2", UNFORMATTED_TOLK)
        .build();

    project
        .acton()
        .fmt()
        .arg("contracts/simple1.tolk")
        .run()
        .success()
        .assert_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_specific_file.stdout.txt",
        );

    assert_eq!(
        fs::read_to_string(project.path().join("contracts/simple1.tolk")).unwrap(),
        FORMATTED_TOLK
    );
    assert_eq!(
        fs::read_to_string(project.path().join("contracts/simple2.tolk")).unwrap(),
        UNFORMATTED_TOLK
    );
}

#[test]
fn test_fmt_range_formats_only_selected_statement() {
    let project = ProjectBuilder::new("fmt-range")
        .contract("ranged", RANGE_UNFORMATTED_TOLK)
        .build();

    let output = project
        .acton()
        .fmt()
        .arg("--range")
        .arg("2:4-2:24")
        .arg("contracts/ranged.tolk")
        .run()
        .success();

    output
        .assert_snapshot_matches("integration/snapshots/formatter/test_fmt_range.stdout.txt")
        .assert_file_snapshot_matches(
            project
                .path()
                .join("contracts/ranged.tolk")
                .to_str()
                .unwrap(),
            "integration/snapshots/formatter/test_fmt_range.result.txt",
        );
}

#[test]
fn test_fmt_stdin_outputs_formatted_source() {
    ProjectBuilder::new("fmt-stdin")
        .build()
        .acton()
        .fmt()
        .arg("--stdin")
        .stdin(UNFORMATTED_TOLK)
        .run()
        .success()
        .assert_snapshot_matches("integration/snapshots/formatter/test_fmt_stdin.stdout.txt");
}

#[test]
fn test_fmt_stdin_range_outputs_selected_range() {
    ProjectBuilder::new("fmt-stdin-range")
        .build()
        .acton()
        .fmt()
        .arg("--stdin")
        .arg("--range")
        .arg("2:4-2:24")
        .stdin(RANGE_UNFORMATTED_TOLK)
        .run()
        .success()
        .assert_snapshot_matches("integration/snapshots/formatter/test_fmt_stdin_range.stdout.txt");
}

#[test]
fn test_fmt_stdin_check_success_has_no_output() {
    ProjectBuilder::new("fmt-stdin-check-success")
        .build()
        .acton()
        .fmt()
        .arg("--stdin")
        .arg("--check")
        .stdin(FORMATTED_TOLK)
        .run()
        .success()
        .assert_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_stdin_check_success.stdout.txt",
        );
}

#[test]
fn test_fmt_stdin_check_failure_prints_diff() {
    ProjectBuilder::new("fmt-stdin-check-failure")
        .build()
        .acton()
        .fmt()
        .arg("--stdin")
        .arg("--check")
        .arg("--stdin-filepath")
        .arg("contracts/stdin-buffer.tolk")
        .stdin(UNFORMATTED_TOLK)
        .run()
        .failure()
        .assert_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_stdin_check_failure.stdout.txt",
        )
        .assert_stderr_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_stdin_check_failure.stderr.txt",
        );
}

#[test]
fn test_fmt_stdin_syntax_error_uses_stdin_filepath_in_diagnostic() {
    ProjectBuilder::new("fmt-stdin-syntax-error")
        .build()
        .acton()
        .fmt()
        .arg("--stdin")
        .arg("--stdin-filepath")
        .arg("contracts/stdin-buffer.tolk")
        .stdin("fun main( {\n")
        .run()
        .failure()
        .assert_stderr_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_stdin_syntax_error.stderr.txt",
        );
}

#[test]
fn test_fmt_stdin_rejects_paths() {
    ProjectBuilder::new("fmt-stdin-with-path")
        .contract("simple", UNFORMATTED_TOLK)
        .build()
        .acton()
        .fmt()
        .arg("--stdin")
        .arg("contracts/simple.tolk")
        .stdin(UNFORMATTED_TOLK)
        .run()
        .failure()
        .assert_stderr_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_stdin_rejects_paths.stderr.txt",
        );
}

#[test]
fn test_fmt_stdin_rejects_paths_with_color_flag() {
    ProjectBuilder::new("fmt-stdin-with-path-color")
        .contract("simple", UNFORMATTED_TOLK)
        .build()
        .acton()
        .arg("--color")
        .arg("always")
        .fmt()
        .arg("--stdin")
        .arg("contracts/simple.tolk")
        .stdin(UNFORMATTED_TOLK)
        .run()
        .failure()
        .assert_stderr_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_stdin_rejects_paths.stderr.txt",
        );
}

#[test]
fn test_fmt_stdin_filepath_requires_stdin() {
    ProjectBuilder::new("fmt-stdin-filepath-without-stdin")
        .build()
        .acton()
        .fmt()
        .arg("--stdin-filepath")
        .arg("contracts/stdin-buffer.tolk")
        .run()
        .failure()
        .assert_stderr_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_stdin_filepath_requires_stdin.stderr.txt",
        );
}

#[test]
fn test_fmt_stdin_filepath_requires_stdin_colors_flags_in_error() {
    let output = ProjectBuilder::new("fmt-stdin-filepath-without-stdin-color")
        .build()
        .acton()
        .arg("--color")
        .arg("always")
        .fmt()
        .arg("--stdin-filepath")
        .arg("contracts/stdin-buffer.tolk")
        .run()
        .failure();

    let stderr = output.get_stderr();
    assert!(
        stderr.contains('\u{1b}'),
        "Expected ANSI escape sequences in formatter error, got:\n{stderr}"
    );

    output.assert_stderr_svg_snapshot_matches(
        "integration/snapshots/formatter/test_fmt_stdin_filepath_requires_stdin_color.stderr.svg",
    );
}

#[test]
fn test_fmt_range_check_failure_prints_range_diff() {
    let project = ProjectBuilder::new("fmt-range-check")
        .contract("ranged", RANGE_UNFORMATTED_TOLK)
        .build();

    project
        .acton()
        .fmt()
        .arg("--range")
        .arg("2:4-2:24")
        .arg("--check")
        .arg("contracts/ranged.tolk")
        .run()
        .failure()
        .assert_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_range_check_failure.stdout.txt",
        );
}

#[test]
fn test_fmt_range_end_boundary_does_not_format_next_statement() {
    let project = ProjectBuilder::new("fmt-range-end-boundary")
        .contract("ranged", RANGE_UNFORMATTED_TOLK)
        .build();

    let output = project
        .acton()
        .fmt()
        .arg("--range")
        .arg("1:4-2:4")
        .arg("contracts/ranged.tolk")
        .run()
        .success();

    output
        .assert_snapshot_matches("integration/snapshots/formatter/test_fmt_range.stdout.txt")
        .assert_file_snapshot_matches(
            project
                .path()
                .join("contracts/ranged.tolk")
                .to_str()
                .unwrap(),
            "integration/snapshots/formatter/test_fmt_range_end_boundary.result.txt",
        );
}

#[test]
fn test_fmt_range_preserves_file_header_comment() {
    let project = ProjectBuilder::new("fmt-range-header")
        .contract("ranged", RANGE_WITH_HEADER_TOLK)
        .build();

    let output = project
        .acton()
        .fmt()
        .arg("--range")
        .arg("4:4-4:24")
        .arg("contracts/ranged.tolk")
        .run()
        .success();

    output
        .assert_snapshot_matches("integration/snapshots/formatter/test_fmt_range.stdout.txt")
        .assert_file_snapshot_matches(
            project
                .path()
                .join("contracts/ranged.tolk")
                .to_str()
                .unwrap(),
            "integration/snapshots/formatter/test_fmt_range_header.result.txt",
        );
}

#[test]
fn test_fmt_range_rejects_invalid_range() {
    let project = ProjectBuilder::new("fmt-range-invalid")
        .contract("ranged", RANGE_UNFORMATTED_TOLK)
        .build();

    project
        .acton()
        .fmt()
        .arg("--range")
        .arg("invalid-range")
        .arg("contracts/ranged.tolk")
        .run()
        .failure()
        .assert_stderr_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_range_invalid.stderr.txt",
        );
}

#[test]
fn test_fmt_range_requires_single_file_path() {
    let project = ProjectBuilder::new("fmt-range-no-path")
        .contract("ranged", RANGE_UNFORMATTED_TOLK)
        .build();

    project
        .acton()
        .fmt()
        .arg("--range")
        .arg("2:4-2:24")
        .run()
        .failure()
        .assert_stderr_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_range_requires_file.stderr.txt",
        );
}

#[test]
fn test_fmt_range_rejects_directory_path() {
    let project = ProjectBuilder::new("fmt-range-directory")
        .contract("ranged", RANGE_UNFORMATTED_TOLK)
        .build();

    project
        .acton()
        .fmt()
        .arg("--range")
        .arg("2:4-2:24")
        .arg("contracts")
        .run()
        .failure()
        .assert_stderr_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_range_directory.stderr.txt",
        );
}

#[test]
fn test_fmt_range_rejects_multiple_files() {
    let project = ProjectBuilder::new("fmt-range-multiple")
        .contract("ranged1", RANGE_UNFORMATTED_TOLK)
        .contract("ranged2", RANGE_UNFORMATTED_TOLK)
        .build();

    project
        .acton()
        .fmt()
        .arg("--range")
        .arg("2:4-2:24")
        .arg("contracts/ranged1.tolk")
        .arg("contracts/ranged2.tolk")
        .run()
        .failure()
        .assert_stderr_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_range_multiple_files.stderr.txt",
        );
}

#[test]
fn test_fmt_range_short_flag_is_not_supported() {
    let project = ProjectBuilder::new("fmt-range-no-short-flag")
        .contract("ranged", RANGE_UNFORMATTED_TOLK)
        .build();

    project
        .acton()
        .fmt()
        .arg("-r")
        .arg("2:4-2:24")
        .arg("contracts/ranged.tolk")
        .run()
        .failure()
        .assert_stderr_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_range_short_flag.stderr.txt",
        );
}

#[test]
fn test_fmt_ignore_from_config() {
    let project = ProjectBuilder::new("fmt-ignore")
        .contract("simple1", UNFORMATTED_TOLK)
        .contract("simple2", UNFORMATTED_TOLK)
        .build();

    let acton_toml_path = project.path().join("Acton.toml");
    let mut toml_content = fs::read_to_string(&acton_toml_path).unwrap();
    toml_content.push_str("\n[fmt]\nignore = [\"contracts/simple2.tolk\"]\n");
    fs::write(&acton_toml_path, toml_content).unwrap();

    project
        .acton()
        .fmt()
        .run()
        .success()
        .assert_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_ignore_from_config.stdout.txt",
        );

    assert_eq!(
        fs::read_to_string(project.path().join("contracts/simple1.tolk")).unwrap(),
        FORMATTED_TOLK
    );
    assert_eq!(
        fs::read_to_string(project.path().join("contracts/simple2.tolk")).unwrap(),
        UNFORMATTED_TOLK
    );
}

#[cfg(unix)]
#[test]
fn test_fmt_check_skips_unreadable_ignored_directories() {
    use std::os::unix::fs::PermissionsExt;

    let project = ProjectBuilder::new("fmt-unreadable-ignored")
        .file("ok", FORMATTED_TOLK)
        .file("generated/helper", UNFORMATTED_TOLK)
        .file("node_modules/helper", UNFORMATTED_TOLK)
        .build();
    let manifest = project.path().join("Acton.toml");
    let mut config = fs::read_to_string(&manifest).unwrap();
    config.push_str("\n[fmt]\nignore = [\"generated/**\"]\n");
    fs::write(manifest, config).unwrap();

    let dirs = ["generated", "node_modules"].map(|dir| project.path().join(dir));
    for dir in &dirs {
        fs::set_permissions(dir, fs::Permissions::from_mode(0o000)).unwrap();
    }
    let output = project.acton().fmt().arg("--check").run();
    for dir in dirs {
        fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
    }

    output.success().assert_snapshot_matches(
        "integration/snapshots/formatter/test_fmt_check_success.stdout.txt",
    );
}

#[test]
fn test_fmt_syntax_error_with_crlf() {
    let source = "// first\n// второй\nfun main() {\n    val a = ;\n}\n";
    for contents in [source.to_owned(), source.replace('\n', "\r\n")] {
        let project = ProjectBuilder::new("fmt-crlf")
            .raw_file("main.tolk", &contents)
            .build();
        let stderr = project
            .acton()
            .fmt()
            .arg("--check")
            .arg("main.tolk")
            .run()
            .failure()
            .get_stderr();

        // The normal snapshot filter masks source positions.
        let location = stderr.lines().find(|line| line.contains("-->")).unwrap();
        expect_test::expect![["--> main.tolk:4:11"]].assert_eq(location.trim());
    }
}

#[test]
fn test_fmt_syntax_error() {
    let project = ProjectBuilder::new("fmt-syntax-error")
        .contract("broken", "fun broken {")
        .build();

    project
        .acton()
        .fmt()
        .run()
        .failure()
        .assert_stderr_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_syntax_error.stderr.txt",
        );
}

#[test]
fn test_fmt_syntax_errors_in_two_files() {
    let project = ProjectBuilder::new("fmt-syntax-error-two-files")
        .contract("broken1", "fun broken1 {")
        .contract("broken2", "fun broken2() { val x = 1 + }")
        .build();

    project
        .acton()
        .fmt()
        .arg("contracts/broken1.tolk")
        .arg("contracts/broken2.tolk")
        .run()
        .failure()
        .assert_stderr_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_syntax_errors_in_two_files.stderr.txt",
        );
}

#[test]
fn test_fmt_nonexistent_path() {
    let project = ProjectBuilder::new("fmt-nonexistent-path")
        .contract("simple", UNFORMATTED_TOLK)
        .build();

    project
        .acton()
        .fmt()
        .arg("contracts/missing.tolk")
        .run()
        .failure()
        .assert_stderr_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_nonexistent_path.stderr.txt",
        );
}

#[test]
fn test_fmt_explicit_non_tolk_file_fails() {
    let project = ProjectBuilder::new("fmt-explicit-non-tolk")
        .raw_file("README.md", "# Notes\n")
        .build();

    project
        .acton()
        .fmt()
        .arg("README.md")
        .run()
        .failure()
        .assert_stderr_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_explicit_non_tolk_file_fails.stderr.txt",
        );
}

#[test]
fn test_fmt_mixed_paths_partial_failure_keeps_existing_file_unchanged() {
    let project = ProjectBuilder::new("fmt-mixed-paths-partial-failure")
        .contract("simple", UNFORMATTED_TOLK)
        .build();

    assert_eq!(
        fs::read_to_string(project.path().join("contracts/simple.tolk")).unwrap(),
        UNFORMATTED_TOLK
    );

    project
        .acton()
        .fmt()
        .arg("contracts/simple.tolk")
        .arg("contracts/missing.tolk")
        .run()
        .failure()
        .assert_stderr_snapshot_matches(
            "integration/snapshots/formatter/test_fmt_mixed_paths_partial_failure.stderr.txt",
        )
        .assert_file_snapshot_matches(
            "contracts/simple.tolk",
            "integration/snapshots/formatter/test_fmt_mixed_paths_partial_failure.result.txt",
        );
}

#[test]
fn test_fmt_custom_width() {
    let long_line = "val x = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];\n";
    let code = format!("fun test() {{\n    {long_line}\n}}\n");

    let project = ProjectBuilder::new("fmt-width")
        .contract("wide", &code)
        .build();

    let acton_toml_path = project.path().join("Acton.toml");
    let mut toml_content = fs::read_to_string(&acton_toml_path).unwrap();
    toml_content.push_str("\n[fmt]\nwidth = 20\n");
    fs::write(&acton_toml_path, toml_content).unwrap();

    let output = project.acton().fmt().run().success();

    output.assert_snapshot_matches(
        "integration/snapshots/formatter/test_fmt_custom_width.stdout.txt",
    );

    output.assert_file_snapshot_matches(
        project.path().join("contracts/wide.tolk").to_str().unwrap(),
        "integration/snapshots/formatter/test_fmt_custom_width.result.txt",
    );
}

#[test]
fn test_fmt_import_group_separators_from_config() {
    let project = ProjectBuilder::new("fmt-import-groups")
        .contract("imports", IMPORTS_UNFORMATTED_TOLK)
        .build();

    let acton_toml_path = project.path().join("Acton.toml");
    let mut toml_content = fs::read_to_string(&acton_toml_path).unwrap();
    toml_content.push_str("\n[fmt]\nseparate-import-groups = true\n");
    fs::write(&acton_toml_path, toml_content).unwrap();

    let output = project.acton().fmt().run().success();

    output.assert_snapshot_matches(
        "integration/snapshots/formatter/test_fmt_import_group_separators_from_config.stdout.txt",
    );
    output.assert_file_snapshot_matches(
        project
            .path()
            .join("contracts/imports.tolk")
            .to_str()
            .unwrap(),
        "integration/snapshots/formatter/test_fmt_import_group_separators_from_config.result.txt",
    );
}

#[test]
fn test_fmt_import_group_separators_disabled_from_config() {
    let project = ProjectBuilder::new("fmt-import-groups-disabled")
        .contract("imports", IMPORTS_UNFORMATTED_TOLK)
        .build();

    let acton_toml_path = project.path().join("Acton.toml");
    let mut toml_content = fs::read_to_string(&acton_toml_path).unwrap();
    toml_content.push_str("\n[fmt]\nseparate-import-groups = false\n");
    fs::write(&acton_toml_path, toml_content).unwrap();

    let output = project.acton().fmt().run().success();

    output.assert_snapshot_matches(
        "integration/snapshots/formatter/test_fmt_import_group_separators_disabled_from_config.stdout.txt",
    );
    output.assert_file_snapshot_matches(
        project
            .path()
            .join("contracts/imports.tolk")
            .to_str()
            .unwrap(),
        "integration/snapshots/formatter/test_fmt_import_group_separators_disabled_from_config.result.txt",
    );
}
