use std::ops::Range;

use super::common::{
    ProgramRunner, TIMEOUT, TargetSpec, assert_run_ok, build_direct_program, build_macro_program,
    run_generator_matrix,
};
use crate::arch::aarch64::GENERATORS;

const TARGET: &str = "aarch64-unknown-linux-gnu";
const LINKER: &str = "aarch64-linux-gnu-gcc";
const RUNNER: &str = "qemu-aarch64";
const SPEC: TargetSpec = TargetSpec {
    name: "x86_64-linux-cross-aarch64-linux-qemu",
    triple: Some(TARGET),
    linker: Some(LINKER),
    runner: Some(RUNNER),
    runner_args: &["-L", "/usr/aarch64-linux-gnu"],
    rustflags: &[],
    envs: &[],
};
const SAMPLES: usize = 4;
const COUNT_RANGE: Range<usize> = 1..16;
const GARBAGE_RANGE: Range<usize> = 1..32;
const ZERO_CASES: &[(usize, usize)] = &[(0, 0), (0, 8), (8, 0)];

#[test]
fn platform_matrix() {
    run_generator_matrix(
        SPEC,
        GENERATORS,
        SAMPLES,
        COUNT_RANGE,
        GARBAGE_RANGE,
        ZERO_CASES,
    );
}

#[test]
fn aarch64_generators_isolated_smoke() {
    if !SPEC.ensure_available() {
        return;
    }

    let mut runner = ProgramRunner::new(SPEC, "");
    for sample in 0..3 {
        for &(generate, name) in GENERATORS {
            let gadget = generate(21).to_string();
            let source = build_direct_program(&[gadget]);
            let result = runner.run_main(&source, TIMEOUT);
            let case = format!("aarch64 generator {name} sample={sample}");
            assert_run_ok(&case, &result, "13");
        }
    }
}

#[test]
fn aarch64_macro_contract() {
    if !SPEC.ensure_available() {
        return;
    }

    let root = env!("CARGO_MANIFEST_DIR").replace('\\', "/");
    let crate_dep = format!("anti-disassembly = {{ path = \"{root}\" }}");
    let mut runner = ProgramRunner::new(SPEC, &crate_dep);
    let cases = [
        ("all-omitted", "anti_disassembly!();"),
        (
            "explicit-named",
            "anti_disassembly!(count = 4, garbage = 16, arch = \"aarch64\");",
        ),
        ("explicit-positional", "anti_disassembly!(3, 12, aarch64);"),
        (
            "default-named",
            "anti_disassembly!(count = 2, garbage = 8);",
        ),
    ];
    for (case, invocation) in cases {
        let source = build_macro_program(&[invocation]);
        let result = runner.run_main(&source, TIMEOUT);
        assert_run_ok(&format!("aarch64 macro `{case}`"), &result, "13");
    }
}
