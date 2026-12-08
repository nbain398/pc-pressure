//! Read-only facts about the PC, shown on the System Info screen and kept with results.

#[derive(Clone, Debug, Default)]
pub struct SystemInfo {
    pub gpu: String,
    pub graphics_api: String,
    pub driver: String,
    pub cpu: String,
    pub cpu_threads: usize,
    pub cpu_cores: Option<usize>,
    pub ram_gb: Option<f64>,
    pub os: String,
}

impl SystemInfo {
    pub fn collect(adapter: &wgpu::AdapterInfo) -> Self {
        let driver = [adapter.driver.trim(), adapter.driver_info.trim()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let mut info = Self {
            gpu: if adapter.name.is_empty() {
                "Unknown graphics card".into()
            } else {
                adapter.name.clone()
            },
            graphics_api: backend_name(adapter.backend).into(),
            driver: if driver.is_empty() {
                "Not reported".into()
            } else {
                driver
            },
            cpu: "Unknown processor".into(),
            cpu_threads: crate::bench::cpu::thread_count(),
            ..Self::default()
        };
        platform::fill(&mut info);
        info
    }

    /// Label and value pairs in display order.
    pub fn rows(&self) -> Vec<(&'static str, String)> {
        let mut rows = vec![
            ("Graphics card", self.gpu.clone()),
            ("Graphics API", self.graphics_api.clone()),
            ("Driver", self.driver.clone()),
            ("Processor", self.cpu.clone()),
        ];
        rows.push((
            "Cores / threads",
            match self.cpu_cores {
                Some(cores) => format!("{cores} cores, {} threads", self.cpu_threads),
                None => format!("{} threads", self.cpu_threads),
            },
        ));
        if let Some(ram) = self.ram_gb {
            rows.push(("Memory", format!("{ram:.0} GB")));
        }
        rows.push(("System", self.os.clone()));
        rows
    }
}

fn backend_name(backend: wgpu::Backend) -> &'static str {
    match backend {
        wgpu::Backend::Dx12 => "DirectX 12",
        wgpu::Backend::Vulkan => "Vulkan",
        wgpu::Backend::Metal => "Metal",
        wgpu::Backend::Gl => "OpenGL",
        wgpu::Backend::BrowserWebGpu => "WebGPU (browser)",
        wgpu::Backend::Noop => "None",
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod platform {
    use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

    pub fn fill(info: &mut super::SystemInfo) {
        let refresh = RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::nothing())
            .with_memory(MemoryRefreshKind::nothing().with_ram());
        let Ok(system) = System::new_with_specifics(refresh) else {
            return;
        };
        if let Some(brand) = system.cpus().first().map(|cpu| cpu.brand().trim())
            && !brand.is_empty()
        {
            info.cpu = brand.to_string();
        }
        info.cpu_cores = System::physical_core_count().ok();
        let bytes = system.total_memory();
        if bytes > 0 {
            info.ram_gb = Some(bytes as f64 / (1024.0 * 1024.0 * 1024.0));
        }
        info.os = System::long_os_version().unwrap_or_else(|_| std::env::consts::OS.into());
    }
}

/// Browsers hide most hardware details for privacy, so the web version shows less.
#[cfg(target_arch = "wasm32")]
mod platform {
    pub fn fill(info: &mut super::SystemInfo) {
        info.cpu = "Hidden by the browser".into();
        if let Some(window) = web_sys::window() {
            let threads = window.navigator().hardware_concurrency();
            if threads >= 1.0 {
                info.cpu_threads = threads as usize;
            }
        }
        info.os = "Web browser".into();
    }
}
