#[path = "../../../tests/common/mod.rs"]
mod common;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod x86_64_linux;
#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
mod x86_64_macos;
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod x86_64_windows;

#[cfg(all(target_os = "linux", target_arch = "x86"))]
mod x86_linux;
#[cfg(all(target_os = "macos", target_arch = "x86"))]
mod x86_macos;
#[cfg(target_os = "windows")]
mod x86_windows;

#[cfg(target_os = "linux")]
mod aarch64_linux_cross_linux_qemu;
#[cfg(target_os = "linux")]
mod x86_64_linux_cross_windows_wine;
#[cfg(target_os = "linux")]
mod x86_linux_cross_linux_qemu;

#[cfg(target_arch = "x86_64")]
#[test]
fn x86_64_generators_isolated_smoke() {
    use common::{ProgramRunner, TIMEOUT, TargetSpec, assert_run_ok, build_direct_program};

    let mut runner = ProgramRunner::new(TargetSpec::host("x86_64-isolated-smoke"), "");
    for sample in 0..3 {
        for &(generate, name) in super::x86_64::GENERATORS {
            let gadget = generate(21).to_string();
            let source = build_direct_program(&[gadget]);
            let result = runner.run_main(&source, TIMEOUT);
            let case = format!("generator {name} sample={sample}");
            assert_run_ok(&case, &result, "13");
        }
    }
}

#[test]
fn generators_clamp_size_to_max() {
    assert_eq!(super::MAX_SIZE, 1024);
    let generators = super::x86::GENERATORS
        .iter()
        .chain(super::x86_64::GENERATORS.iter())
        .chain(super::aarch64::GENERATORS.iter());
    let max_token_len = super::MAX_SIZE * 8 + 2048;
    for &(generate, name) in generators {
        let tokens = generate(super::MAX_SIZE * 8).to_string();
        assert!(
            tokens.len() < max_token_len,
            "generator `{name}` emitted {} chars (size upper bound not enforced)",
            tokens.len()
        );
    }
}
