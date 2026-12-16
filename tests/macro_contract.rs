mod common;

use std::ops::Range;
use std::time::Duration;

use common::{ProgramRunner, TargetSpec, assert_compile_fail, assert_run_ok, build_macro_program};
use lib_unknown::rand::core::random_range;

const SAMPLES: usize = 3;
const COUNT_RANGE: Range<usize> = 1..16;
const GARBAGE_RANGE: Range<usize> = 1..32;
const ZERO_CASES: &[(usize, usize)] = &[(0, 0), (0, 8), (8, 0)];
const MACRO_TIMEOUT: Duration = Duration::from_secs(300);
const HOST_SPEC: TargetSpec = TargetSpec::host("host-macro-contract");

#[cfg(target_arch = "x86")]
const HOST_ARCH: &str = "x86";
#[cfg(target_arch = "aarch64")]
const HOST_ARCH: &str = "aarch64";
#[cfg(not(any(target_arch = "x86", target_arch = "aarch64")))]
const HOST_ARCH: &str = "x86_64";

fn crate_dep(features: Option<&str>) -> String {
    let root = env!("CARGO_MANIFEST_DIR").replace('\\', "/");
    match features {
        Some(feature) => {
            format!("anti-disassembly = {{ path = \"{root}\", features = [\"{feature}\"] }}")
        }
        None => format!("anti-disassembly = {{ path = \"{root}\" }}"),
    }
}

#[test]
fn macro_positive_contract() {
    let mut runner = ProgramRunner::new(HOST_SPEC, &crate_dep(None));
    let mut cases = vec![
        (
            "all-omitted".to_string(),
            "anti_disassembly!();".to_string(),
        ),
        (
            "explicit-x86-compat".to_string(),
            "anti_disassembly!(1, 4, \"x86\");".to_string(),
        ),
        (
            "explicit-aarch64-compat".to_string(),
            "anti_disassembly!(1, 4, \"aarch64\");".to_string(),
        ),
        (
            "max-boundary".to_string(),
            format!("anti_disassembly!(count = 16, garbage = 32, arch = \"{HOST_ARCH}\");"),
        ),
    ];

    for (count, garbage) in ZERO_CASES {
        cases.push((
            format!("zero-named-count={count}-garbage={garbage}"),
            format!("anti_disassembly!(count = {count}, garbage = {garbage});"),
        ));
        cases.push((
            format!("zero-positional-count={count}-garbage={garbage}"),
            format!("anti_disassembly!({count}, {garbage}, \"{HOST_ARCH}\");"),
        ));
    }

    for sample in 0..SAMPLES {
        let count = random_range(COUNT_RANGE.clone());
        let garbage = random_range(GARBAGE_RANGE.clone());
        cases.push((
            format!("random-named-{sample}-count={count}-garbage={garbage}"),
            format!("anti_disassembly!(count = {count}, garbage = {garbage});"),
        ));

        let count = random_range(COUNT_RANGE.clone());
        let garbage = random_range(GARBAGE_RANGE.clone());
        cases.push((
            format!("random-positional-{sample}-count={count}-garbage={garbage}"),
            format!("anti_disassembly!({count}, {garbage}, \"{HOST_ARCH}\");"),
        ));

        let count = random_range(COUNT_RANGE.clone());
        let garbage = random_range(GARBAGE_RANGE.clone());
        cases.push((
            format!("random-ident-arch-{sample}-count={count}-garbage={garbage}"),
            format!("anti_disassembly!(count = {count}, garbage = {garbage}, arch = {HOST_ARCH});"),
        ));
    }

    for (case, invocation) in cases {
        let source = build_macro_program(&[&invocation]);
        let result = runner.run_main(&source, MACRO_TIMEOUT);
        assert_run_ok(&format!("macro-positive `{case}`"), &result, "13");
    }

    let mut red_zone_runner = ProgramRunner::new(HOST_SPEC, &crate_dep(Some("red-zone-safety")));
    let source = build_macro_program(&[&format!(
        "anti_disassembly!(count = 4, garbage = 8, arch = \"{HOST_ARCH}\");"
    )]);
    let result = red_zone_runner.run_main(&source, MACRO_TIMEOUT);
    assert_run_ok("macro-positive `red-zone-safety`", &result, "13");
}

#[test]
fn macro_compile_fail_contract() {
    let mut runner = ProgramRunner::new(HOST_SPEC, &crate_dep(None));
    let cases: &[(&str, &str, Option<&str>)] = &[
        (
            "unknown-arg",
            "anti_disassembly!(foo = 1);",
            Some("unknown argument `foo`"),
        ),
        (
            "duplicate-count-named",
            "anti_disassembly!(count = 1, count = 2);",
            Some("duplicate argument `count`"),
        ),
        (
            "duplicate-count-positional",
            "anti_disassembly!(1, count = 2);",
            Some("duplicate argument `count`"),
        ),
        (
            "duplicate-garbage",
            "anti_disassembly!(1, 2, garbage = 3);",
            Some("duplicate argument `garbage`"),
        ),
        (
            "duplicate-arch",
            "anti_disassembly!(arch = \"x86\", arch = \"x86_64\");",
            Some("duplicate argument `arch`"),
        ),
        (
            "too-many-positional",
            "anti_disassembly!(1, 2, \"x86\", 3);",
            Some("too many positional arguments"),
        ),
        (
            "unsupported-arch",
            "anti_disassembly!(arch = \"riscv64\");",
            Some("unsupported architecture `riscv64`"),
        ),
        (
            "bad-arch-token",
            "anti_disassembly!(arch = 386);",
            Some("expected string literal"),
        ),
        ("count-overflow", "anti_disassembly!(count = 256);", None),
        ("count-not-int", "anti_disassembly!(count = \"1\");", None),
        ("missing-value", "anti_disassembly!(count = );", None),
    ];

    for (case, invocation, expected) in cases {
        let source = build_macro_program(&[invocation]);
        let result = runner.check(&source, MACRO_TIMEOUT);
        assert_compile_fail(&format!("macro-compile-fail `{case}`"), &result, *expected);
    }
}
