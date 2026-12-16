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
mod x86_64_linux_cross_windows_wine;
#[cfg(target_os = "linux")]
mod x86_linux_cross_linux_qemu;
