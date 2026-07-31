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
        ("Microsoft WARP (DX12 Software)", "Microsoft Basic Render Driver", "dx12", eframe::Renderer::Wgpu, eframe::HardwareAcceleration::Off),
        ("DX12 Preferred", "", "dx12", eframe::Renderer::Wgpu, eframe::HardwareAcceleration::Preferred),
        ("WGPU All Backends", "", "dx12,vulkan,gl", eframe::Renderer::Wgpu, eframe::HardwareAcceleration::Off),
        ("Glow OpenGL Software", "", "", eframe::Renderer::Glow, eframe::HardwareAcceleration::Off),
    ];

    let mut last_error = String::new();

    for (mode_name, adapter_name, backend, renderer, hw_accel) in attempts {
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
        std::env::set_var("WGPU_POWER_PREF", "low-power");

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
                power_preference: eframe::wgpu::PowerPreference::LowPower,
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
    let err_msg = format!("Failed to launch GUI after all rendering attempts:\n{}", last_error);
    tracing::error!("{}", err_msg);
    let _ = std::fs::write("crash_log.txt", &err_msg);
    show_error_box("Java Server Manager Launch Error", &err_msg);
}
