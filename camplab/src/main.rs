//! camplab: a window over `game::camp`. `cargo run -p camplab`. Buildings mode previews one
//! building on a plot; camp mode grows households on the shipped site. Both export text to
//! `camplab/exports/` (docs/plans/camp-growth.md).

use camplab::lab::{self, Land, Size};
use camplab::{
    Picture, building_export, building_ids, camp_export, grow, live, load, picture, preview,
};
use eframe::egui::{self, Color32, FontId, Pos2, Sense, Vec2};
use game::blueprint::Blueprints;
use game::camp::{Camp, CampLayout, Tuning, set_tuning};

/// The gui's bundled font, so the gui grid looks as the game will.
const FONT: &[u8] = include_bytes!("../../gui/assets/JuliaMono-Regular.ttf");
const EXPORTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/exports");

/// How a cell is drawn: a terminal's tall cell, or the gui's square 18 pt tile.
#[derive(Clone, Copy, PartialEq)]
enum Grid {
    Terminal,
    Gui,
}

impl Grid {
    fn cell(self) -> (f32, f32, FontId) {
        match self {
            Grid::Terminal => (10.0, 18.0, FontId::monospace(15.0)),
            Grid::Gui => (
                18.0,
                18.0,
                FontId::new(18.0, egui::FontFamily::Name("julia".into())),
            ),
        }
    }
}

#[derive(PartialEq)]
enum Mode {
    Buildings,
    Camp,
    Household,
}

fn colour(glyph: char) -> Color32 {
    match glyph {
        '#' => Color32::from_rgb(190, 160, 120),
        '+' | '\'' => Color32::from_rgb(230, 190, 80),
        '-' | '*' | '`' => Color32::from_rgb(170, 140, 90),
        '"' | 'g' => Color32::from_rgb(90, 150, 70),
        '~' => Color32::from_rgb(50, 90, 170),
        '@' => Color32::WHITE,
        '.' | '_' => Color32::from_rgb(130, 118, 104),
        _ => Color32::from_rgb(240, 230, 200),
    }
}

/// The ground behind a glyph: terrain gets a tint of its own so walls, grass, water and
/// open floor read apart at a glance; blank space stays the window's dark.
fn background(glyph: char) -> Color32 {
    match glyph {
        '#' => Color32::from_rgb(70, 56, 42),
        '+' | '\'' => Color32::from_rgb(88, 60, 28),
        '-' | '*' | '`' => Color32::from_rgb(58, 48, 34),
        '"' | 'g' => Color32::from_rgb(28, 54, 28),
        '~' => Color32::from_rgb(20, 40, 84),
        ' ' => Color32::from_rgb(12, 12, 14),
        '@' => Color32::from_rgb(40, 40, 40),
        '.' | '_' => Color32::from_rgb(34, 32, 30),
        _ => Color32::from_rgb(40, 36, 28),
    }
}

struct App {
    blueprints: Blueprints,
    mode: Mode,
    buildings: Vec<String>,
    sel: usize,
    seed: u64,
    cycles: usize,
    world: Option<(Camp, CampLayout)>,
    log: Vec<String>,
    grid: Grid,
    households: Vec<String>,
    household: usize,
    land: Land,
    count: usize,
    tuning: Tuning,
}

impl App {
    fn new() -> Self {
        // The window reads the live `data/`, so a building just written shows at once; only
        // the tests and their snapshots read the frozen fixtures.
        let blueprints = load(&live()).expect("data/ loads");
        Self {
            buildings: building_ids(&blueprints),
            households: lab::household_ids(&blueprints),
            household: 0,
            land: Land::plain(Size::Medium),
            count: 1,
            tuning: Tuning::SHIPPED,
            blueprints,
            mode: Mode::Camp,
            sel: 0,
            seed: 4,
            cycles: 10,
            world: None,
            log: Vec::new(),
            grid: Grid::Gui,
        }
    }

    fn draw(&self, ui: &mut egui::Ui, pic: &Picture) {
        let (cw, ch, font) = self.grid.cell();
        let size = Vec2::new(pic.width as f32 * cw, pic.height as f32 * ch);
        let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, Color32::from_rgb(12, 12, 14));
        for y in 0..pic.height {
            for x in 0..pic.width {
                let glyph = pic.glyph((x, y));
                let at = Pos2::new(
                    rect.min.x + x as f32 * cw + cw / 2.0,
                    rect.min.y + y as f32 * ch + ch / 2.0,
                );
                let cell = egui::Rect::from_min_size(
                    Pos2::new(rect.min.x + x as f32 * cw, rect.min.y + y as f32 * ch),
                    Vec2::new(cw, ch),
                );
                painter.rect_filled(cell, 0.0, background(glyph));
                painter.text(
                    at,
                    egui::Align2::CENTER_CENTER,
                    glyph,
                    font.clone(),
                    colour(glyph),
                );
            }
        }
        if let Some(p) = resp.hover_pos() {
            let v = p - rect.min;
            let glyph = pic.glyph(((v.x / cw) as i32, (v.y / ch) as i32));
            resp.on_hover_text_at_pointer(format!("{glyph} {}", pic.name(glyph)));
        }
    }

    fn write(&mut self, label: &str, text: &str) {
        let path = format!("{EXPORTS}/{label}.txt");
        let msg = match std::fs::create_dir_all(EXPORTS).and_then(|()| std::fs::write(&path, text))
        {
            Ok(()) => format!("exported camplab/exports/{label}.txt"),
            Err(err) => format!("export: {err}"),
        };
        self.log.push(msg);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("mode").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.mode, Mode::Buildings, "Buildings");
                ui.selectable_value(&mut self.mode, Mode::Camp, "Camp");
                ui.selectable_value(&mut self.mode, Mode::Household, "Household");
                ui.separator();
                ui.selectable_value(&mut self.grid, Grid::Terminal, "terminal");
                ui.selectable_value(&mut self.grid, Grid::Gui, "gui");
                ui.separator();
                ui.label("seed");
                ui.add(egui::DragValue::new(&mut self.seed));
            });
        });
        // The sliders are on every mode's window, as they weigh every building a camp raises.
        egui::Panel::right("tuning")
            .exact_size(240.0)
            .show(ui, |ui| {
                ui.heading("building choice");
                let t = &mut self.tuning;
                ui.label("best of");
                ui.add(egui::Slider::new(&mut t.best_of, 1..=12));
                ui.label("door by road");
                ui.add(egui::Slider::new(&mut t.road, 0..=30));
                ui.label("furnished");
                ui.add(egui::Slider::new(&mut t.furnished, 0..=10));
                ui.label("long penalty");
                ui.add(egui::Slider::new(&mut t.long, 0..=40));
                ui.label("front on road");
                ui.add(egui::Slider::new(&mut t.front_road, 0..=400));
                ui.label("placement score %");
                ui.add(egui::Slider::new(&mut t.placement, 0..=100));
                ui.label("tries");
                ui.add(egui::Slider::new(&mut t.tries, 1..=200));
                if ui.button("reset").clicked() {
                    *t = Tuning::SHIPPED;
                }
            });
        set_tuning(self.tuning);
        egui::Panel::bottom("log").show(ui, |ui| {
            for line in self.log.iter().rev().take(4) {
                ui.monospace(line);
            }
        });
        match self.mode {
            Mode::Buildings => self.buildings_mode(ui),
            Mode::Camp => self.camp_mode(ui),
            Mode::Household => self.household_mode(ui),
        }
    }
}

impl App {
    /// Household mode: one household on a land made to order, redrawn at every change.
    fn household_mode(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("household")
            .exact_size(200.0)
            .show(ui, |ui| {
                for (i, id) in self.households.iter().enumerate() {
                    if ui.selectable_label(self.household == i, id).clicked() {
                        self.household = i;
                    }
                }
                ui.separator();
                for size in Size::ALL {
                    ui.selectable_value(&mut self.land.size, size, size.name());
                }
                ui.checkbox(&mut self.land.rocks, "rocks");
                ui.checkbox(&mut self.land.lake, "lake");
                ui.checkbox(&mut self.land.path, "desire path");
                ui.checkbox(&mut self.land.cliff, "cliff");
                ui.horizontal(|ui| {
                    ui.label("households");
                    ui.add(egui::DragValue::new(&mut self.count).range(1..=12));
                });
                if ui.button("export").clicked()
                    && let Some(id) = self.households.get(self.household).cloned()
                {
                    match lab::household_export(
                        &self.blueprints,
                        &self.land,
                        &id,
                        self.seed,
                        self.count,
                    ) {
                        Ok(text) => self.write(&format!("household-{id}-seed{}", self.seed), &text),
                        Err(why) => self.log.push(why),
                    }
                }
            });
        egui::CentralPanel::default().show(ui, |ui| {
            let Some(id) = self.households.get(self.household) else {
                return;
            };
            match lab::lab_picture(&self.blueprints, &self.land, id, self.seed, self.count) {
                Ok((pic, grown)) => {
                    for line in grown.log.iter().filter(|line| line.contains("waits")) {
                        ui.label(line);
                    }
                    egui::ScrollArea::both().show(ui, |ui| self.draw(ui, &pic));
                }
                Err(why) => {
                    ui.label(why);
                }
            }
        });
    }

    fn buildings_mode(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("ids").exact_size(160.0).show(ui, |ui| {
            for (i, id) in self.buildings.iter().enumerate() {
                if ui.selectable_label(self.sel == i, id).clicked() {
                    self.sel = i;
                }
            }
            if ui.button("export").clicked()
                && let Some(id) = self.buildings.get(self.sel).cloned()
            {
                match building_export(&self.blueprints, &id, self.seed) {
                    Ok(text) => self.write(&format!("{id}-seed{}", self.seed), &text),
                    Err(why) => self.log.push(why),
                }
            }
        });
        egui::CentralPanel::default().show(ui, |ui| {
            let Some(id) = self.buildings.get(self.sel) else {
                return;
            };
            match preview(&self.blueprints, id, self.seed) {
                Ok(pic) => self.draw(ui, &pic),
                Err(why) => {
                    ui.label(why);
                }
            }
        });
    }

    fn camp_mode(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("grow").exact_size(200.0).show(ui, |ui| {
            ui.label("cycles");
            ui.add(egui::DragValue::new(&mut self.cycles).range(1..=60));
            if ui.button("grow").clicked() {
                match grow(&self.blueprints, self.seed, self.cycles) {
                    Ok((site, grown)) => {
                        self.log.extend(grown.log);
                        self.world = Some((site, grown.layout));
                    }
                    Err(why) => self.log.push(why),
                }
            }
            if ui.button("export").clicked() {
                match camp_export(&self.blueprints, self.seed, self.cycles) {
                    Ok(text) => {
                        self.write(&format!("camp-{}-{}", self.seed, self.cycles), &text);
                    }
                    Err(why) => self.log.push(why),
                }
            }
        });
        egui::CentralPanel::default().show(ui, |ui| {
            let Some((site, layout)) = &self.world else {
                ui.label("grow a camp");
                return;
            };
            let pic = picture(&self.blueprints, site, layout);
            egui::ScrollArea::both().show(ui, |ui| self.draw(ui, &pic));
        });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("camplab")
            .with_inner_size([1300.0, 820.0]),
        ..Default::default()
    };
    eframe::run_native(
        "camplab",
        options,
        Box::new(|cc| {
            cc.egui_ctx.add_font(egui::epaint::text::FontInsert::new(
                "julia",
                egui::FontData::from_static(FONT),
                vec![egui::epaint::text::InsertFontFamily {
                    family: egui::FontFamily::Name("julia".into()),
                    priority: egui::epaint::text::FontPriority::Highest,
                }],
            ));
            Ok(Box::new(App::new()))
        }),
    )
}
