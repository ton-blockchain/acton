use crate::common::assertion;
use crate::support::TestOutputExt;
use crate::support::project::{Project, ProjectBuilder, TestConfig};
use crate::support::snapshots::normalize_output;
use std::fs;

const SIMPLE_CONTRACT: &str = r"
fun onInternalMessage(in: InMessage) {}
fun onBouncedMessage(_: InMessageBounced) {}
";

const COUNTER_TEMPLATE_CONTRACT: &str =
    include_str!("../../src/commands/new/templates/counter/contracts/Counter.tolk");
const COUNTER_TEMPLATE_TYPES: &str =
    include_str!("../../src/commands/new/templates/counter/contracts/types.tolk");
const COUNTER_TEMPLATE_WRAPPER: &str =
    include_str!("../../src/commands/new/templates/counter/wrappers/Counter.gen.tolk");
const COUNTER_TEMPLATE_TESTS: &str =
    include_str!("../../src/commands/new/templates/counter/tests/counter.test.tolk");
const COUNTER_TEMPLATE_AUTHOR: &str = "Acton User";

const COUNTER_TEMPLATE_SPLIT_UNKNOWN_MESSAGE_TESTS: &str = r#"
import "@acton/emulation/network"
import "@acton/emulation/testing"
import "@acton/testing/expect"

import "@contracts/types"
import "@wrappers/Counter.gen"

get fun `test unknown message reject`() {
    val (contract, deployer, _) = setupTest();

    val res = contract.sendAny(deployer.address, beginCell().storeInt(0x999, 32).endCell());
    expect(res).toHaveFailedTx({
        from: deployer.address,
        to: contract.address,
        exitCode: Errors.InvalidMessage as int,
    });
}

get fun `test unknown message accept`() {
    val (contract, deployer, _) = setupTest();

    val res = contract.sendAny(deployer.address, createEmptyCell());
    expect(res).toHaveSuccessfulTx({ from: deployer.address, to: contract.address });
}

fun setupTest(): (Counter, Treasury, Treasury) {
    val deployer = testing.treasury("deployer");
    val notDeployer = testing.treasury("not_deployer");

    val contract = Counter.fromStorage({ id: 0, owner: deployer.address, counter: 0 });
    val res = contract.deploy(deployer.address, { value: ton("1") });
    expect(res).toHaveSuccessfulDeploy({ to: contract.address });

    return (contract, deployer, notDeployer);
}
"#;

fn build_counter_template_project(name: &str, test_source: &str) -> Project {
    let contract = COUNTER_TEMPLATE_CONTRACT.replace("__ACTON_AUTHOR__", COUNTER_TEMPLATE_AUTHOR);
    let project = ProjectBuilder::new(name)
        .without_acton_toml()
        .file("contracts/Counter", &contract)
        .file("contracts/types", COUNTER_TEMPLATE_TYPES)
        .file("wrappers/Counter.gen", COUNTER_TEMPLATE_WRAPPER)
        .test_file("counter", test_source)
        .build();
    project.acton().init().run().success();
    project
}

fn build_coverage_scope_project(name: &str) -> Project {
    ProjectBuilder::new(name)
        .contract("simple", SIMPLE_CONTRACT)
        .file(
            "code/math",
            r"
            fun addOne(x: int): int {
                return x + 1;
            }
        ",
        )
        .file(
            "generated/abi/TestWrapper",
            r#"
            import "../../code/math"

            fun callThroughWrapper(x: int): int {
                return addOne(x);
            }
        "#,
        )
        .file(
            "tests/support_helpers",
            r"
            @noinline
            fun valueFromTestsHelper(): int {
                return 5;
            }
        ",
        )
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"
            import "@wrappers/TestWrapper"
            import "./support_helpers.tolk"

            get fun `test coverage scope`() {
                expect(callThroughWrapper(valueFromTestsHelper())).toEqual(6);
            }
        "#,
        )
        .mapping("wrappers", "generated/abi")
        .build()
}

fn build_partial_coverage_project(name: &str) -> ProjectBuilder {
    ProjectBuilder::new(name)
        .contract("simple", SIMPLE_CONTRACT)
        .file(
            "code/math",
            r"@noinline
            fun classify(x: int): int {
                if (x > 0) {
                    return 1;
                } else {
                    return -1;
                }
            }
        ",
        )
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"
            import "../code/math"

            get fun `test partial coverage`() {
                expect(classify(2)).toEqual(1);
            }
        "#,
        )
}

#[test]
fn test_coverage_resolves_contract_deployed_from_generated_dependency_code() {
    let project = ProjectBuilder::new("coverage-generated-dependency-code")
        .contract(
            "Child",
            r"
            fun onInternalMessage(_: InMessage) {
                if (contract.getOriginalBalance() > 0) {
                    return;
                }
            }
        ",
        )
        .contract_with_deps(
            "Parent",
            r"
            fun onInternalMessage(_: InMessage) {}
        ",
            vec!["child"],
        )
        .mapping("gen", "gen")
        .test_file(
            "generated_dependency_code",
            r#"
            import "../../lib/emulation/network"
            import "../../lib/emulation/testing"
            import "../../lib/testing/expect"
            import "@gen/child.code"

            get fun `test coverage resolves generated dependency code`() {
                val sender = testing.treasury("sender");
                val stateInit = ContractState {
                    code: childCompiledCode(),
                    data: createEmptyCell(),
                };
                val address = AutoDeployAddress { stateInit }.calculateAddress();

                val deploy = net.send(sender.address, createMessage({
                    bounce: false,
                    value: ton("0.1"),
                    dest: { stateInit },
                }));
                expect(deploy).toHaveSuccessfulDeploy({ to: address });

                val res = net.send(sender.address, createMessage({
                    bounce: true,
                    value: ton("0.1"),
                    dest: address,
                    body: createEmptyCell(),
                }));
                expect(res).toHaveSuccessfulTx({ from: sender.address, to: address });
            }
        "#,
        )
        .build();

    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("generated-dependency-coverage.txt")
        .run()
        .success()
        .assert_passed(1)
        .assert_file_exists("generated-dependency-coverage.txt")
        .assert_file_snapshot_matches(
            "generated-dependency-coverage.txt",
            "integration/snapshots/coverage/test_coverage_generated_dependency_code.txt",
        );
}

#[test]
fn test_coverage_counts_rejected_external_messages() {
    let project = ProjectBuilder::new("coverage-rejected-externals")
        .contract(
            "external",
            r#"
import "@stdlib/gas-payments"

fun onInternalMessage(_: InMessage) {}

fun onExternalMessage(body: slice) {
    val value = body.loadUint(8);
    assert (value > 0) throw 133;
    assert (value < 100) throw 134;
    acceptExternalMessage();
}
"#,
        )
        .test_file(
            "external",
            r#"
import "../../lib/build"
import "../../lib/emulation/network"
import "../../lib/emulation/testing"
import "../../lib/testing/expect"

struct Request {
    value: uint8
}

get fun `test external guards`() {
    val sender = testing.treasury("sender");
    val stateInit = ContractState { code: build("external"), data: createEmptyCell() };
    val dest = AutoDeployAddress { stateInit }.calculateAddress();
    val deploy = net.send(sender.address, createMessage({
        bounce: false,
        value: grams("1"),
        dest: { stateInit },
    }));
    expect(deploy).toHaveSuccessfulDeploy({ to: dest });

    val low = net.sendExternal(net.createExternalMessage(dest, Request { value: 0 }));
    expect(low).toHaveExternalVmExitCode(133);
    val high = net.sendExternal(net.createExternalMessage(dest, Request { value: 100 }));
    expect(high).toHaveExternalVmExitCode(134);
    val valid = net.sendExternal(net.createExternalMessage(dest, Request { value: 42 }));
    expect(valid).toBeAccepted();
}
"#,
        )
        .build();

    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .run()
        .success()
        .assert_passed(1)
        .assert_file_snapshot_matches(
            "coverage.txt",
            "integration/snapshots/coverage/test_coverage_rejected_externals.txt",
        );
}

#[test]
fn test_coverage_matches_contract_deployed_as_library_reference() {
    let project = ProjectBuilder::new("coverage-library-reference")
        .contract(
            "library_ref_target",
            r"
            fun onInternalMessage(_: InMessage) {
                return;
            }
        ",
        )
        .file(
            "wrappers/LibraryRefTarget",
            r#"
            import "@stdlib/exotic-cells"
            import "../../lib/build"
            import "../../lib/emulation/network"
            import "../../lib/emulation/testing"

            struct LibraryRefTarget {
                address: address
                stateInit: ContractState
            }

            fun LibraryRefTarget.fromLibraryCode(): LibraryRefTarget {
                val realCode = build("library_ref_target");
                testing.registerLibrary(realCode);
                val stateInit = ContractState {
                    code: realCode.toLibraryReference(),
                    data: createEmptyCell(),
                };
                val address = AutoDeployAddress { stateInit }.calculateAddress();
                return LibraryRefTarget { address, stateInit };
            }

            fun LibraryRefTarget.deploy(self, from: address): SendResultList {
                return net.send(from, createMessage({
                    bounce: false,
                    value: ton("0.05"),
                    dest: { stateInit: self.stateInit },
                }));
            }

            fun LibraryRefTarget.sendEmpty(self, from: address): SendResultList {
                return net.send(from, createMessage({
                    bounce: true,
                    value: ton("0.05"),
                    dest: self.address,
                    body: createEmptyCell(),
                }));
            }
        "#,
        )
        .test_file(
            "library_ref",
            r#"
            import "../../lib/testing/expect"
            import "../../lib/emulation/network"
            import "../../lib/emulation/testing"
            import "../wrappers/LibraryRefTarget"

            get fun `test coverage sees library-ref contract source`() {
                val sender = testing.treasury("sender");
                val target = LibraryRefTarget.fromLibraryCode();

                expect(target.deploy(sender.address)).toHaveSuccessfulDeploy({ to: target.address });
                expect(target.sendEmpty(sender.address)).toHaveSuccessfulTx({
                    from: sender.address,
                    to: target.address,
                });
            }
        "#,
        )
        .build();

    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("library-ref-coverage.txt")
        .run()
        .success()
        .assert_passed(1)
        .assert_contains("library_ref_target.tolk")
        .assert_snapshot_matches(
            "integration/snapshots/coverage/test_coverage_library_reference.stdout.txt",
        )
        .assert_file_snapshot_matches(
            "library-ref-coverage.txt",
            "integration/snapshots/coverage/test_coverage_library_reference.txt",
        );
}

#[test]
fn test_coverage_basic_output() {
    let project = ProjectBuilder::new("coverage-basic")
        .contract("simple", SIMPLE_CONTRACT)
        .file(
            "code/math",
            r"
            fun add(a: int, b: int): int {
                return a + b;
            }

            fun isPositive(x: int): bool {
                if (x > 0) {
                    return true;
                } else {
                    return false;
                }
            }
        ",
        )
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"
            import "../code/math"

            get fun `test coverage example`() {
                val result = add(1, 2);
                expect(result).toEqual(3);

                val positive = isPositive(5);
                expect(positive).toEqual(true);

                val positive2 = isPositive(-10);
                expect(positive2).toEqual(false);
            }
        "#,
        )
        .build();

    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .run()
        .success()
        .assert_passed(1)
        .assert_contains(" COVERAGE ")
        .assert_contains("math.tolk")
        .assert_snapshot_matches(
            "integration/snapshots/coverage/test_coverage_basic_output.stdout.txt",
        )
        .assert_file_snapshot_matches(
            "coverage.txt",
            "integration/snapshots/coverage/test_coverage_basic_output.txt",
        );
}

#[test]
fn test_coverage_multiple_tests() {
    let project = ProjectBuilder::new("coverage-multiple")
        .contract("simple", SIMPLE_CONTRACT)
        .file(
            "code/calculator",
            r"
            fun multiply(a: int, b: int): int {
                return a * b;
            }

            fun divide(a: int, b: int): int {
                if (b == 0) {
                    throw 100;
                }
                return a / b;
            }
        ",
        )
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"
            import "../code/calculator"

            get fun `test multiply`() {
                val result = multiply(3, 4);
                expect(result).toEqual(12);
            }

            get fun `test divide`() {
                val result = divide(10, 2);
                expect(result).toEqual(5);
            }
        "#,
        )
        .build();

    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .run()
        .success()
        .assert_passed(2)
        .assert_contains(" COVERAGE ")
        .assert_contains("calculator.tolk")
        .assert_snapshot_matches(
            "integration/snapshots/coverage/test_coverage_multiple_tests.stdout.txt",
        )
        .assert_file_snapshot_matches(
            "coverage.txt",
            "integration/snapshots/coverage/test_coverage_multiple_tests.txt",
        );
}

#[test]
fn test_coverage_with_failing_tests() {
    let project = ProjectBuilder::new("coverage-with-failures")
        .contract("simple", SIMPLE_CONTRACT)
        .file(
            "code/validator",
            r"
            fun validate(value: int): bool {
                if (value > 0) {
                    return true;
                }
                return false;
            }
        ",
        )
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"
            import "../code/validator"

            get fun `test passing`() {
                val result = validate(10);
                expect(result).toEqual(true);
            }

            get fun `test failing`() {
                val result = validate(10);
                expect(result).toEqual(false); // This will fail
            }
        "#,
        )
        .build();

    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .run()
        .failure()
        .assert_passed(1)
        .assert_failed(1)
        .assert_contains(" COVERAGE ")
        .assert_contains("validator.tolk")
        .assert_snapshot_matches(
            "integration/snapshots/coverage/test_coverage_with_failing_tests.stdout.txt",
        )
        .assert_file_snapshot_matches(
            "coverage.txt",
            "integration/snapshots/coverage/test_coverage_with_failing_tests.txt",
        );
}

#[test]
fn test_coverage_with_filter() {
    let project = ProjectBuilder::new("coverage-filtered")
        .contract("simple", SIMPLE_CONTRACT)
        .file(
            "code/helpers",
            r"
            fun double(x: int): int {
                return x * 2;
            }

            fun triple(x: int): int {
                return x * 3;
            }
        ",
        )
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"
            import "../code/helpers"

            get fun `test unit double`() {
                val result = double(5);
                expect(result).toEqual(10);
            }

            get fun `test integration triple`() {
                val result = triple(5);
                expect(result).toEqual(15);
            }
        "#,
        )
        .build();

    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .run()
        .success()
        .assert_passed(2)
        .assert_contains(" COVERAGE ")
        .assert_contains("helpers.tolk")
        .assert_snapshot_matches(
            "integration/snapshots/coverage/test_coverage_with_filter_all.stdout.txt",
        )
        .assert_file_snapshot_matches(
            "coverage.txt",
            "integration/snapshots/coverage/test_coverage_with_filter_all.txt",
        );

    project
        .acton()
        .test()
        .filter("test unit .*")
        .with_coverage()
        .with_coverage_format("text")
        .run()
        .success()
        .assert_passed(1)
        .assert_contains(" COVERAGE ")
        .assert_contains("helpers.tolk")
        .assert_snapshot_matches(
            "integration/snapshots/coverage/test_coverage_with_filter.stdout.txt",
        )
        .assert_file_snapshot_matches(
            "coverage.txt",
            "integration/snapshots/coverage/test_coverage_with_filter.txt",
        );
}

#[test]
fn test_coverage_lcov_snapshot() {
    let project = ProjectBuilder::new("coverage-lcov-snapshot")
        .contract("simple", SIMPLE_CONTRACT)
        .file(
            "code/logic",
            r"
            fun and(a: bool, b: bool): bool {
                return a && b;
            }

            fun or(a: bool, b: bool): bool {
                return a || b;
            }
        ",
        )
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"
            import "../code/logic"

            get fun `test lcov snapshot`() {
                val result1 = and(true, true);
                expect(result1).toEqual(true);

                val result2 = or(false, true);
                expect(result2).toEqual(true);
            }
        "#,
        )
        .build();

    let lcov_path = project.path().join("lcov.info");

    let output = project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("lcov")
        .run()
        .success();

    output
        .assert_passed(1)
        .assert_contains("LCOV file saved in lcov.info");

    let lcov_content = fs::read_to_string(&lcov_path).expect("Should read lcov.info");
    assertion().eq(
        normalize_output(lcov_content.as_str(), project.path()),
        snapbox::file!("snapshots/coverage/test_coverage_lcov_snapshot.lcov"),
    );
}

#[test]
fn test_coverage_drops_branches_of_excluded_test_files() {
    let project = ProjectBuilder::new("coverage-excluded-test-branches")
        .contract("simple", SIMPLE_CONTRACT)
        .file(
            "code/helper",
            r"
            fun isZero(value: int): bool {
                return value == 0;
            }
        ",
        )
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"
            import "../code/helper"

            get fun `test a branchless helper called from a test`() {
                var i = 0;
                while (i < 10) {
                    if (i == 0) {
                        expect(isZero(i)).toBeTrue();
                    } else {
                        expect(isZero(i)).toBeFalse();
                    }
                    i += 1;
                }
            }
        "#,
        )
        .build();

    let lcov_path = project.path().join("lcov.info");

    let output = project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("lcov")
        .run()
        .success();

    output
        .assert_passed(1)
        .assert_contains("LCOV file saved in lcov.info");

    let lcov_content = fs::read_to_string(&lcov_path).expect("Should read lcov.info");
    assertion().eq(
        normalize_output(lcov_content.as_str(), project.path()),
        snapbox::file!(
            "snapshots/coverage/test_coverage_drops_branches_of_excluded_test_files.lcov"
        ),
    );
}

#[test]
fn test_coverage_exports_files_with_zero_hits() {
    let project = ProjectBuilder::new("coverage-zero-hit-file")
        .contract("simple", SIMPLE_CONTRACT)
        .file(
            "code/main",
            r"
            fun used(x: int): int {
                return x + 1;
            }
        ",
        )
        .file(
            "code/unused",
            r"
            fun neverCalled(x: int): int {
                return x * 2;
            }
        ",
        )
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"
            import "../code/main"
            import "../code/unused"

            get fun `test used only`() {
                val result = used(2);
                expect(result).toEqual(3);
            }

            get fun `test unused helper reference`() {
                val result = neverCalled(10);
                expect(result).toEqual(20);
            }
        "#,
        )
        .build();

    project
        .acton()
        .test()
        .filter("test used only")
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("zero-hit-coverage.txt")
        .run()
        .success()
        .assert_passed(1)
        .assert_file_snapshot_matches(
            "zero-hit-coverage.txt",
            "integration/snapshots/coverage/test_coverage_zero_hit_file.txt",
        );

    let lcov_path = project.path().join("zero-hit-lcov.info");

    let output = project
        .acton()
        .test()
        .filter("test used only")
        .with_coverage()
        .with_coverage_format("lcov")
        .with_coverage_file("zero-hit-lcov.info")
        .run()
        .success();

    output
        .assert_passed(1)
        .assert_contains("LCOV file saved in zero-hit-lcov.info");

    let lcov_content = fs::read_to_string(&lcov_path).expect("Should read zero-hit-lcov.info");
    assertion().eq(
        normalize_output(lcov_content.as_str(), project.path()),
        snapbox::file!("snapshots/coverage/test_coverage_zero_hit_file.lcov"),
    );
}

#[test]
fn test_coverage_does_not_mark_function_closing_braces_as_executable() {
    let project = ProjectBuilder::new("coverage-no-closing-braces")
        .contract("simple", SIMPLE_CONTRACT)
        .file(
            "code/helpers",
            r"
            fun touch(x: int) {
                val doubled = x * 2;
            }

            fun neverTouched(x: int) {
                val tripled = x * 3;
            }
        ",
        )
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"
            import "../code/helpers"

            get fun `test touch`() {
                touch(5);
                expect(1).toEqual(1);
            }
        "#,
        )
        .build();

    let output = project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("no-closing-braces.txt")
        .run()
        .success();

    output.assert_passed(1);

    let report = fs::read_to_string(project.path().join("no-closing-braces.txt"))
        .expect("Should read no-closing-braces.txt");
    let normalized = normalize_output(report.as_str(), project.path());

    assert!(
        !normalized.contains("✓ | }"),
        "closing brace should not be marked as covered:\n{normalized}"
    );
    assert!(
        !normalized.contains("✗ | }"),
        "closing brace should not be marked as executable with zero hits:\n{normalized}"
    );
}

#[test]
fn test_coverage_empty_functions_snapshot() {
    let project = ProjectBuilder::new("coverage-empty-functions")
        .contract("simple", SIMPLE_CONTRACT)
        .file(
            "code/empty_functions",
            r"
            fun singleLineTouched() {}

            fun singleLineUntouched() {}

            fun multiLineTouched() {
            }

            fun multiLineUntouched() {
            }

            fun nonEmptyTouched() {
                val doubled = 2 * 2;
            }
        ",
        )
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"
            import "../code/empty_functions"

            get fun `test empty functions coverage`() {
                singleLineTouched();
                multiLineTouched();
                nonEmptyTouched();
                expect(1).toEqual(1);
            }
        "#,
        )
        .build();

    let output = project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("empty-functions-coverage.txt")
        .run()
        .success();

    output.assert_passed(1).assert_file_snapshot_matches(
        "empty-functions-coverage.txt",
        "integration/snapshots/coverage/test_coverage_empty_functions.txt",
    );

    let report = fs::read_to_string(project.path().join("empty-functions-coverage.txt"))
        .expect("Should read empty-functions-coverage.txt");
    let normalized = normalize_output(report.as_str(), project.path());

    assert!(
        !normalized.contains("✓ | }"),
        "empty function closing brace should not be marked as covered:\n{normalized}"
    );
    assert!(
        !normalized.contains("✗ | }"),
        "empty function closing brace should not be marked as executable with zero hits:\n{normalized}"
    );
}

#[test]
fn test_coverage_runtime_branch_opcodes_text_snapshot() {
    let project = ProjectBuilder::new("coverage-runtime-branches")
        .contract("simple", SIMPLE_CONTRACT)
        .file(
            "code/branches",
            r"@noinline
            fun choose(x: int): int {
                if (x > 0) {
                    return 1;
                } else {
                    return 2;
                }
            }

            fun loopToTwo(x: int): int {
                var value = x;
                while (value < 2) {
                    value += 1;
                }
                return value;
            }

            fun both(a: bool, b: bool): bool {
                return a && b;
            }

            fun either(a: bool, b: bool): bool {
                return a || b;
            }

            fun ternary(flag: bool): int {
                return flag ? 1 : 2;
            }

            fun nullableTernary(foo: int?): int {
                return foo != null ? foo : 100;
            }
        ",
        )
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"
            import "../code/branches"

            get fun `test choose positive`() {
                expect(choose(10)).toEqual(1);
            }

            get fun `test choose non positive`() {
                expect(choose(-10)).toEqual(2);
            }

            get fun `test loop enters`() {
                expect(loopToTwo(0)).toEqual(2);
            }

            get fun `test loop skips`() {
                expect(loopToTwo(3)).toEqual(3);
            }

            get fun `test both short circuits`() {
                expect(both(false, true)).toEqual(false);
                expect(both(true, true)).toEqual(true);
            }

            get fun `test either short circuits`() {
                expect(either(true, false)).toEqual(true);
                expect(either(false, false)).toEqual(false);
            }

            get fun `test ternary true and false`() {
                expect(ternary(true)).toEqual(1);
                expect(ternary(false)).toEqual(2);
            }

            get fun `test nullable ternary`() {
                expect(nullableTernary(7)).toEqual(7);
                expect(nullableTernary(null)).toEqual(100);
            }
        "#,
        )
        .build();

    let output = project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("runtime-branches.txt")
        .run()
        .success();

    output.assert_passed(8).assert_file_snapshot_matches(
        "runtime-branches.txt",
        "integration/snapshots/coverage/test_coverage_runtime_branch_opcodes.txt",
    );

    let report = fs::read_to_string(project.path().join("runtime-branches.txt"))
        .expect("Should read runtime-branches.txt");
    let normalized = normalize_output(report.as_str(), project.path());

    assert!(
        normalized.contains("branches:true="),
        "expected generic true/false branch annotations in coverage output:\n{normalized}"
    );
    let Some(nullable_ternary_line) = normalized
        .lines()
        .find(|line| line.contains("return foo != null ? foo : 100;"))
    else {
        panic!("coverage output did not contain nullable ternary line:\n{normalized}");
    };
    assert!(
        nullable_ternary_line.contains("site0") && nullable_ternary_line.contains("site1"),
        "expected nullable ternary line to keep separate branch sites:\n{nullable_ternary_line}"
    );
}

#[test]
fn test_coverage_keeps_multiple_branch_sites_on_same_line_separate() {
    let project = ProjectBuilder::new("coverage-multiple-branch-sites")
        .contract("simple", SIMPLE_CONTRACT)
        .file(
            "code/multi_branch",
            r"
            fun coalesce(foo: int?): int {
                return foo != null ? foo : 100;
            }
        ",
        )
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"
            import "../code/multi_branch"

            get fun `test nullable value`() {
                expect(coalesce(7)).toEqual(7);
            }

            get fun `test null value`() {
                expect(coalesce(null)).toEqual(100);
            }
        "#,
        )
        .build();

    let output = project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("multi-branch-sites.txt")
        .run()
        .success();

    output.assert_passed(2).assert_file_snapshot_matches(
        "multi-branch-sites.txt",
        "integration/snapshots/coverage/test_coverage_multiple_branch_sites_same_line.txt",
    );

    let report = fs::read_to_string(project.path().join("multi-branch-sites.txt"))
        .expect("Should read multi-branch-sites.txt");
    let normalized = normalize_output(report.as_str(), project.path());
    let Some(line) = normalized
        .lines()
        .find(|line| line.contains("return foo != null ? foo : 100;"))
    else {
        panic!("coverage output did not contain the multi-site line:\n{normalized}");
    };
    assert!(
        line.contains("site0") && line.contains("site1"),
        "expected separate branch sites on the same line:\n{line}"
    );

    let lcov_path = project.path().join("multi-branch-sites.lcov");
    let output = project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("lcov")
        .with_coverage_file("multi-branch-sites.lcov")
        .run()
        .success();

    output.assert_passed(2);

    let lcov_content = fs::read_to_string(&lcov_path).expect("Should read multi-branch-sites.lcov");
    let normalized_lcov = normalize_output(lcov_content.as_str(), project.path());
    assertion().eq(
        normalized_lcov.as_str(),
        snapbox::file!("snapshots/coverage/test_coverage_multiple_branch_sites_same_line.lcov"),
    );

    let branch_records = normalized_lcov
        .lines()
        .filter(|line| line.starts_with("BRDA:"))
        .count();
    assert_eq!(
        branch_records, 4,
        "expected two branch sites (four BRDA records), got:\n{normalized_lcov}"
    );
}

#[test]
fn test_counter_template_coverage_text_snapshots() {
    let project =
        build_counter_template_project("coverage-counter-template", COUNTER_TEMPLATE_TESTS);

    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("counter-template-all.txt")
        .run()
        .success()
        .assert_passed(8)
        .assert_file_snapshot_matches(
            "counter-template-all.txt",
            "integration/snapshots/coverage/test_counter_template_coverage_all.txt",
        );

    project
        .acton()
        .test()
        .filter("test unknown message")
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("counter-template-unknown-only.txt")
        .run()
        .success()
        .assert_passed(1)
        .assert_file_snapshot_matches(
            "counter-template-unknown-only.txt",
            "integration/snapshots/coverage/test_counter_template_coverage_unknown_only.txt",
        );

    project
        .acton()
        .test()
        .filter("test increase counter|test reset counter|test decrease counter")
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("counter-template-non-branch.txt")
        .run()
        .success()
        .assert_passed(5)
        .assert_file_snapshot_matches(
            "counter-template-non-branch.txt",
            "integration/snapshots/coverage/test_counter_template_coverage_non_branch.txt",
        );
}

#[test]
fn test_counter_template_split_unknown_message_branch_text_snapshots() {
    let project = build_counter_template_project(
        "coverage-counter-template-split-unknown",
        COUNTER_TEMPLATE_SPLIT_UNKNOWN_MESSAGE_TESTS,
    );

    project
        .acton()
        .test()
        .filter("test unknown message reject")
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("counter-template-reject-only.txt")
        .run()
        .success()
        .assert_passed(1)
        .assert_file_snapshot_matches(
            "counter-template-reject-only.txt",
            "integration/snapshots/coverage/test_counter_template_coverage_reject_only.txt",
        );

    project
        .acton()
        .test()
        .filter("test unknown message accept")
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("counter-template-accept-only.txt")
        .run()
        .success()
        .assert_passed(1)
        .assert_file_snapshot_matches(
            "counter-template-accept-only.txt",
            "integration/snapshots/coverage/test_counter_template_coverage_accept_only.txt",
        );
}

#[test]
fn test_coverage_empty_no_tests() {
    let project = ProjectBuilder::new("coverage-empty")
        .contract("simple", SIMPLE_CONTRACT)
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"

            // No test functions
        "#,
        )
        .build();

    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("empty-coverage.txt")
        .run()
        .failure()
        .assert_snapshot_matches(
            "integration/snapshots/coverage/test_coverage_empty_no_tests.stdout.txt",
        );

    assert!(
        !project.path().join("empty-coverage.txt").exists(),
        "coverage report should not be generated when no tests are selected"
    );
}

#[test]
fn test_coverage_text_custom_filename() {
    let project = ProjectBuilder::new("coverage-text-custom")
        .contract("simple", SIMPLE_CONTRACT)
        .file(
            "code/logic",
            r"
            fun and(a: bool, b: bool): bool {
                return a && b;
            }

            fun or(a: bool, b: bool): bool {
                return a || b;
            }
        ",
        )
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"
            import "../code/logic"

            get fun `test custom filename`() {
                val result1 = and(true, true);
                expect(result1).toEqual(true);

                val result2 = or(false, true);
                expect(result2).toEqual(true);
            }
        "#,
        )
        .build();

    let output = project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("my-custom-coverage.txt")
        .run()
        .success();

    output
        .assert_passed(1)
        .assert_contains("Text coverage file saved in my-custom-coverage.txt")
        .assert_file_exists("my-custom-coverage.txt")
        .assert_file_snapshot_matches(
            "my-custom-coverage.txt",
            "integration/snapshots/coverage/test_coverage_text_custom_filename.txt",
        );

    let default_path = project.path().join("coverage.txt");
    assert!(
        !default_path.exists(),
        "Default coverage.txt should not exist when custom filename is specified"
    );
}

#[test]
fn test_coverage_text_custom_filename_from_config() {
    let project = ProjectBuilder::new("coverage-text-custom")
        .contract("simple", SIMPLE_CONTRACT)
        .file(
            "code/logic",
            r"
            fun and(a: bool, b: bool): bool {
                return a && b;
            }

            fun or(a: bool, b: bool): bool {
                return a || b;
            }
        ",
        )
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"
            import "../code/logic"

            get fun `test custom filename`() {
                val result1 = and(true, true);
                expect(result1).toEqual(true);

                val result2 = or(false, true);
                expect(result2).toEqual(true);
            }
        "#,
        )
        .with_test_config(TestConfig {
            filter: None,
            exclude_patterns: None,
            include_patterns: None,
            reporters: None,
            debug: None,
            debug_port: None,
            backtrace: None,
            coverage: Some(true),
            coverage_format: Some("text".to_owned()),
            coverage_file: Some("my-custom-coverage.txt".to_owned()),
            junit_path: None,
            junit_merge: None,
            ..Default::default()
        })
        .build();

    let output = project.acton().test().run().success();

    output
        .assert_passed(1)
        .assert_contains("Text coverage file saved in my-custom-coverage.txt")
        .assert_file_exists("my-custom-coverage.txt")
        .assert_file_snapshot_matches(
            "my-custom-coverage.txt",
            "integration/snapshots/coverage/test_coverage_text_custom_filename.txt",
        );

    let default_path = project.path().join("coverage.txt");
    assert!(
        !default_path.exists(),
        "Default coverage.txt should not exist when custom filename is specified"
    );
}

#[test]
fn test_coverage_wrappers_are_excluded_by_default_and_can_be_included() {
    let project = build_coverage_scope_project("coverage-scope-wrappers");

    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("default-coverage.txt")
        .run()
        .success()
        .assert_passed(1)
        .assert_file_exists("default-coverage.txt")
        .assert_file_snapshot_matches(
            "default-coverage.txt",
            "integration/snapshots/coverage/test_coverage_scope_default.txt",
        );

    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_include_wrappers()
        .with_coverage_file("with-wrappers.txt")
        .run()
        .success()
        .assert_passed(1)
        .assert_file_exists("with-wrappers.txt")
        .assert_file_snapshot_matches(
            "with-wrappers.txt",
            "integration/snapshots/coverage/test_coverage_scope_with_wrappers.txt",
        )
        .assert_file_contains("with-wrappers.txt", "generated/abi/TestWrapper.tolk")
        .assert_file_contains("with-wrappers.txt", "callThroughWrapper");
}

#[test]
fn test_coverage_tests_are_excluded_by_default_and_can_be_included() {
    let project = build_coverage_scope_project("coverage-scope-tests");

    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("default-coverage.txt")
        .run()
        .success()
        .assert_passed(1)
        .assert_file_exists("default-coverage.txt")
        .assert_file_snapshot_matches(
            "default-coverage.txt",
            "integration/snapshots/coverage/test_coverage_scope_default.txt",
        );

    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_include_tests()
        .with_coverage_file("with-tests.txt")
        .run()
        .success()
        .assert_passed(1)
        .assert_file_exists("with-tests.txt")
        .assert_file_snapshot_matches(
            "with-tests.txt",
            "integration/snapshots/coverage/test_coverage_scope_with_tests.txt",
        )
        .assert_file_contains("with-tests.txt", "tests/test.test.tolk")
        .assert_file_contains("with-tests.txt", "tests/support_helpers.tolk")
        .assert_file_contains("with-tests.txt", "test coverage scope");
}

#[test]
fn test_coverage_include_wrappers_and_tests_from_config() {
    let project = ProjectBuilder::new("coverage-scope-config")
        .contract("simple", SIMPLE_CONTRACT)
        .file(
            "code/math",
            r"
            fun addOne(x: int): int {
                return x + 1;
            }
        ",
        )
        .file(
            "generated/abi/TestWrapper",
            r#"
            import "../../code/math"

            fun callThroughWrapper(x: int): int {
                return addOne(x);
            }
        "#,
        )
        .file(
            "tests/config_support_helpers",
            r"
            @noinline
            fun configValueFromTestsHelper(): int {
                return 5;
            }
        ",
        )
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"
            import "@wrappers/TestWrapper"
            import "./config_support_helpers.tolk"

            get fun `test config coverage scope`() {
                expect(callThroughWrapper(configValueFromTestsHelper())).toEqual(6);
            }
        "#,
        )
        .mapping("wrappers", "generated/abi")
        .with_test_config(TestConfig {
            coverage: Some(true),
            coverage_format: Some("text".to_owned()),
            coverage_file: Some("from-config.txt".to_owned()),
            coverage_include_wrappers: Some(true),
            coverage_include_tests: Some(true),
            ..Default::default()
        })
        .build();

    project
        .acton()
        .test()
        .run()
        .success()
        .assert_passed(1)
        .assert_file_exists("from-config.txt")
        .assert_file_snapshot_matches(
            "from-config.txt",
            "integration/snapshots/coverage/test_coverage_scope_from_config.txt",
        )
        .assert_file_contains("from-config.txt", "generated/abi/TestWrapper.tolk")
        .assert_file_contains("from-config.txt", "tests/test.test.tolk")
        .assert_file_contains("from-config.txt", "tests/config_support_helpers.tolk");
}

#[test]
fn test_coverage_text_output_write_error_is_non_zero() {
    let project = ProjectBuilder::new("coverage-text-write-error")
        .contract("simple", SIMPLE_CONTRACT)
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"

            get fun `test coverage text write error`() {
                expect(1).toEqual(1);
            }
        "#,
        )
        .build();

    let readonly_dir = project.path().join("readonly");
    fs::create_dir(&readonly_dir).expect("Create readonly dir");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&readonly_dir).unwrap().permissions();
        perms.set_mode(0o444);
        fs::set_permissions(&readonly_dir, perms).unwrap();
    }

    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("readonly/output.txt")
        .run()
        .failure()
        .assert_stderr_snapshot_matches(
            "integration/snapshots/coverage/test_coverage_text_output_write_error.stderr.txt",
        );
}

#[test]
fn test_coverage_minimum_percent_via_cli_fails_when_score_is_below_threshold() {
    let project = build_partial_coverage_project("coverage-min-percent-cli").build();

    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file("threshold.txt")
        .with_coverage_minimum_percent(65.0)
        .run()
        .failure()
        .assert_passed(1)
        .assert_snapshot_matches(
            "integration/snapshots/coverage/test_coverage_minimum_percent_via_cli.stdout.txt",
        )
        .assert_file_snapshot_matches(
            "threshold.txt",
            "integration/snapshots/coverage/test_coverage_minimum_percent_via_cli.txt",
        );
}

#[test]
fn test_coverage_minimum_percent_via_config_fails_when_score_is_below_threshold() {
    let project = build_partial_coverage_project("coverage-min-percent-config")
        .with_test_config(TestConfig {
            coverage: Some(true),
            coverage_format: Some("text".to_owned()),
            coverage_file: Some("threshold.txt".to_owned()),
            coverage_minimum_percent: Some(65.0),
            ..Default::default()
        })
        .build();

    project
        .acton()
        .test()
        .run()
        .failure()
        .assert_passed(1)
        .assert_snapshot_matches(
            "integration/snapshots/coverage/test_coverage_minimum_percent_via_config.stdout.txt",
        )
        .assert_file_snapshot_matches(
            "threshold.txt",
            "integration/snapshots/coverage/test_coverage_minimum_percent_via_config.txt",
        );
}

#[test]
fn test_coverage_minimum_percent_from_config_rejects_invalid_values() {
    let project = build_partial_coverage_project("coverage-min-percent-invalid")
        .with_test_config(TestConfig {
            coverage: Some(true),
            coverage_format: Some("text".to_owned()),
            coverage_minimum_percent: Some(101.0),
            ..Default::default()
        })
        .build();

    project
        .acton()
        .test()
        .run()
        .failure()
        .assert_stderr_snapshot_matches(
            "integration/snapshots/coverage/test_coverage_minimum_percent_invalid_config.stderr.txt",
        );
}

#[test]
fn test_coverage_lcov_output_write_error_is_non_zero() {
    let project = ProjectBuilder::new("coverage-lcov-write-error")
        .contract("simple", SIMPLE_CONTRACT)
        .test_file(
            "test",
            r#"
            import "../../lib/testing/expect"

            get fun `test coverage lcov write error`() {
                expect(1).toEqual(1);
            }
        "#,
        )
        .build();

    let readonly_dir = project.path().join("readonly");
    fs::create_dir(&readonly_dir).expect("Create readonly dir");

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&readonly_dir).unwrap().permissions();
        perms.set_mode(0o444);
        fs::set_permissions(&readonly_dir, perms).unwrap();
    }

    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("lcov")
        .with_coverage_file("readonly/output.lcov")
        .run()
        .failure()
        .assert_stderr_snapshot_matches(
            "integration/snapshots/coverage/test_coverage_lcov_output_write_error.stderr.txt",
        );
}

#[test]
fn test_coverage_text_output_creates_parent_directories() {
    let project = build_partial_coverage_project("coverage-text-nested-output").build();

    let coverage_path = "build/reports/text/output.txt";
    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("text")
        .with_coverage_file(coverage_path)
        .run()
        .success()
        .assert_contains("Text coverage file saved in build/reports/text/output.txt");

    assert!(
        project.path().join(coverage_path).exists(),
        "text coverage file should be created with missing parent dirs"
    );
}

#[test]
fn test_coverage_lcov_output_creates_parent_directories() {
    let project = build_partial_coverage_project("coverage-lcov-nested-output").build();

    let coverage_path = "build/reports/lcov/output.info";
    project
        .acton()
        .test()
        .with_coverage()
        .with_coverage_format("lcov")
        .with_coverage_file(coverage_path)
        .run()
        .success()
        .assert_contains("LCOV file saved in build/reports/lcov/output.info");

    assert!(
        project.path().join(coverage_path).exists(),
        "lcov coverage file should be created with missing parent dirs"
    );
}
