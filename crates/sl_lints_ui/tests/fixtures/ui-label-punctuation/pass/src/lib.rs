pub fn ui(ui: &mut egui::Ui) {
    let _ = ui.button("Open…");
    let _ = ui.button("Save");
    ui.label("Only tasks of these projects.");
    log("Loading...");
    ui.button(egui::Button::new("Call", "Calls the module this once."));
}

fn log(_: &str) {}
