use egui::{Color32, RichText, Ui};

use crate::app::config::ServerConfig;
use crate::flags::{Flag, FlagCategory};
use crate::flags::presets;

/// لوحة إدارة الفلاغات — CRUD كامل مع دعم Presets
pub struct FlagsPanel {
    /// نموذج لفلاغ مخصص جديد
    new_flag_key:   String,
    new_flag_value: String,
    new_flag_desc:  String,
    new_flag_cat:   FlagCategory,
    /// وسيطة سيرفر جديدة
    new_server_arg: String,
    /// وسيطة JVM إضافية جديدة
    #[allow(dead_code)]
    new_jvm_arg:    String,
}

impl Default for FlagsPanel {
    fn default() -> Self {
        Self {
            new_flag_key:   String::new(),
            new_flag_value: String::new(),
            new_flag_desc:  String::new(),
            new_flag_cat:   FlagCategory::Custom,
            new_server_arg: String::new(),
            new_jvm_arg:    String::new(),
        }
    }
}

impl FlagsPanel {
    pub fn show(&mut self, ui: &mut Ui, config: &mut ServerConfig) {
        ui.heading(RichText::new("⚙ JVM Flags Engine").size(18.0).color(Color32::from_rgb(140, 180, 255)));
        ui.separator();

        // ── معاينة الأمر النهائي ──────────────────────────────────────────
        let preview = config.flags.preview_command(&config.java_exe, &config.jar_path);
        ui.collapsing("📋 Command Preview", |ui| {
            ui.add(
                egui::TextEdit::multiline(&mut preview.as_str())
                    .font(egui::TextStyle::Monospace)
                    .desired_width(f32::INFINITY)
                    .desired_rows(3)
            );
        });

        ui.add_space(8.0);

        // ── الذاكرة (Xmx/Xms) ────────────────────────────────────────────
        egui::CollapsingHeader::new(
            RichText::new("💾 Memory Configuration").strong()
        )
        .default_open(true)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Max Heap (Xmx):");
                ui.add(
                    egui::DragValue::new(&mut config.flags.memory.max_heap_mb)
                        .range(256..=65536)
                        .suffix(" MB")
                );
                ui.separator();
                ui.label("Min Heap (Xms):");
                ui.add(
                    egui::DragValue::new(&mut config.flags.memory.min_heap_mb)
                        .range(64..=config.flags.memory.max_heap_mb)
                        .suffix(" MB")
                );
            });
        });

        ui.add_space(6.0);

        // ── Preset Buttons ─────────────────────────────────────────────────
        ui.horizontal(|ui| {
            ui.label(RichText::new("Add Preset:").color(Color32::from_rgb(180, 180, 180)));
            if ui.button("+ Aikar's G1GC").clicked() {
                config.flags.add_preset(presets::aikars_flags());
            }
            if ui.button("+ ZGC (Java 21+)").clicked() {
                config.flags.add_preset(presets::zgc_flags());
            }
            if ui.button("+ Production").clicked() {
                config.flags.add_preset(presets::production_flags());
            }
        });

        ui.add_space(8.0);

        // ── قائمة FlagSets ─────────────────────────────────────────────────
        let mut toggle_set:   Option<uuid::Uuid> = None;
        let mut toggle_flag:  Option<(uuid::Uuid, uuid::Uuid)> = None;
        let mut remove_flag:  Option<(uuid::Uuid, uuid::Uuid)> = None;
        let mut remove_set:   Option<uuid::Uuid> = None;

        egui::ScrollArea::vertical()
            .id_source("flags_scroll")
            .max_height(400.0)
            .show(ui, |ui| {
                for set in &config.flags.flag_sets {
                    let set_header = format!(
                        "{} {} ({} flags)",
                        if set.enabled { "✅" } else { "☐" },
                        set.name,
                        set.flags.iter().filter(|f| f.enabled).count()
                    );

                    egui::CollapsingHeader::new(
                        RichText::new(&set_header)
                            .color(if set.enabled {
                                Color32::from_rgb(220, 220, 220)
                            } else {
                                Color32::from_rgb(100, 100, 100)
                            })
                    )
                    .id_source(set.id)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            if ui.button(if set.enabled { "Disable Set" } else { "Enable Set" }).clicked() {
                                toggle_set = Some(set.id);
                            }
                            if !set.flags.iter().all(|f| f.is_preset) {
                                if ui.button("🗑 Remove Set").clicked() {
                                    remove_set = Some(set.id);
                                }
                            }
                        });

                        ui.separator();

                        egui::Grid::new(format!("flags_grid_{}", set.id))
                            .num_columns(5)
                            .spacing([8.0, 4.0])
                            .striped(true)
                            .show(ui, |ui| {
                                ui.label(RichText::new("On").size(11.0));
                                ui.label(RichText::new("Flag").size(11.0));
                                ui.label(RichText::new("Value").size(11.0));
                                ui.label(RichText::new("Category").size(11.0));
                                ui.label(RichText::new("Actions").size(11.0));
                                ui.end_row();

                                for flag in &set.flags {
                                    let color = if flag.enabled {
                                        Color32::from_rgb(200, 240, 200)
                                    } else {
                                        Color32::from_rgb(100, 100, 100)
                                    };

                                    // Toggle checkbox
                                    let mut en = flag.enabled;
                                    if ui.checkbox(&mut en, "").changed() {
                                        toggle_flag = Some((set.id, flag.id));
                                    }

                                    // Key
                                    ui.label(
                                        RichText::new(&flag.key)
                                            .color(color)
                                            .monospace()
                                            .size(11.5)
                                    );

                                    // Value
                                    ui.label(
                                        RichText::new(flag.value.as_deref().unwrap_or("—"))
                                            .color(Color32::from_rgb(180, 220, 255))
                                            .monospace()
                                            .size(11.5)
                                    );

                                    // Category
                                    ui.label(
                                        RichText::new(flag.category.label())
                                            .size(11.0)
                                            .color(Color32::from_rgb(170, 170, 200))
                                    );

                                    // Remove (only for non-preset flags)
                                    if !flag.is_preset {
                                        if ui.small_button("🗑").on_hover_text("Remove flag").clicked() {
                                            remove_flag = Some((set.id, flag.id));
                                        }
                                    } else {
                                        ui.label(
                                            RichText::new("preset")
                                                .color(Color32::from_rgb(100, 100, 100))
                                                .size(10.0)
                                        );
                                    }

                                    ui.end_row();
                                }
                            });
                    });

                    ui.add_space(4.0);
                }
            });

        // ── فلاغ مخصص جديد ────────────────────────────────────────────────
        ui.separator();
        ui.collapsing("➕ Add Custom Flag", |ui| {
            egui::Grid::new("new_flag_form")
                .num_columns(2)
                .spacing([8.0, 6.0])
                .show(ui, |ui| {
                    ui.label("Flag Key:");
                    ui.text_edit_singleline(&mut self.new_flag_key);
                    ui.end_row();

                    ui.label("Value (optional):");
                    ui.text_edit_singleline(&mut self.new_flag_value);
                    ui.end_row();

                    ui.label("Description:");
                    ui.text_edit_singleline(&mut self.new_flag_desc);
                    ui.end_row();

                    ui.label("Category:");
                    egui::ComboBox::from_id_source("new_flag_cat")
                        .selected_text(self.new_flag_cat.label())
                        .show_ui(ui, |ui| {
                            for cat in FlagCategory::all() {
                                ui.selectable_value(
                                    &mut self.new_flag_cat,
                                    cat.clone(),
                                    cat.label()
                                );
                            }
                        });
                    ui.end_row();
                });

            if ui.button("Add Flag").clicked() && !self.new_flag_key.is_empty() {
                let val = if self.new_flag_value.is_empty() {
                    None
                } else {
                    Some(self.new_flag_value.clone())
                };
                let flag = Flag::new(
                    self.new_flag_cat.clone(),
                    self.new_flag_key.clone(),
                    val,
                    self.new_flag_desc.clone(),
                );
                config.flags.add_custom_flag(flag);
                self.new_flag_key.clear();
                self.new_flag_value.clear();
                self.new_flag_desc.clear();
            }
        });

        ui.add_space(6.0);

        // ── وسائط السيرفر ────────────────────────────────────────────────────
        ui.collapsing("📌 Server Arguments (after -jar)", |ui| {
            let mut to_remove = None;
            for (i, arg) in config.flags.server_args.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(arg).monospace().color(Color32::from_rgb(180, 220, 255)));
                    if ui.small_button("🗑").clicked() { to_remove = Some(i); }
                });
            }
            if let Some(i) = to_remove { config.flags.server_args.remove(i); }
            ui.horizontal(|ui| {
                ui.text_edit_singleline(&mut self.new_server_arg);
                if ui.button("Add").clicked() && !self.new_server_arg.is_empty() {
                    config.flags.server_args.push(self.new_server_arg.clone());
                    self.new_server_arg.clear();
                }
            });
        });

        // ── تطبيق التعديلات المعلّقة ─────────────────────────────────────────
        if let Some(id) = toggle_set {
            config.flags.toggle_set(id);
        }
        if let Some((sid, fid)) = toggle_flag {
            config.flags.toggle_flag(sid, fid);
        }
        if let Some((sid, fid)) = remove_flag {
            config.flags.remove_flag(sid, fid);
        }
        if let Some(id) = remove_set {
            config.flags.remove_set(id);
        }
    }
}
