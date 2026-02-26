//! GUI application state

use crate::config::VmConfig;

/// Main GUI application
pub struct DeploytixVmApp {
    /// Current wizard step
    step: usize,
    /// Configuration being built
    config: VmConfig,
    /// Status message
    status: String,
}

impl DeploytixVmApp {
    pub fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        Self {
            step: 0,
            config: VmConfig::sample(),
            status: "Ready".to_string(),
        }
    }
}

impl eframe::App for DeploytixVmApp {
    fn update(&mut self, ctx: &eframe::egui::Context, _frame: &mut eframe::Frame) {
        eframe::egui::CentralPanel::default().show(ctx, |ui| {
            ui.heading("Deploytix-vm");
            ui.separator();

            ui.label(format!("Step {} of 5", self.step + 1));
            ui.label(&self.status);

            ui.separator();

            // Placeholder panels — to be implemented
            match self.step {
                0 => {
                    ui.label("Target & Hypervisor Selection");
                    ui.label(format!(
                        "Hypervisor: {}",
                        self.config.hypervisor.hypervisor_type
                    ));
                }
                1 => {
                    ui.label("Network Configuration");
                    ui.label(format!("Mode: {}", self.config.network.mode));
                }
                2 => {
                    ui.label("Guest VM Configuration");
                }
                3 => {
                    ui.label("Review Configuration");
                }
                4 => {
                    ui.label("Setup Progress");
                }
                _ => {}
            }

            ui.separator();
            ui.horizontal(|ui| {
                if self.step > 0 && ui.button("← Back").clicked() {
                    self.step -= 1;
                }
                if self.step < 4 && ui.button("Next →").clicked() {
                    self.step += 1;
                }
                if self.step == 3 && ui.button("Start Setup").clicked() {
                    self.status = "Running setup...".to_string();
                    self.step = 4;
                }
            });
        });
    }
}
