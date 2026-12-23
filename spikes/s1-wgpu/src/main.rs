// Wegwerf-Code: leeres wgpu-Fenster, nur für den RAM-Vergleich.
use eframe::egui::{self, FontData, FontDefinitions, FontFamily, FontId};
struct App(std::time::Instant, f32);
impl eframe::App for App { fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
    ui.painter().text(egui::pos2(20.0, 20.0), egui::Align2::LEFT_TOP, "Leer", FontId::proportional(14.0), egui::Color32::WHITE);
    if self.0.elapsed().as_secs_f32() > self.1 { ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close); } ui.ctx().request_repaint(); } }
fn main() -> eframe::Result {
    let secs = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(20.0);
    let o = eframe::NativeOptions { renderer: eframe::Renderer::Wgpu, viewport: egui::ViewportBuilder::default().with_inner_size([1280.0, 800.0]).with_decorations(false), ..Default::default() };
    eframe::run_native("Spotify Lite S1 wgpu", o, Box::new(move |cc| {
        let mut f = FontDefinitions::empty(); f.font_data.insert("s".into(), std::sync::Arc::new(FontData::from_owned(std::fs::read("C:/Windows/Fonts/SegUIVar.ttf")?)));
        for k in [FontFamily::Proportional, FontFamily::Monospace] { f.families.insert(k, vec!["s".into()]); } cc.egui_ctx.set_fonts(f);
        if let Some(r) = &cc.wgpu_render_state { println!("wgpu {:?}", r.adapter.get_info().backend); }
        Ok(Box::new(App(std::time::Instant::now(), secs))) })) }
