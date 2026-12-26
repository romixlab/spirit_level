pub fn top(ui: &mut egui::Ui) {
    egui::Panel::top("top").show_inside(ui, |ui| {
        ui.label("top");
    });
}

/// egui 0.37 renamed `show_inside` to `show`, which takes a `Ui`
pub fn central(ui: &mut egui::Ui) {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.label("central");
    });
    egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(&mut *ui, |ui| {
            ui.label("reborrowed");
        });
}

pub struct Pane<'a> {
    ui: &'a mut egui::Ui,
}

impl Pane<'_> {
    pub fn draw(&mut self) {
        egui::CentralPanel::default().show(self.ui, |ui| {
            ui.label("field");
        });
    }
}

pub struct MyApp;

impl eframe::App for MyApp {
    fn ui(&mut self, ui: &mut egui::Ui) {
        ui.label("hello");
    }
}

/// A plain type named `update`: not an impl of an app trait
pub struct Other;
impl Other {
    fn update(&mut self) {}
}
