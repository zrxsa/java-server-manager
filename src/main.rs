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

fn main() -> eframe::Result<()> {
    // ─── 1. إعداد نظام التتبع (Tracing) ────────────────────────────────────
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info"))
        )
        .with_target(false)
        .init();

    tracing::info!("Java Server Manager starting…");

    // ─── ضبط التوافق مع Windows Server و الـ Software CPU Rendering ────────
    if std::env::var("WGPU_BACKEND").is_err() {
        std::env::set_var("WGPU_BACKEND", "dx12,gl,vulkan");
    }
    if std::env::var("WGPU_POWER_PREF").is_err() {
        std::env::set_var("WGPU_POWER_PREF", "low-power");
    }

    // ─── 2. إنشاء Tokio Runtime ─────────────────────────────────────────────
    // eframe يحجز الـ main thread، لذا ننشئ الـ runtime يدوياً
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .expect("Failed to build tokio runtime");

    // ندخل context الـ runtime حتى يمكن لـ Handle::current() أن تعمل
    let _guard = rt.enter();
    let rt_handle = rt.handle().clone();

    // ─── 3. خيارات نافذة eframe ─────────────────────────────────────────────
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Java Server Manager")
            .with_inner_size([1280.0, 820.0])
            .with_min_inner_size([900.0, 600.0])
            .with_icon(load_icon()),
        follow_system_theme: false,
        hardware_acceleration: eframe::HardwareAcceleration::Preferred,
        wgpu_options: eframe::egui_wgpu::WgpuConfiguration {
            supported_backends: eframe::wgpu::Backends::all(),
            power_preference: eframe::wgpu::PowerPreference::LowPower,
            ..Default::default()
        },
        ..Default::default()
    };

    // ─── 4. تشغيل التطبيق (يحجز main thread) ───────────────────────────────
    if let Err(e) = eframe::run_native(
        "Java Server Manager",
        options,
        Box::new(move |cc| {
            Ok(Box::new(JavaServerManagerApp::new(cc, rt_handle)))
        }),
    ) {
        tracing::error!("eframe run_native error: {:?}", e);
        eprintln!("eframe run_native error: {:?}", e);
        return Err(e);
    }

    Ok(())
}

/// يحمّل أيقونة التطبيق (stub — يمكن استبداله بأيقونة حقيقية)
fn load_icon() -> egui::IconData {
    // أيقونة 32×32 شفافة كافتراضي
    egui::IconData {
        rgba:   vec![0u8; 32 * 32 * 4],
        width:  32,
        height: 32,
    }
}
