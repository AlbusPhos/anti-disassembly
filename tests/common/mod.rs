#![allow(dead_code)]

use std::ops::Range;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

use lib_unknown::compiletest::{Runner, RunnerResult};
use lib_unknown::rand::core::{random_range, shuffle};
use proc_macro2::TokenStream;

pub type GeneratorEntry = (fn(usize) -> TokenStream, &'static str);

pub const BEGIN_MARKER: &str = "ANTIDIS_BEGIN";
pub const OK_PREFIX: &str = "ANTIDIS_OK:";
pub const TIMEOUT: Duration = Duration::from_secs(300);

/// 描述一个动态编译测试目标（宿主或交叉目标）。
#[derive(Clone, Copy, Debug)]
pub struct TargetSpec {
    pub name: &'static str,
    /// `None` 表示使用宿主默认目标。
    pub triple: Option<&'static str>,
    pub linker: Option<&'static str>,
    pub runner: Option<&'static str>,
    /// Extra arguments appended after `runner` in `[target.<triple>].runner`.
    pub runner_args: &'static [&'static str],
    pub rustflags: &'static [&'static str],
    pub envs: &'static [(&'static str, &'static str)],
}

impl TargetSpec {
    pub const fn host(name: &'static str) -> Self {
        Self {
            name,
            triple: None,
            linker: None,
            runner: None,
            runner_args: &[],
            rustflags: &[],
            envs: &[],
        }
    }

    pub fn cargo_config(&self) -> Option<String> {
        let triple = self.triple?;
        let mut cfg = format!("[build]\ntarget = \"{triple}\"\n\n[target.{triple}]\n");
        if let Some(linker) = self.linker {
            cfg.push_str(&format!("linker = \"{linker}\"\n"));
        }
        if let Some(runner) = self.runner
            && self.runner_args.is_empty()
        {
            cfg.push_str(&format!("runner = \"{runner}\"\n"));
        }
        if !self.rustflags.is_empty() {
            let flags = self
                .rustflags
                .iter()
                .map(|flag| format!("\"{flag}\""))
                .collect::<Vec<_>>()
                .join(", ");
            cfg.push_str(&format!("rustflags = [{flags}]\n"));
        }
        Some(cfg)
    }

    /// 检查目标标准库、linker、runner 是否可用；不可用时返回原因。
    pub fn availability(&self) -> Result<(), String> {
        if let Some(triple) = self.triple {
            let output = Command::new("rustc")
                .args(["--print", "target-libdir", "--target", triple])
                .output()
                .map_err(|e| format!("无法执行 rustc: {e}"))?;
            if !output.status.success() {
                return Err(format!("rustc 不支持目标 {triple}"));
            }
            let libdir = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !Path::new(&libdir).exists() {
                return Err(format!(
                    "目标 {triple} 标准库未安装（rustup target add {triple}）"
                ));
            }
        }
        if let Some(linker) = self.linker
            && linker != "rust-lld"
            && !command_available(linker)
        {
            return Err(format!("linker `{linker}` 不可用"));
        }
        if let Some(runner) = self.runner
            && !command_available(runner)
        {
            return Err(format!("runner `{runner}` 不可用"));
        }
        Ok(())
    }

    /// 本地缺少交叉工具时跳过；CI 环境缺少工具则直接失败，避免假绿。
    pub fn ensure_available(&self) -> bool {
        match self.availability() {
            Ok(()) => true,
            Err(reason) => {
                if std::env::var_os("CI").is_some() {
                    panic!("CI 中目标 `{}` 不可用: {reason}", self.name);
                }
                eprintln!("skip `{}`: {reason}", self.name);
                false
            }
        }
    }
}

fn command_available(cmd: &str) -> bool {
    Command::new(cmd)
        .arg("--version")
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

/// 复用一个临时 Cargo 工程执行动态测试，减少重复依赖编译。
pub struct ProgramRunner {
    runner: Runner,
    spec: TargetSpec,
}

impl ProgramRunner {
    pub fn new(spec: TargetSpec, deps: &str) -> Self {
        let mut runner = Runner::new("fn main() {}", deps);
        if let Some(config) = spec.cargo_config() {
            runner.cargo_config(config);
        }
        // `runner = [...]` arrays are concatenated when merged with user-level
        // cargo config, duplicating arguments. Pass multi-argument runners via
        // the target-specific environment variable instead.
        if let (Some(triple), Some(program)) = (spec.triple, spec.runner)
            && !spec.runner_args.is_empty()
        {
            let key = format!(
                "CARGO_TARGET_{}_RUNNER",
                triple.replace(['-', '.'], "_").to_uppercase()
            );
            let value = std::iter::once(program)
                .chain(spec.runner_args.iter().copied())
                .collect::<Vec<_>>()
                .join(" ");
            runner.env(key, value);
        }
        if !spec.envs.is_empty() {
            runner.envs(spec.envs.iter().copied());
        }
        Self { runner, spec }
    }

    pub fn spec(&self) -> &TargetSpec {
        &self.spec
    }

    /// 编译并运行程序。
    ///
    /// 带 runner（wine/qemu）时必须通过 `cargo run` 才会使用配置中的 runner；
    /// `Runner::run` 会直接执行产物，忽略 cargo runner。
    pub fn run_main(&mut self, source: &str, timeout: Duration) -> RunnerResult {
        self.runner.reset_main_code(source);
        if self.spec.runner.is_some() {
            self.runner.cargo(&["run", "--quiet"], Some(timeout))
        } else {
            self.runner.run(Some(timeout))
        }
    }

    pub fn check(&mut self, source: &str, timeout: Duration) -> RunnerResult {
        self.runner.reset_main_code(source);
        self.runner.cargo(&["check", "--quiet"], Some(timeout))
    }
}

pub fn assert_run_ok(case: &str, result: &RunnerResult, expected: &str) {
    let detail = || {
        format!(
            "case `{case}` failed: ok={} exit_code={} system_err={:?}\n--- stdout ---\n{}\n--- stderr ---\n{}",
            result.ok, result.exit_code, result.system_err, result.stdout, result.stderr
        )
    };
    assert!(
        result.ok && result.system_err.is_none() && result.exit_code == 0,
        "{}",
        detail()
    );
    assert!(
        result.stdout.contains(BEGIN_MARKER),
        "missing begin marker: {}",
        detail()
    );
    assert!(
        result.stdout.contains(&format!("{OK_PREFIX}{expected}")),
        "missing ok marker: {}",
        detail()
    );
    assert!(
        !result.stdout.contains("panicked"),
        "child process panicked: {}",
        detail()
    );
}

pub fn assert_compile_fail(case: &str, result: &RunnerResult, expected: Option<&str>) {
    let detail = || {
        format!(
            "case `{case}` unexpectedly compiled: ok={} exit_code={} system_err={:?}\n--- stdout ---\n{}\n--- stderr ---\n{}",
            result.ok, result.exit_code, result.system_err, result.stdout, result.stderr
        )
    };
    assert!(!result.ok, "{}", detail());
    if let Some(needle) = expected {
        let output = format!("{}\n{}", result.stdout, result.stderr);
        assert!(
            output.contains(needle),
            "case `{case}` stderr did not contain `{needle}`: {}",
            detail()
        );
    }
}

pub fn build_macro_program(invocations: &[&str]) -> String {
    format!(
        r#"use anti_disassembly::anti_disassembly;

fn main() {{
    println!("{BEGIN_MARKER}");
    let value = 13u64;
    {}
    println!("{OK_PREFIX}{{value}}");
}}
"#,
        invocations.join("\n    ")
    )
}

/// 生成直接调用内部 generator 表的测试程序。
pub fn build_direct_program(gadgets: &[String]) -> String {
    format!(
        r#"use std::hint::black_box;

#[inline(never)]
fn marker(value: u64) -> u64 {{
    black_box(value)
}}

#[inline(never)]
fn guarded(input: u64) -> u64 {{
    let value = marker(input);
    {}
    marker(value)
}}

fn main() {{
    println!("{BEGIN_MARKER}");
    let out = guarded(13);
    assert_eq!(out, 13);
    println!("{OK_PREFIX}{{out}}");
}}
"#,
        gadgets.join("\n    ")
    )
}

fn render_gadget(generate: fn(usize) -> TokenStream, name: &str, garbage: usize) -> String {
    let tokens = generate(garbage).to_string();
    assert!(
        tokens.contains("asm !"),
        "generator `{name}` did not emit asm!"
    );
    assert!(
        tokens.contains("target_arch"),
        "generator `{name}` did not emit target_arch cfg"
    );
    tokens
}

fn build_gadgets(generators: &[GeneratorEntry], count: usize, garbage: usize) -> Vec<String> {
    let mut order = (0..generators.len()).collect::<Vec<_>>();
    shuffle(&mut order);
    let mut gadgets = Vec::with_capacity(count);
    for i in 0..count {
        let idx = if i < order.len() {
            order[i]
        } else {
            random_range(0..generators.len())
        };
        let (generate, name) = generators[idx];
        gadgets.push(render_gadget(generate, name, garbage));
    }
    gadgets
}

/// 平台矩阵核心用例：随机 count/garbage 采样 + 固定 0 边界用例。
pub fn run_generator_matrix(
    spec: TargetSpec,
    generators: &[GeneratorEntry],
    samples: usize,
    count_range: Range<usize>,
    garbage_range: Range<usize>,
    zero_cases: &[(usize, usize)],
) {
    if !spec.ensure_available() {
        return;
    }

    let mut runner = ProgramRunner::new(spec, "");

    for sample in 0..samples {
        let count = random_range(count_range.clone());
        let garbage = random_range(garbage_range.clone());
        let gadgets = build_gadgets(generators, count, garbage);
        let source = build_direct_program(&gadgets);
        let result = runner.run_main(&source, TIMEOUT);
        let case = format!(
            "{} sample={sample} count={count} garbage={garbage}",
            spec.name
        );
        assert_run_ok(&case, &result, "13");
    }

    // 保证生成器表中的每个条目都真实编译执行，而不是只依赖随机采样命中。
    let garbage = random_range(garbage_range.clone());
    let all_gadgets = generators
        .iter()
        .map(|&(generate, name)| render_gadget(generate, name, garbage))
        .collect::<Vec<_>>();
    let source = build_direct_program(&all_gadgets);
    let result = runner.run_main(&source, TIMEOUT);
    let case = format!(
        "{} all-generators count={} garbage={garbage}",
        spec.name,
        generators.len()
    );
    assert_run_ok(&case, &result, "13");

    for &(count, garbage) in zero_cases {
        let gadgets = build_gadgets(generators, count, garbage);
        let source = build_direct_program(&gadgets);
        let result = runner.run_main(&source, TIMEOUT);
        let case = format!("{} zero-case count={count} garbage={garbage}", spec.name);
        assert_run_ok(&case, &result, "13");
    }
}
