#![forbid(unsafe_code)]
//! mesa-utils — GPU/OpenGL/Vulkan information tools.
//!
//! Commands:
//!   gpus       List DRM devices discovered via /sys/class/drm
//!   gl         OpenGL info report (glxinfo-style, via glxinfo)
//!   vulkan     Vulkan summary (via vulkaninfo --summary)
//!   icd        List Vulkan ICD driver manifests
//!   query      Collect everything and print a summary
//!   report     Full glxinfo-style text report
//!
//! GL/Vulkan data comes from the host's glxinfo/vulkaninfo binaries;
//! GPU inventory comes from sysfs — no GL context is created here.

use mesa_utils::{glxinfo_report, GpuQuery};
use std::process::ExitCode;

fn usage() -> ! {
    eprintln!("usage: mesa-utils <gpus|gl|vulkan|icd|query|report>");
    std::process::exit(2);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else { usage() };

    match cmd.as_str() {
        "gpus" => {
            let mut q = GpuQuery::default();
            let n = q.discover_gpus();
            println!("{n} GPU(s)");
            for g in &q.gpus {
                println!(
                    "{}  {}  driver={}  vram={}MB  {}",
                    g.pci_id,
                    g.name,
                    g.driver,
                    g.vram_mb,
                    g.type_str()
                );
            }
            ExitCode::SUCCESS
        }
        "gl" => {
            let q = GpuQuery::collect();
            match q.opengl {
                Some(gl) => {
                    println!(
                        "OpenGL {} ({} profile) — {}",
                        gl.version.as_string(),
                        match gl.version.profile {
                            mesa_utils::GlProfile::Core => "core",
                            mesa_utils::GlProfile::Compatibility => "compatibility",
                            mesa_utils::GlProfile::Es => "es",
                            mesa_utils::GlProfile::Unknown => "unknown",
                        },
                        gl.renderer
                    );
                    println!(
                        "vendor={} glsl={} direct={} extensions={}",
                        gl.vendor,
                        gl.glsl_version,
                        gl.direct_rendering,
                        gl.extension_count()
                    );
                    ExitCode::SUCCESS
                }
                None => {
                    eprintln!("glxinfo unavailable or failed (is DISPLAY set?)");
                    ExitCode::FAILURE
                }
            }
        }
        "vulkan" => {
            let q = GpuQuery::collect();
            match q.vulkan {
                Some(v) => {
                    println!("device: {}", v.device_name);
                    println!("driver: {} (v{})", v.vendor_name, v.driver_version);
                    println!("api: {}  discrete={}", v.api_version, v.discrete);
                    println!("instance extensions: {}", v.extensions.len());
                    ExitCode::SUCCESS
                }
                None => {
                    eprintln!("vulkaninfo unavailable or failed");
                    ExitCode::FAILURE
                }
            }
        }
        "icd" => {
            for icd in mesa_utils::discover_icds() {
                println!(
                    "{}  api={}  {}",
                    icd.name, icd.api_version, icd.library_path
                );
            }
            ExitCode::SUCCESS
        }
        "query" => {
            let q = GpuQuery::collect();
            println!("== GPUs ==");
            for g in &q.gpus {
                println!("  {} ({}) {}", g.name, g.pci_id, g.type_str());
            }
            if let Some(gl) = &q.opengl {
                println!(
                    "== OpenGL == {} {} ({} ext)",
                    gl.version.as_string(),
                    gl.renderer,
                    gl.extension_count()
                );
            }
            if let Some(v) = &q.vulkan {
                println!(
                    "== Vulkan == {} api={} ({} inst ext)",
                    v.device_name,
                    v.api_version,
                    v.extensions.len()
                );
            }
            ExitCode::SUCCESS
        }
        "report" => {
            let q = GpuQuery::collect();
            match q.opengl {
                Some(gl) => {
                    print!("{}", glxinfo_report(&gl));
                    ExitCode::SUCCESS
                }
                None => {
                    eprintln!("glxinfo unavailable or failed (is DISPLAY set?)");
                    ExitCode::FAILURE
                }
            }
        }
        _ => usage(),
    }
}
