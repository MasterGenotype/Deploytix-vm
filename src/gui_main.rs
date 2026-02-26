//! Deploytix-vm GUI — egui-based graphical wizard

#[cfg(feature = "gui")]
fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size([800.0, 600.0])
            .with_min_inner_size([640.0, 480.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Deploytix-vm",
        options,
        Box::new(|cc| Ok(Box::new(deploytix_vm::gui::DeploytixVmApp::new(cc)))),
    )
}

#[cfg(not(feature = "gui"))]
fn main() {
    eprintln!("GUI support not enabled. Rebuild with: cargo build --features gui");
    std::process::exit(1);
}
