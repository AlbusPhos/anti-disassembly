use std::ops::Range;

use super::common::{TargetSpec, run_generator_matrix};
use crate::arch::x86_64::GENERATORS;

const TARGET: &str = "x86_64-pc-windows-gnu";
const LINKER: &str = "x86_64-w64-mingw32-gcc";
const RUNNER: &str = "wine";
const SPEC: TargetSpec = TargetSpec {
    name: "x86_64-linux-cross-windows-wine",
    triple: Some(TARGET),
    linker: Some(LINKER),
    runner: Some(RUNNER),
    runner_args: &[],
    rustflags: &[],
    envs: &[("WINEDEBUG", "-all")],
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
