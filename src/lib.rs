#![forbid(unsafe_code)]
// SPDX-License-Identifier: GPL-3.0-or-later
// SigmaOS-mesa-utils - Mesa 3D Graphics Utilities component
// mesa-utils-style GPU info tools (glxinfo, glxgears equivalents),
// SigmaOS-native component's mesa-utils package.

use std::fmt;

// ============================================================================
// OPENGL INFO
// ============================================================================

/// OpenGL version info
#[derive(Debug, Clone)]
pub struct GlVersion {
    pub major: u32,
    pub minor: u32,
    pub profile: GlProfile,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlProfile {
    Compatibility,
    Core,
    Es,
    Unknown,
}

impl GlVersion {
    pub fn new(major: u32, minor: u32, profile: GlProfile) -> Self {
        Self {
            major,
            minor,
            profile,
        }
    }

    pub fn as_string(&self) -> String {
        format!("{}.{}", self.major, self.minor)
    }

    /// Whether this version supports a given feature
    pub fn supports(&self, major: u32, minor: u32) -> bool {
        self.major > major || (self.major == major && self.minor >= minor)
    }
}

/// GPU/driver info for OpenGL
#[derive(Debug, Clone)]
pub struct GlInfo {
    /// Renderer string (e.g. "AMD Radeon RX 7900 XT")
    pub renderer: String,
    /// Vendor string
    pub vendor: String,
    /// OpenGL version
    pub version: GlVersion,
    /// GLSL version
    pub glsl_version: String,
    /// Whether direct rendering is enabled
    pub direct_rendering: bool,
    /// Available extensions
    pub extensions: Vec<String>,
    /// Memory info
    pub memory: GlMemory,
}

impl GlInfo {
    /// Whether a specific extension is supported
    pub fn has_extension(&self, ext: &str) -> bool {
        self.extensions.iter().any(|e| e == ext)
    }

    /// Number of supported extensions
    pub fn extension_count(&self) -> usize {
        self.extensions.len()
    }

    /// Check if OpenGL version is at least X.Y
    pub fn gl_version_at_least(&self, major: u32, minor: u32) -> bool {
        self.version.supports(major, minor)
    }
}

/// GPU memory information
#[derive(Debug, Clone, Default)]
pub struct GlMemory {
    pub total_mb: u64,
    pub free_mb: u64,
    pub used_mb: u64,
}

impl GlMemory {
    pub fn usage_percent(&self) -> f64 {
        if self.total_mb == 0 {
            return 0.0;
        }
        self.used_mb as f64 / self.total_mb as f64 * 100.0
    }
}

// ============================================================================
// VULKAN INFO
// ============================================================================

/// Vulkan device info
#[derive(Debug, Clone)]
pub struct VulkanInfo {
    /// Device name
    pub device_name: String,
    /// Vendor name
    pub vendor_name: String,
    /// API version
    pub api_version: String,
    /// Driver version
    pub driver_version: String,
    /// Whether device is discrete
    pub discrete: bool,
    /// Available extensions
    pub extensions: Vec<String>,
    /// Queue families
    pub queue_families: u32,
    /// Max image dimension 2D
    pub max_image_dim_2d: u32,
    /// Max push constants size
    pub max_push_constants: u32,
}

impl VulkanInfo {
    pub fn has_extension(&self, ext: &str) -> bool {
        self.extensions.iter().any(|e| e == ext)
    }
}

// ============================================================================
// GPU QUERY
// ============================================================================

/// All GPU-related info
#[derive(Debug, Clone, Default)]
pub struct GpuQuery {
    pub opengl: Option<GlInfo>,
    pub vulkan: Option<VulkanInfo>,
    pub gpus: Vec<GpuDevice>,
}

/// A GPU device
#[derive(Debug, Clone)]
pub struct GpuDevice {
    pub name: String,
    pub vendor: String,
    pub pci_id: String,
    pub driver: String,
    pub vram_mb: u64,
    pub is_integrated: bool,
    pub is_discrete: bool,
}

impl GpuDevice {
    pub fn type_str(&self) -> &'static str {
        if self.is_discrete {
            "discrete"
        } else if self.is_integrated {
            "integrated"
        } else {
            "unknown"
        }
    }
}

// ============================================================================
// MESA INFO REPORT
// ============================================================================

/// Generate glxinfo-style report
pub fn glxinfo_report(info: &GlInfo) -> String {
    let mut out = String::new();
    out.push_str("name of display: :0\n");
    out.push_str("display: :0  screen: 0\n");
    out.push_str(&format!("direct rendering: {}\n", info.direct_rendering));
    out.push_str(&format!("server glx vendor string: {}\n", info.vendor));
    out.push_str(&format!("client glx vendor string: {}\n", info.vendor));
    out.push_str(&format!("OpenGL vendor string: {}\n", info.vendor));
    out.push_str(&format!("OpenGL renderer string: {}\n", info.renderer));
    out.push_str(&format!(
        "OpenGL core profile version string: {} Core Profile Context {}\n",
        info.version.as_string(),
        info.version.profile.as_str()
    ));
    out.push_str(&format!(
        "OpenGL shading language version string: {}\n",
        info.glsl_version
    ));
    out.push_str(&format!(
        "OpenGL memory info: {} MB total, {} MB free\n",
        info.memory.total_mb, info.memory.free_mb
    ));
    out.push_str(&format!(
        "{} extensions supported\n",
        info.extension_count()
    ));
    if info.extension_count() > 0 {
        out.push_str("GLX extensions:\n");
        for ext in info.extensions.iter().take(20) {
            out.push_str(&format!("  {}\n", ext));
        }
        if info.extension_count() > 20 {
            out.push_str(&format!("  ... and {} more\n", info.extension_count() - 20));
        }
    }
    out
}

impl GlProfile {
    fn as_str(&self) -> &'static str {
        match self {
            Self::Compatibility => "Compatibility",
            Self::Core => "Core",
            Self::Es => "ES",
            Self::Unknown => "Unknown",
        }
    }
}

// ============================================================================
// REAL COLLECTORS — sysfs DRM, glxinfo, vulkaninfo, ICD manifests
// ============================================================================

use std::path::PathBuf;
use std::process::Command;

/// A Vulkan ICD (Installable Client Driver) manifest entry.
#[derive(Debug, Clone)]
pub struct IcdInfo {
    /// Manifest file name (e.g. `intel_icd.json`)
    pub name: String,
    pub path: PathBuf,
    /// `library_path` from the JSON manifest
    pub library_path: String,
    /// `api_version` from the JSON manifest
    pub api_version: String,
}

/// Extract `"key": "value"` string fields from a flat JSON manifest.
fn json_str(text: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let pos = text.find(&needle)? + needle.len();
    let rest = text[pos..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

/// Scan standard Vulkan ICD directories for driver manifests.
pub fn discover_icds() -> Vec<IcdInfo> {
    let mut out = Vec::new();
    for dir in [
        "/usr/share/vulkan/icd.d",
        "/etc/vulkan/icd.d",
        "/usr/local/share/vulkan/icd.d",
    ] {
        let Ok(rd) = std::fs::read_dir(dir) else {
            continue;
        };
        for e in rd.flatten() {
            let path = e.path();
            if path.extension().is_none_or(|x| x != "json") {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            out.push(IcdInfo {
                name: e.file_name().to_string_lossy().to_string(),
                path: path.clone(),
                library_path: json_str(&text, "library_path").unwrap_or_default(),
                api_version: json_str(&text, "api_version").unwrap_or_default(),
            });
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Parse `glxinfo` output into [`GlInfo`]. Returns `None` when the output
/// lacks the mandatory OpenGL strings (e.g. indirect-only or failed run).
pub fn gl_info_from_glxinfo(text: &str) -> Option<GlInfo> {
    let field = |prefix: &str| -> Option<String> {
        text.lines()
            .find_map(|l| l.trim().strip_prefix(prefix).map(|v| v.trim().to_string()))
    };

    let vendor = field("OpenGL vendor string:")?;
    let renderer = field("OpenGL renderer string:")?;

    // Prefer the core-profile version/GLSL lines; fall back to the
    // compatibility-profile lines.
    let (version_line, profile) = if let Some(v) = field("OpenGL core profile version string:") {
        (v, GlProfile::Core)
    } else if let Some(v) = field("OpenGL ES profile version string:") {
        (v, GlProfile::Es)
    } else {
        (field("OpenGL version string:")?, GlProfile::Compatibility)
    };
    let version_token = version_line.split_whitespace().next()?;
    let mut it = version_token.split('.');
    let major: u32 = it.next()?.parse().ok()?;
    let minor: u32 = it.next().unwrap_or("0").parse().ok()?;

    let glsl_version = field("OpenGL core profile shading language version string:")
        .or_else(|| field("OpenGL shading language version string:"))
        .or_else(|| field("OpenGL ES profile shading language version string:"))
        .unwrap_or_default();

    // Extensions: the section introduced by a line that is exactly
    // "OpenGL extensions:" (not "... core profile extensions:"). Entries
    // are comma-separated GL_* names on indented lines.
    let mut extensions = Vec::new();
    let mut in_ext = false;
    for line in text.lines() {
        if line.trim() == "OpenGL extensions:" {
            in_ext = true;
            continue;
        }
        if in_ext {
            if !line.starts_with(' ') && !line.starts_with('\t') {
                break;
            }
            for tok in line.split(',') {
                let t = tok.trim();
                if t.starts_with("GL_") && !extensions.iter().any(|e| e == t) {
                    extensions.push(t.to_string());
                }
            }
        }
    }

    Some(GlInfo {
        renderer,
        vendor,
        version: GlVersion::new(major, minor, profile),
        glsl_version,
        direct_rendering: text.lines().any(|l| l.trim() == "direct rendering: Yes"),
        extensions,
        memory: GlMemory::default(),
    })
}

/// Run `glxinfo` and parse its output. `None` if the binary is missing or
/// fails (e.g. no DISPLAY).
pub fn glxinfo_info() -> Option<GlInfo> {
    let out = Command::new("glxinfo").output().ok()?;
    if !out.status.success() {
        return None;
    }
    gl_info_from_glxinfo(&String::from_utf8_lossy(&out.stdout))
}

/// Parse `vulkaninfo --summary` output, taking the first physical device.
pub fn vulkan_info_from_summary(text: &str) -> Option<VulkanInfo> {
    let field = |prefix: &str| -> Option<String> {
        text.lines().find_map(|l| {
            l.trim()
                .strip_prefix(prefix)
                .map(|v| v.trim().trim_start_matches('=').trim().to_string())
        })
    };
    let api_version = field("apiVersion")?;
    let driver_version = field("driverVersion").unwrap_or_default();
    let device_name = field("deviceName").unwrap_or_default();
    let vendor_name = field("driverName").unwrap_or_default();
    let device_type = field("deviceType").unwrap_or_default();

    // Instance extension names (VK_* lines under "Instance Extensions:").
    let mut extensions = Vec::new();
    let mut in_ext = false;
    for line in text.lines() {
        let t = line.trim();
        if t.starts_with("Instance Extensions:") {
            in_ext = true;
            continue;
        }
        if in_ext {
            if t.is_empty() {
                break;
            }
            if let Some(name) = t.split_whitespace().next() {
                if name.starts_with("VK_") {
                    extensions.push(name.to_string());
                }
            }
        }
    }

    Some(VulkanInfo {
        device_name,
        vendor_name,
        api_version,
        driver_version,
        discrete: device_type.contains("DISCRETE"),
        extensions,
        queue_families: 0,
        max_image_dim_2d: 0,
        max_push_constants: 0,
    })
}

/// Run `vulkaninfo --summary` and parse the first GPU block.
pub fn vulkaninfo_info() -> Option<VulkanInfo> {
    let out = Command::new("vulkaninfo").arg("--summary").output().ok()?;
    if !out.status.success() {
        return None;
    }
    vulkan_info_from_summary(&String::from_utf8_lossy(&out.stdout))
}

impl GpuQuery {
    /// Populate `gpus` from `/sys/class/drm`, `opengl` via `glxinfo`, and
    /// `vulkan` via `vulkaninfo --summary`. Each collector is independent;
    /// missing tools leave the corresponding field `None`.
    pub fn collect() -> Self {
        let mut q = Self::default();
        q.discover_gpus();
        q.opengl = glxinfo_info();
        q.vulkan = vulkaninfo_info();
        q
    }

    /// Discover DRM devices under `/sys/class/drm/cardN` (primary nodes
    /// only — connector/render entries are skipped). Returns the number
    /// of GPUs found.
    pub fn discover_gpus(&mut self) -> usize {
        let mut found = Vec::new();
        let Ok(rd) = std::fs::read_dir("/sys/class/drm") else {
            return 0;
        };
        for e in rd.flatten() {
            let node = e.file_name().to_string_lossy().to_string();
            // primary card nodes only: card0, card1, ... (no -DP-1 etc.)
            if !node
                .strip_prefix("card")
                .is_some_and(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_digit()))
            {
                continue;
            }
            let dev = e.path().join("device");
            let read = |f: &str| std::fs::read_to_string(dev.join(f)).ok();
            let (Some(vendor), Some(device)) = (read("vendor"), read("device")) else {
                continue;
            };
            let pci_id = format!(
                "{}:{}",
                vendor.trim().trim_start_matches("0x"),
                device.trim().trim_start_matches("0x")
            );
            let driver = std::fs::read_link(dev.join("driver"))
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
                .unwrap_or_default();
            let vram_mb = read("mem_info_vram_total")
                .and_then(|s| s.trim().parse::<u64>().ok())
                .map(|b| b / (1024 * 1024))
                .unwrap_or(0);
            let name = read("product_name")
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| format!("GPU {pci_id}"));
            let is_integrated = matches!(
                driver.as_str(),
                "i915" | "xe" | "vc4" | "msm" | "panfrost" | "lima"
            );
            let gpu = GpuDevice {
                name,
                vendor: driver.clone(),
                pci_id,
                driver,
                vram_mb,
                is_integrated,
                is_discrete: vram_mb > 0 && !is_integrated,
            };
            found.push(gpu);
        }
        found.sort_by(|a, b| a.pci_id.cmp(&b.pci_id));
        let n = found.len();
        self.gpus = found;
        n
    }
}

// ============================================================================
// ERRORS
// ============================================================================

#[derive(Debug)]
pub enum MesaError {
    NoDisplay,
    NoGpu,
    ContextFailed(String),
    DriverMissing(String),
}

impl fmt::Display for MesaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDisplay => write!(f, "no display available"),
            Self::NoGpu => write!(f, "no GPU found"),
            Self::ContextFailed(m) => write!(f, "context creation failed: {}", m),
            Self::DriverMissing(d) => write!(f, "driver missing: {}", d),
        }
    }
}
impl std::error::Error for MesaError {}

// ============================================================================
// TESTS
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gl_version() {
        let v = GlVersion::new(4, 6, GlProfile::Core);
        assert_eq!(v.as_string(), "4.6");
        assert!(v.supports(4, 5));
        assert!(v.supports(4, 6));
        assert!(!v.supports(4, 7));
        assert!(!v.supports(5, 0));
    }

    #[test]
    fn test_gl_info() {
        let info = GlInfo {
            renderer: "AMD Radeon RX 7900 XT".into(),
            vendor: "AMD".into(),
            version: GlVersion::new(4, 6, GlProfile::Core),
            glsl_version: "4.60".into(),
            direct_rendering: true,
            extensions: vec!["GL_ARB_compute_shader".into(), "GL_ARB_ray_tracing".into()],
            memory: GlMemory {
                total_mb: 20480,
                free_mb: 18000,
                used_mb: 2480,
            },
        };
        assert!(info.has_extension("GL_ARB_compute_shader"));
        assert!(!info.has_extension("GL_ARB_tessellation_shader"));
        assert_eq!(info.extension_count(), 2);
        assert!(info.gl_version_at_least(4, 6));
        assert!(!info.gl_version_at_least(4, 7));
        assert!((info.memory.usage_percent() - 12.1).abs() < 0.5);
    }

    #[test]
    fn test_glxinfo_report() {
        let info = GlInfo {
            renderer: "Intel UHD 770".into(),
            vendor: "Intel".into(),
            version: GlVersion::new(4, 6, GlProfile::Core),
            glsl_version: "4.60".into(),
            direct_rendering: true,
            extensions: vec!["GL_EXT_direct_state_access".into()],
            memory: GlMemory {
                total_mb: 512,
                free_mb: 400,
                used_mb: 112,
            },
        };
        let report = glxinfo_report(&info);
        assert!(report.contains("Intel UHD 770"));
        assert!(report.contains("4.6"));
        assert!(report.contains("direct rendering: true"));
        assert!(report.contains("512 MB total"));
    }

    #[test]
    fn test_vulkan_info() {
        let vulkan = VulkanInfo {
            device_name: "NVIDIA GeForce RTX 4090".into(),
            vendor_name: "NVIDIA".into(),
            api_version: "1.3.280".into(),
            driver_version: "535.104".into(),
            discrete: true,
            extensions: vec!["VK_KHR_ray_tracing_pipeline".into()],
            queue_families: 3,
            max_image_dim_2d: 16384,
            max_push_constants: 256,
        };
        assert!(vulkan.has_extension("VK_KHR_ray_tracing_pipeline"));
        assert!(vulkan.discrete);
    }

    #[test]
    fn test_gpu_device() {
        let gpu = GpuDevice {
            name: "AMD Radeon RX 7900 XTX".into(),
            vendor: "AMD".into(),
            pci_id: "1002:744c".into(),
            driver: "amdgpu".into(),
            vram_mb: 24576,
            is_integrated: false,
            is_discrete: true,
        };
        assert_eq!(gpu.type_str(), "discrete");
    }

    #[test]
    fn test_memory_usage() {
        let mem = GlMemory {
            total_mb: 0,
            free_mb: 0,
            used_mb: 0,
        };
        assert_eq!(mem.usage_percent(), 0.0);
    }
}
