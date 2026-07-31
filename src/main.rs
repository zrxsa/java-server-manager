// يمنع ظهور نافذة console في بيئة Release
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod console;
mod flags;
mod runner;
mod ui;
mod watchdog;
mod webhook;

use tracing_subscriber::EnvFilter;
use ui::JavaServerManagerApp;

fn show_error_box(title: &str, message: &str) {
    #[cfg(target_os = "windows")]
    {
        use std::ffi::CString;
        let c_title = CString::new(title).unwrap_or_default();
        let c_message = CString::new(message).unwrap_or_default();
        #[link(name = "user32")]
        extern "system" {
            fn MessageBoxA(
                hwnd: *mut std::ffi::c_void,
                text: *const i8,
                caption: *const i8,
                flags: u32,
            ) -> i32;
        }
        unsafe {
            MessageBoxA(
                std::ptr::null_mut(),
                c_message.as_ptr(),
                c_title.as_ptr(),
                0x10, // MB_ICONERROR
            );
        }
    }
}

/// تحميل opengl32.dll المحلي (Mesa Software OpenGL) إن وُجد في مجلد التطبيق
fn load_mesa_if_present() {
    #[cfg(target_os = "windows")]
    {
        use std::path::Path;
        if Path::new("opengl32.dll").exists() {
            tracing::info!("Found local opengl32.dll (Mesa Software OpenGL). Pre-loading software GL...");
            unsafe {
                use std::os::windows::ffi::OsStrExt;
                let wide: Vec<u16> = std::ffi::OsStr::new("opengl32.dll")
                    .encode_wide()
                    .chain(std::iter::once(0))
                    .collect();
                #[link(name = "kernel32")]
                extern "system" {
                    fn LoadLibraryW(lpLibFileName: *const u16) -> *mut std::ffi::c_void;
                }
                LoadLibraryW(wide.as_ptr());
            }
        }
    }
}

fn main() {
    // ─── 0. تسجيل أي panic في ملف crash_log.txt وإظهار صندوق خطأ ─────────────────
    std::panic::set_hook(Box::new(|info| {
        let msg = format!("PANIC: {}", info);
        tracing::error!("{}", msg);
        let _ = std::fs::write("crash_log.txt", &msg);
        show_error_box("Java Server Manager Error", &msg);
    }));

    // ─── 1. إعداد نظام التتبع (Tracing) ────────────────────────────────────
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info"))
        )
        .with_target(false)
        .init();

    tracing::info!("Java Server Manager starting…");

    // تحضير Mesa Software GL إذا كان متاحاً في مجلد التطبيق
    load_mesa_if_present();

    // ─── 2. إنشاء Tokio Runtime ─────────────────────────────────────────────
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .expect("Failed to build tokio runtime");

    let _guard = rt.enter();
    let rt_handle = rt.handle().clone();

    // ─── 3. مصفوفة المحاولات للتوافق التام مع جميع بيئات Windows Server ────────
    let attempts = vec![
        ("Glow OpenGL Software", "", "", "", eframe::Renderer::Glow, eframe::wgpu::PowerPreference::None, eframe::HardwareAcceleration::Off),
        ("Microsoft WARP (None)", "Microsoft Basic Render Driver", "dx12", "none", eframe::Renderer::Wgpu, eframe::wgpu::PowerPreference::None, eframe::HardwareAcceleration::Off),
        ("DX12 Preferred (None)", "", "dx12", "none", eframe::Renderer::Wgpu, eframe::wgpu::PowerPreference::None, eframe::HardwareAcceleration::Preferred),
        ("WGPU All Backends (None)", "", "dx12,vulkan,gl", "none", eframe::Renderer::Wgpu, eframe::wgpu::PowerPreference::None, eframe::HardwareAcceleration::Off),
    ];

    let mut last_error = String::new();

    for (mode_name, adapter_name, backend, power_pref_str, renderer, power_pref, hw_accel) in attempts {
        tracing::info!("Attempting rendering mode: {}", mode_name);

        if !adapter_name.is_empty() {
            std::env::set_var("WGPU_ADAPTER_NAME", adapter_name);
        } else {
            std::env::remove_var("WGPU_ADAPTER_NAME");
        }

        if !backend.is_empty() {
            std::env::set_var("WGPU_BACKEND", backend);
        } else {
            std::env::remove_var("WGPU_BACKEND");
        }

        if !power_pref_str.is_empty() {
            std::env::set_var("WGPU_POWER_PREF", power_pref_str);
        } else {
            std::env::remove_var("WGPU_POWER_PREF");
        }

        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_title("Java Server Manager")
                .with_inner_size([1280.0, 820.0])
                .with_min_inner_size([900.0, 600.0]),
            follow_system_theme: false,
            hardware_acceleration: hw_accel,
            renderer,
            wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
                supported_backends: eframe::wgpu::Backends::all(),
                power_preference: power_pref,
                ..Default::default()
            },
            ..Default::default()
        };

        let rt_handle_run = rt_handle.clone();
        let res = eframe::run_native(
            "Java Server Manager",
            options,
            Box::new(move |cc| {
                Ok(Box::new(JavaServerManagerApp::new(cc, rt_handle_run)))
            }),
        );

        match res {
            Ok(()) => {
                tracing::info!("App launched successfully with mode: {}", mode_name);
                return;
            }
            Err(e) => {
                let err_str = format!("[{}] {:?}", mode_name, e);
                tracing::warn!("Mode {} failed: {:?}", mode_name, e);
                last_error.push_str(&err_str);
                last_error.push('\n');
            }
        }
    }

    // إذا فشلت جميع المحاولات
    let err_msg = format!(
        "Failed to launch GUI after all rendering attempts:\n{}\n\nHint: On headless Windows Server, run: powershell ./fix-windows-server.ps1",
        last_error
    );
    tracing::error!("{}", err_msg);
    let _ = std::fs::write("crash_log.txt", &err_msg);
    show_error_box("Java Server Manager Launch Error", &err_msg);
}
