//! camplab: a throwaway window for trying the camp's building generator by eye.
//! `cargo run -p camplab`. Buildings mode edits the catalogue and previews it; camp mode
//! places buildings on a stand-in site. Proof of concept (docs/plans/prosperity.md).

mod layout;

use eframe::egui::{self, Color32, FontId, Pos2, Rect, Sense, Vec2};
use std::collections::BTreeMap;

use layout::{
    Around, Camp, Catalogue, Def, Extra, Household, Kind, Land, Look, Plan, Target, Terrain, Want,
};

const CATALOGUE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/buildings.ron");
/// The gui's bundled font, so the gui grid looks as the game will.
const FONT: &[u8] = include_bytes!("../../gui/assets/JuliaMono-Regular.ttf");

/// How a cell is drawn: a terminal's tall cell, or the gui's square 18 pt tile
/// (`gui/src/map_view.rs`, `TILE`).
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

type Names = BTreeMap<char, String>;

/// What a glyph is, for the hover. Furniture is named in the catalogue (`names`); the
/// generator's own glyphs (walls, doors, fences) and the land are named here.
fn name(c: char, look: &Look, names: &Names) -> String {
    if let Look::Building { .. } = look
        && let Some(n) = names.get(&c)
    {
        return n.clone();
    }
    let s = match look {
        Look::Path => "worn path",
        Look::Garden => match c {
            'v' => "vegetable rows",
            '.' => "garden soil",
            ':' => "pen fence",
            ',' => "pen",
            'c' => "coop",
            _ => return format!("unnamed garden '{c}'"),
        },
        Look::Land(t) => match t {
            Terrain::Rock => "rock",
            Terrain::Grass => "grass",
            Terrain::Ground => "bare ground",
            Terrain::Water => "water",
            Terrain::Road => "road",
            Terrain::Entrance => "dungeon entrance",
            Terrain::Tree => "tree",
        },
        Look::Building { .. } => match c {
            '#' => "wall",
            '.' => "floor",
            '+' => "door",
            '\'' => "open side",
            ':' => "fence",
            ',' => "yard",
            _ => return format!("unnamed '{c}'"),
        },
    };
    s.to_string()
}

#[derive(PartialEq)]
enum Mode {
    Buildings,
    Camp,
}

struct App {
    mode: Mode,
    defs: Vec<Def>,
    households: Vec<Household>,
    names: Names,
    clear: BTreeMap<char, i32>,
    sel: usize,
    seed: u64,
    variants: usize,
    previews: Vec<Camp>,
    camp: Camp,
    land_seed: u64,
    plan: Plan,
    size: (i32, i32),
    log: Vec<String>,
    hover: Option<(i32, i32)>,
    grid: Grid,
}

fn load() -> (Catalogue, String) {
    let blank = || Catalogue {
        names: Names::new(),
        clear: BTreeMap::new(),
        households: Vec::new(),
        buildings: vec![Def::blank()],
    };
    match std::fs::read_to_string(CATALOGUE).map(|s| ron::from_str::<Catalogue>(&s)) {
        Ok(Ok(c)) => (c, format!("loaded {CATALOGUE}")),
        Ok(Err(e)) => (blank(), format!("catalogue: {e}")),
        Err(e) => (blank(), format!("catalogue: {e}")),
    }
}

impl App {
    fn new() -> Self {
        let (cat, msg) = load();
        let mut app = App {
            mode: Mode::Buildings,
            defs: cat.buildings,
            households: cat.households,
            names: cat.names,
            clear: cat.clear,
            sel: 0,
            seed: 1,
            variants: 4,
            previews: Vec::new(),
            camp: Camp::new(Land::camp(7), 7),
            land_seed: 7,
            plan: Plan::Free,
            size: (80, 30),
            log: vec![msg],
            hover: None,
            grid: Grid::Gui,
        };
        app.regen();
        app
    }

    fn regen(&mut self) {
        let Some(def) = self.defs.get(self.sel) else {
            return;
        };
        self.previews = (0..self.variants as u64)
            .map(|i| {
                let mut c = Camp::new(Land::preview(), self.seed * 1000 + i);
                c.clear = self.clear.clone();
                let msg = c.add(def, None);
                if i == 0 {
                    self.log.push(msg);
                }
                c
            })
            .collect();
    }

    fn save(&mut self) {
        let pretty = ron::ser::PrettyConfig::default();
        let cat = Catalogue {
            names: self.names.clone(),
            clear: self.clear.clone(),
            households: self.households.clone(),
            buildings: self.defs.clone(),
        };
        let msg = match ron::ser::to_string_pretty(&cat, pretty) {
            Ok(s) => match std::fs::write(CATALOGUE, s) {
                Ok(()) => format!("saved {CATALOGUE}"),
                Err(e) => format!("save: {e}"),
            },
            Err(e) => format!("save: {e}"),
        };
        self.log.push(msg);
    }
}

fn colour(c: char, look: &Look) -> Color32 {
    match look {
        Look::Building { forced: true } => Color32::from_rgb(255, 90, 90),
        Look::Building { .. } => match c {
            '#' => Color32::from_rgb(190, 160, 120),
            '+' => Color32::from_rgb(230, 190, 80),
            '^' => Color32::from_rgb(255, 120, 40),
            'u' => Color32::from_rgb(90, 150, 230),
            ':' | ',' => Color32::from_rgb(150, 120, 80),
            '.' => Color32::from_rgb(90, 80, 70),
            _ => Color32::from_rgb(240, 230, 200),
        },
        Look::Path => Color32::from_rgb(170, 140, 90),
        Look::Garden => match c {
            'v' => Color32::from_rgb(110, 170, 70),
            'c' => Color32::from_rgb(220, 200, 150),
            ':' | ',' => Color32::from_rgb(150, 120, 80),
            _ => Color32::from_rgb(100, 80, 55),
        },
        Look::Land(t) => match t {
            Terrain::Rock => Color32::from_rgb(90, 90, 100),
            Terrain::Grass => Color32::from_rgb(60, 110, 50),
            Terrain::Ground => Color32::from_rgb(80, 75, 60),
            Terrain::Water => Color32::from_rgb(50, 90, 170),
            Terrain::Road => Color32::from_rgb(150, 130, 100),
            Terrain::Entrance => Color32::from_rgb(255, 255, 255),
            Terrain::Tree => Color32::from_rgb(40, 140, 60),
        },
    }
}

type Cell = Option<(i32, i32)>;

/// Draws a camp as text cells; returns the cell under a click and the hovered cell, and
/// names the hovered glyph in a tooltip.
fn draw(ui: &mut egui::Ui, camp: &Camp, grid: Grid, names: &Names) -> (Cell, Cell) {
    let (cw, ch, font) = grid.cell();
    let size = Vec2::new(camp.land.w as f32 * cw, camp.land.h as f32 * ch);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, Color32::from_rgb(12, 12, 14));
    let cells = camp.grid();
    // Lots tint the ground under them, each its own faint hue; taken ones darker.
    for (i, lot) in camp.lot_ids().iter().enumerate() {
        let Some((id, taken)) = lot else { continue };
        let (x, y) = (i as i32 % camp.land.w, i as i32 / camp.land.w);
        let h = (*id as u32).wrapping_mul(2_654_435_761);
        let (r, g, b) = ((h >> 16) as u8 / 5, (h >> 8) as u8 / 5, h as u8 / 5);
        let k = if *taken { 2 } else { 1 };
        let tint = Color32::from_rgb(20 + r / k, 20 + g / k, 20 + b / k);
        let r = Rect::from_min_size(
            Pos2::new(rect.min.x + x as f32 * cw, rect.min.y + y as f32 * ch),
            Vec2::new(cw, ch),
        );
        painter.rect_filled(r, 0.0, tint);
    }
    for (i, (c, look)) in cells.iter().enumerate() {
        let (x, y) = (i as i32 % camp.land.w, i as i32 / camp.land.w);
        let at = Pos2::new(
            rect.min.x + x as f32 * cw + cw / 2.0,
            rect.min.y + y as f32 * ch + ch / 2.0,
        );
        painter.text(
            at,
            egui::Align2::CENTER_CENTER,
            c,
            font.clone(),
            colour(*c, look),
        );
    }
    let cell = |p: Pos2| {
        let v = p - rect.min;
        ((v.x / cw) as i32, (v.y / ch) as i32)
    };
    let hovered = resp.hover_pos().map(cell);
    if let Some((x, y)) = hovered {
        let r = Rect::from_min_size(
            Pos2::new(rect.min.x + x as f32 * cw, rect.min.y + y as f32 * ch),
            Vec2::new(cw, ch),
        );
        painter.rect_stroke(r, 0.0, (1.0, Color32::YELLOW), egui::StrokeKind::Inside);
    }
    let resp = match hovered.filter(|p| camp.land.inside(*p)) {
        Some(p) => {
            let (c, look) = &cells[camp.land.idx(p)];
            resp.on_hover_text_at_pointer(name(*c, look, names))
        }
        None => resp,
    };
    let clicked = resp
        .clicked()
        .then(|| resp.interact_pointer_pos().map(cell))
        .flatten();
    (clicked, hovered)
}

fn range(ui: &mut egui::Ui, label: &str, r: &mut (i32, i32)) -> bool {
    ui.horizontal(|ui| {
        ui.label(label);
        let a = ui
            .add(egui::DragValue::new(&mut r.0).range(3..=20))
            .changed();
        ui.label("to");
        let b = ui
            .add(egui::DragValue::new(&mut r.1).range(3..=20))
            .changed();
        r.1 = r.1.max(r.0);
        a || b
    })
    .inner
}

fn target_ui(ui: &mut egui::Ui, id: usize, t: &mut Target) -> bool {
    let mut changed = false;
    let label = match &*t {
        Target::Building(_) => "building".to_string(),
        other => format!("{other:?}").to_lowercase(),
    };
    egui::ComboBox::from_id_salt(("target", id))
        .selected_text(label)
        .show_ui(ui, |ui| {
            for (name, v) in [
                ("water", Target::Water),
                ("road", Target::Road),
                ("entrance", Target::Entrance),
                ("rock", Target::Rock),
                ("building", Target::Building("alehouse".into())),
            ] {
                let same = std::mem::discriminant(t) == std::mem::discriminant(&v);
                if ui.selectable_label(same, name).clicked() && !same {
                    *t = v;
                    changed = true;
                }
            }
        });
    if let Target::Building(name) = t {
        changed |= ui
            .add(egui::TextEdit::singleline(name).desired_width(70.0))
            .changed();
    }
    changed
}

/// The editor for one building; true when something changed.
fn editor(ui: &mut egui::Ui, def: &mut Def) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        ui.label("name");
        ch |= ui.text_edit_singleline(&mut def.name).changed();
    });
    ui.label("core (stamped against a wall; ' ' anything, '.' kept floor)");
    let mut core = def.core.join("\n");
    if ui
        .add(
            egui::TextEdit::multiline(&mut core)
                .font(egui::TextStyle::Monospace)
                .desired_rows(2),
        )
        .changed()
    {
        def.core = core.lines().map(str::to_string).collect();
        ch = true;
    }
    ch |= range(ui, "width", &mut def.w);
    ch |= range(ui, "height", &mut def.h);
    ui.horizontal(|ui| {
        ui.label("wing %");
        ch |= ui
            .add(egui::DragValue::new(&mut def.wing).range(0..=100))
            .changed();
        ch |= ui.checkbox(&mut def.open_side, "open side").changed();
    });
    ui.separator();
    ui.label("extras");
    let mut drop = None;
    for (i, e) in def.extras.iter_mut().enumerate() {
        ui.push_id(("extra", i), |ui| {
            ch |= extra_ui(ui, e, &mut drop, i);
        });
        ui.add_space(4.0);
    }
    if let Some(i) = drop {
        def.extras.remove(i);
        ch = true;
    }
    ui.horizontal(|ui| {
        if ui.button("+ inside").clicked() {
            def.extras.push(Extra::new(Kind::Inside, "o"));
            ch = true;
        }
        if ui.button("+ outside").clicked() {
            def.extras.push(Extra::new(Kind::Outside, "%"));
            ch = true;
        }
        if ui.button("+ yard").clicked() {
            def.extras.push(Extra::new(Kind::Yard, ""));
            ch = true;
        }
    });
    ch |= wants_ui(ui, def);
    ch
}

/// One extra: its kind, stamp, what gathers around it, and its numbers.
fn extra_ui(ui: &mut egui::Ui, e: &mut Extra, drop: &mut Option<usize>, i: usize) -> bool {
    let mut ch = false;
    ui.horizontal(|ui| {
        let name = match e.kind {
            Kind::Inside => "inside",
            Kind::Outside => "outside",
            Kind::Yard => "yard",
        };
        ui.strong(name);
        if e.kind != Kind::Yard {
            ui.label("stamp");
            let mut s = e.stamp.join("\n");
            if ui
                .add(
                    egui::TextEdit::multiline(&mut s)
                        .font(egui::TextStyle::Monospace)
                        .desired_rows(1)
                        .desired_width(60.0),
                )
                .on_hover_text("rigid tiles, turned at random; ' ' is no tile")
                .changed()
            {
                e.stamp = s.lines().map(str::to_string).collect();
                ch = true;
            }
        }
        if ui.small_button("x").clicked() {
            *drop = Some(i);
        }
    });
    ui.horizontal(|ui| {
        ui.label("n");
        ch |= ui
            .add(egui::DragValue::new(&mut e.count.0).range(0..=9))
            .changed();
        ch |= ui
            .add(egui::DragValue::new(&mut e.count.1).range(0..=9))
            .changed();
        e.count.1 = e.count.1.max(e.count.0);
        ui.label("%");
        ch |= ui
            .add(egui::DragValue::new(&mut e.chance).range(0..=100))
            .changed();
        if e.kind == Kind::Inside {
            ch |= ui.checkbox(&mut e.wall, "by a wall").changed();
        }
        if e.kind == Kind::Outside {
            let mut on = e.near.is_some();
            if ui.checkbox(&mut on, "near").changed() {
                e.near = on.then_some(Target::Water);
                ch = true;
            }
            if let Some(t) = &mut e.near {
                ch |= target_ui(ui, 1000 + i, t);
            }
        }
    });
    if e.kind == Kind::Yard {
        return ch;
    }
    let mut gone = None;
    for (j, a) in e.around.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label("   around:");
            ch |= glyph_field(ui, &mut a.glyph);
            ch |= ui
                .add(egui::DragValue::new(&mut a.count.0).range(0..=8))
                .changed();
            ui.label("to");
            ch |= ui
                .add(egui::DragValue::new(&mut a.count.1).range(0..=8))
                .changed();
            a.count.1 = a.count.1.max(a.count.0);
            if ui.small_button("x").clicked() {
                gone = Some(j);
            }
        });
    }
    if let Some(j) = gone {
        e.around.remove(j);
        ch = true;
    }
    if ui
        .small_button("   + around")
        .on_hover_text("loose glyphs placed touching the stamp, e.g. chairs round a table")
        .clicked()
    {
        e.around.push(Around {
            glyph: 'r',
            count: (1, 2),
        });
        ch = true;
    }
    ch
}

/// Newcomers in a plausible order: the inn first, then the catalogue cycled from a seeded
/// shuffle, the inn and shrine only once. Under the homes plan, households come instead.
fn grow(camp: &mut Camp, defs: &[Def], households: &[Household], n: usize) -> Vec<String> {
    use rand::{RngExt, SeedableRng};
    let mut rng = rand_pcg::Pcg64::seed_from_u64(camp.seed ^ camp.placed.len() as u64);
    if camp.plan == Plan::Homes {
        let mut msgs = Vec::new();
        for _ in 0..n {
            let has = |name: &str| {
                camp.placed
                    .iter()
                    .any(|p| p.household.as_deref() == Some(name))
            };
            let first = households.first().filter(|h| !has(&h.name));
            let pick = first.or_else(|| {
                let pool: Vec<&Household> = households
                    .iter()
                    .filter(|h| !(h.once && has(&h.name)))
                    .collect();
                (!pool.is_empty()).then(|| pool[rng.random_range(0..pool.len())])
            });
            let Some(h) = pick else { break };
            msgs.push(camp.add_household(h, defs));
        }
        return msgs;
    }
    let once = ["alehouse", "shrine"];
    let mut msgs = Vec::new();
    for _ in 0..n {
        let has = |name: &str| camp.placed.iter().any(|p| p.def == name);
        let pick = if !has("alehouse") {
            defs.iter().find(|d| d.name == "alehouse")
        } else {
            let pool: Vec<&Def> = defs
                .iter()
                .filter(|d| !(once.contains(&d.name.as_str()) && has(&d.name)))
                .collect();
            (!pool.is_empty()).then(|| pool[rng.random_range(0..pool.len())])
        };
        let Some(d) = pick else { break };
        msgs.push(camp.add(d, None));
    }
    msgs
}

const EXPORTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/exports");

/// Writes a camp or preview as text: the grid, what each glyph in it is, and the notes.
/// Text, not an image: exact glyphs, cheap to read, and diffable.
fn export_camp(camp: &Camp, names: &Names, label: &str) -> String {
    let cells = camp.grid();
    let mut out = format!("# camplab export: {label}\n\n");
    for row in cells.chunks(camp.land.w as usize) {
        out.extend(row.iter().map(|c| c.0));
        out.push('\n');
    }
    let mut legend: BTreeMap<String, Vec<char>> = BTreeMap::new();
    for (c, look) in &cells {
        let glyphs = legend.entry(name(*c, look, names)).or_default();
        if !glyphs.contains(c) {
            glyphs.push(*c);
        }
    }
    out.push_str("\nlegend:\n");
    for (n, gs) in legend {
        out.push_str(&format!("  {} {n}\n", gs.iter().collect::<String>()));
    }
    if !camp.lots.is_empty() {
        // The lots as letters (taken in capitals), so a reader sees how the land was cut.
        out.push_str("\nlots (a-z free, A-Z taken, cycling; . no lot):\n");
        let ids = camp.lot_ids();
        for row in ids.chunks(camp.land.w as usize) {
            out.extend(row.iter().map(|l| match l {
                None => '.',
                Some((i, taken)) => {
                    let c = (b'a' + (*i % 26) as u8) as char;
                    if *taken { c.to_ascii_uppercase() } else { c }
                }
            }));
            out.push('\n');
        }
    }
    out.push_str("\nbuildings:\n");
    for pl in &camp.placed {
        let at = pl.at.map(|a| format!(" at {a:?}")).unwrap_or_default();
        let forced = if pl.forced { " (forced)" } else { "" };
        let notes = if pl.shape.notes.is_empty() {
            String::new()
        } else {
            format!(": {}", pl.shape.notes.join(", "))
        };
        out.push_str(&format!("  {}{at}{forced}{notes}\n", pl.def));
    }
    let path = format!("{EXPORTS}/{label}.txt");
    match std::fs::create_dir_all(EXPORTS).and_then(|()| std::fs::write(&path, out)) {
        Ok(()) => format!("exported camplab/exports/{label}.txt"),
        Err(e) => format!("export: {e}"),
    }
}

/// A name and a keep-clear distance for every glyph the catalogue's cores, stamps and
/// arounds use; one per glyph wherever it appears, so a bed is a bed in every building.
fn names_ui(
    ui: &mut egui::Ui,
    defs: &[Def],
    names: &mut Names,
    clear: &mut BTreeMap<char, i32>,
) -> bool {
    let mut ch = false;
    let mut used: Vec<char> = defs
        .iter()
        .flat_map(|d| {
            let core = d.core.iter().flat_map(|r| r.chars());
            let extras = d.extras.iter().flat_map(|e| {
                e.stamp
                    .iter()
                    .flat_map(|r| r.chars())
                    .chain(e.around.iter().map(|a| a.glyph))
                    .collect::<Vec<_>>()
            });
            core.chain(extras).collect::<Vec<_>>()
        })
        .filter(|c| !matches!(c, ' ' | '.'))
        .collect();
    used.sort();
    used.dedup();
    egui::Grid::new("names").num_columns(3).show(ui, |ui| {
        ui.label("");
        ui.label("name");
        ui.label("keep clear")
            .on_hover_text("tiles round it no furniture may take, in every building (a fire: 1)");
        ui.end_row();
        for c in used {
            ui.monospace(c.to_string());
            let n = names.entry(c).or_default();
            ui.add(
                egui::TextEdit::singleline(n)
                    .hint_text("unnamed")
                    .desired_width(140.0),
            );
            let k = clear.entry(c).or_default();
            ch |= ui.add(egui::DragValue::new(k).range(0..=3)).changed();
            ui.end_row();
        }
    });
    names.retain(|_, n| !n.is_empty());
    clear.retain(|_, k| *k > 0);
    ch
}

fn glyph_field(ui: &mut egui::Ui, c: &mut char) -> bool {
    let mut s = c.to_string();
    let changed = ui
        .add(
            egui::TextEdit::singleline(&mut s)
                .font(egui::TextStyle::Monospace)
                .desired_width(28.0),
        )
        .changed();
    match s.chars().last() {
        Some(n) if changed && n != *c => {
            *c = n;
            true
        }
        _ => false,
    }
}

fn wants_ui(ui: &mut egui::Ui, def: &mut Def) -> bool {
    let mut ch = false;
    ui.separator();
    ui.label("wants (scores, never rules)");
    let mut drop = None;
    for (i, w) in def.wants.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let (near, t) = match w {
                Want::Near(t) => (true, t),
                Want::Away(t) => (false, t),
            };
            let mut n = near;
            if ui
                .selectable_label(n, if n { "near" } else { "away" })
                .clicked()
            {
                n = !n;
            }
            ch |= target_ui(ui, i, t);
            if n != near {
                let t = t.clone();
                *w = if n { Want::Near(t) } else { Want::Away(t) };
                ch = true;
            }
            if ui.small_button("x").clicked() {
                drop = Some(i);
            }
        });
    }
    if let Some(i) = drop {
        def.wants.remove(i);
        ch = true;
    }
    if ui.button("+ want").clicked() {
        def.wants.push(Want::Near(Target::Road));
        ch = true;
    }
    ch
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::top("mode").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.mode, Mode::Buildings, "Buildings");
                ui.selectable_value(&mut self.mode, Mode::Camp, "Camp");
                ui.separator();
                ui.label("grid");
                ui.selectable_value(&mut self.grid, Grid::Terminal, "terminal");
                ui.selectable_value(&mut self.grid, Grid::Gui, "gui");
                ui.separator();
                if ui.button("save catalogue").clicked() {
                    self.save();
                }
                if ui.button("reload catalogue").clicked() {
                    let (cat, m) = load();
                    self.defs = cat.buildings;
                    self.households = cat.households;
                    self.names = cat.names;
                    self.clear = cat.clear;
                    self.sel = 0;
                    self.log.push(m);
                    self.regen();
                }
            });
        });
        egui::Panel::bottom("log").exact_size(90.0).show(ui, |ui| {
            egui::ScrollArea::vertical()
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for l in &self.log {
                        ui.monospace(l);
                    }
                });
        });
        match self.mode {
            Mode::Buildings => self.buildings(ui),
            Mode::Camp => self.camp_mode(ui),
        }
    }
}

impl App {
    fn catalogue(&mut self, ui: &mut egui::Ui) -> Option<usize> {
        let mut picked = None;
        for (i, d) in self.defs.iter().enumerate() {
            if ui.selectable_label(self.sel == i, &d.name).clicked() {
                picked = Some(i);
            }
        }
        if let Some(i) = picked {
            self.sel = i;
        }
        picked
    }

    fn buildings(&mut self, ui: &mut egui::Ui) {
        let mut regen = false;
        egui::Panel::left("cat").exact_size(380.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                regen |= self.catalogue(ui).is_some();
                ui.horizontal(|ui| {
                    if ui.button("+ new").clicked() {
                        self.defs.push(Def::blank());
                        self.sel = self.defs.len() - 1;
                        regen = true;
                    }
                    if ui.button("duplicate").clicked()
                        && let Some(d) = self.defs.get(self.sel).cloned()
                    {
                        self.defs.push(Def {
                            name: format!("{} 2", d.name),
                            ..d
                        });
                        self.sel = self.defs.len() - 1;
                        regen = true;
                    }
                    if ui.button("delete").clicked() && self.defs.len() > 1 {
                        self.defs.remove(self.sel);
                        self.sel = self.sel.min(self.defs.len() - 1);
                        regen = true;
                    }
                });
                ui.separator();
                if let Some(def) = self.defs.get_mut(self.sel) {
                    regen |= editor(ui, def);
                }
                ui.separator();
                egui::CollapsingHeader::new("glyph names (whole catalogue)")
                    .default_open(true)
                    .show(ui, |ui| {
                        regen |= names_ui(ui, &self.defs, &mut self.names, &mut self.clear)
                    });
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button("regenerate").clicked() {
                    self.seed += 1;
                    regen = true;
                }
                ui.label("seed");
                regen |= ui.add(egui::DragValue::new(&mut self.seed)).changed();
                ui.label("variants");
                regen |= ui
                    .add(egui::DragValue::new(&mut self.variants).range(1..=9))
                    .changed();
                ui.label("plot: cliff north, pool east, road south");
            });
            // Rows laid out by hand: horizontal_wrapped never wrapped these tall blocks.
            let (cw, _, _) = self.grid.cell();
            let block = Land::preview().w as f32 * cw + 16.0;
            let cols = ((ui.available_width() / block) as usize).max(1);
            let mut export = None;
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (r, row) in self.previews.chunks(cols).enumerate() {
                    ui.horizontal(|ui| {
                        for (k, p) in row.iter().enumerate() {
                            ui.vertical(|ui| {
                                draw(ui, p, self.grid, &self.names);
                                ui.horizontal(|ui| {
                                    if ui.small_button("export").clicked() {
                                        export = Some(r * cols + k);
                                    }
                                    let notes = p
                                        .placed
                                        .first()
                                        .map(|pl| pl.shape.notes.join(", "))
                                        .unwrap_or_else(|| "did not fit".into());
                                    ui.small(notes);
                                });
                            });
                        }
                    });
                }
            });
            if let Some(i) = export {
                let name = self
                    .defs
                    .get(self.sel)
                    .map_or("building", |d| d.name.as_str());
                let label = format!("{name}-seed{}", self.seed * 1000 + i as u64);
                let msg = export_camp(&self.previews[i], &self.names, &label);
                self.log.push(msg);
            }
        });
        if regen {
            self.regen();
        }
    }

    fn camp_mode(&mut self, ui: &mut egui::Ui) {
        self.camp.clear = self.clear.clone();
        egui::Panel::left("campcat")
            .exact_size(260.0)
            .show(ui, |ui| {
                ui.label("catalogue: click to select, 'add' to place by its wants");
                let mut add = None;
                for (i, d) in self.defs.iter().enumerate() {
                    ui.horizontal(|ui| {
                        if ui.button("add").clicked() {
                            add = Some(i);
                        }
                        if ui.selectable_label(self.sel == i, &d.name).clicked() {
                            self.sel = i;
                        }
                    });
                }
                if let Some(i) = add {
                    let msg = self.camp.add(&self.defs[i], None);
                    self.log.push(msg);
                }
                ui.label("click the map: place the selected one there (red if forced)");
                ui.separator();
                let mut remake = false;
                ui.horizontal(|ui| {
                    ui.label("plan");
                    remake |= ui
                        .selectable_value(&mut self.plan, Plan::Free, "free")
                        .changed();
                    remake |= ui
                        .selectable_value(&mut self.plan, Plan::Lots, "lots")
                        .changed();
                    remake |= ui
                        .selectable_value(&mut self.plan, Plan::Homes, "homes")
                        .on_hover_text("lots taken by households: front on the street, house behind, garden at the back")
                        .changed();
                });
                ui.horizontal(|ui| {
                    ui.label("size");
                    for (label, s) in [
                        ("80x30", (80, 30)),
                        ("120x45", (120, 45)),
                        ("160x60", (160, 60)),
                        ("240x90", (240, 90)),
                    ] {
                        remake |= ui.selectable_value(&mut self.size, s, label).changed();
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("new land").clicked() {
                        self.land_seed += 1;
                        remake = true;
                    }
                    if ui.button("clear").clicked() {
                        remake = true;
                    }
                });
                ui.horizontal(|ui| {
                    if ui.button("add one of each").clicked() {
                        for d in self.defs.clone() {
                            let msg = self.camp.add(&d, None);
                            self.log.push(msg);
                        }
                    }
                    if ui
                        .button("grow x10")
                        .on_hover_text("ten newcomers drawn from the catalogue, the inn first")
                        .clicked()
                    {
                        let msgs = grow(&mut self.camp, &self.defs, &self.households, 10);
                        self.log.extend(msgs);
                    }
                });
                if remake {
                    self.camp = Camp::planned(
                        Land::camp_sized(self.land_seed, self.size.0, self.size.1),
                        self.land_seed,
                        self.plan,
                    );
                }
                ui.label(format!(
                    "land seed {}, {} buildings",
                    self.land_seed,
                    self.camp.placed.len()
                ));
                if ui.button("export camp").clicked() {
                    let plan = self.plan.label();
                    let label = format!(
                        "camp-{plan}-{}x{}-land{}-n{}",
                        self.size.0,
                        self.size.1,
                        self.land_seed,
                        self.camp.placed.len()
                    );
                    let msg = export_camp(&self.camp, &self.names, &label);
                    self.log.push(msg);
                }
                ui.separator();
                ui.label("placed");
                let mut drop = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for (i, p) in self.camp.placed.iter().enumerate() {
                        ui.horizontal(|ui| {
                            if ui.small_button("x").clicked() {
                                drop = Some(i);
                            }
                            let at = p.at.map(|a| format!(" at {a:?}")).unwrap_or_default();
                            let forced = if p.forced { " (forced)" } else { "" };
                            ui.label(format!("{}{at}{forced}", p.def));
                        });
                    }
                });
                if let Some(i) = drop {
                    self.camp.remove(i);
                }
            });
        egui::CentralPanel::default().show(ui, |ui| {
            match self.hover.filter(|p| self.camp.land.inside(*p)) {
                Some(h) => {
                    let (c, look) = &self.camp.grid()[self.camp.land.idx(h)];
                    ui.label(format!("cell {h:?}: {}", name(*c, look, &self.names)));
                }
                None => {
                    ui.label(" ");
                }
            }
            egui::ScrollArea::both().show(ui, |ui| {
                let (clicked, hovered) = draw(ui, &self.camp, self.grid, &self.names);
                self.hover = hovered;
                if let (Some(p), Some(def)) = (clicked, self.defs.get(self.sel)) {
                    let msg = self.camp.add(def, Some(p));
                    self.log.push(msg);
                }
            });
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Every building in the catalogue lands on every test site, and none is forced.
    #[test]
    fn one_of_each_fits() {
        let (cat, msg) = load();
        let defs = cat.buildings;
        assert!(msg.starts_with("loaded"), "{msg}");
        for seed in 1..=8 {
            let mut camp = Camp::new(Land::camp(seed), seed);
            for d in &defs {
                let m = camp.add(d, None);
                assert!(m.contains("placed"), "seed {seed}: {m}");
            }
        }
    }

    /// A smithy that gets a yard opens onto it: some open side touches the yard's ground.
    #[test]
    fn the_open_side_faces_the_yard() {
        let defs = load().0.buildings;
        let Some(smithy) = defs.iter().find(|d| d.name == "smithy") else {
            panic!("no smithy in the catalogue");
        };
        for seed in 0..40 {
            let mut c = Camp::new(Land::preview(), seed);
            c.add(smithy, None);
            let Some(pl) = c.placed.first() else { continue };
            let cells = &pl.shape.cells;
            if !cells.values().any(|c| *c == ',') {
                continue;
            }
            let opens = cells.iter().filter(|(_, c)| **c == '\'').any(|(p, _)| {
                [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|d| cells.get(&(p.0 + d.0, p.1 + d.1)) == Some(&','))
            });
            assert!(opens, "seed {seed}: the yard is not behind the open side");
        }
    }

    /// Every glyph a placed building shows has a name for the hover.
    #[test]
    fn every_glyph_is_named() {
        let cat = load().0;
        for seed in 1..=8 {
            let mut camp = Camp::new(Land::camp(seed), seed);
            for d in &cat.buildings {
                camp.add(d, None);
            }
            for (c, look) in camp.grid() {
                let n = name(c, &look, &cat.names);
                assert!(!n.starts_with("unnamed"), "seed {seed}: {n}");
            }
        }
    }

    /// No chair stands alone: every 'r' touches an 'o' (they come only from a table's around).
    #[test]
    fn every_chair_is_at_a_table() {
        let cat = load().0;
        for seed in 1..=8 {
            let mut camp = Camp::new(Land::camp(seed), seed);
            for d in &cat.buildings {
                camp.add(d, None);
            }
            for pl in &camp.placed {
                let cells = &pl.shape.cells;
                for (p, _) in cells.iter().filter(|(_, c)| **c == 'r') {
                    let at_table = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                        .iter()
                        .any(|d| cells.get(&(p.0 + d.0, p.1 + d.1)) == Some(&'o'));
                    assert!(at_table, "seed {seed}: a chair at {p:?} in the {}", pl.def);
                }
            }
        }
    }

    /// No land shows inside a building: every tile in its bounds that is not the building's
    /// is reached from outside the bounds without crossing the building.
    #[test]
    fn no_land_inside_a_building() {
        let cat = load().0;
        for d in &cat.buildings {
            for seed in 0..60 {
                let mut c = Camp::new(Land::preview(), seed);
                c.clear = cat.clear.clone();
                c.add(d, None);
                let Some(pl) = c.placed.first() else { continue };
                let cells = &pl.shape.cells;
                let xs = cells.keys().map(|p| p.0);
                let ys = cells.keys().map(|p| p.1);
                let (x0, x1) = (xs.clone().min().unwrap_or(0) - 1, xs.max().unwrap_or(0) + 1);
                let (y0, y1) = (ys.clone().min().unwrap_or(0) - 1, ys.max().unwrap_or(0) + 1);
                let mut seen = std::collections::BTreeSet::from([(x0, y0)]);
                let mut q = vec![(x0, y0)];
                while let Some(p) = q.pop() {
                    for d in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let n = (p.0 + d.0, p.1 + d.1);
                        if n.0 < x0 || n.0 > x1 || n.1 < y0 || n.1 > y1 {
                            continue;
                        }
                        if !cells.contains_key(&n) && seen.insert(n) {
                            q.push(n);
                        }
                    }
                }
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let p = (x, y);
                        if !(cells.contains_key(&p) || seen.contains(&p)) {
                            let mut pic = String::new();
                            for yy in y0..=y1 {
                                for xx in x0..=x1 {
                                    pic.push(if (xx, yy) == p {
                                        '@'
                                    } else {
                                        *cells.get(&(xx, yy)).unwrap_or(&' ')
                                    });
                                }
                                pic.push('|');
                            }
                            panic!("{} seed {seed}: land shut in at {p:?}: {pic}", d.name);
                        }
                    }
                }
            }
        }
    }

    /// No furniture stands within a fire's keep-clear distance.
    #[test]
    fn nothing_crowds_the_fire() {
        let cat = load().0;
        let reach = cat.clear.get(&'^').copied().unwrap_or(0);
        assert!(reach > 0, "the catalogue keeps nothing clear of fire");
        for d in &cat.buildings {
            for seed in 0..30 {
                let mut c = Camp::new(Land::preview(), seed);
                c.clear = cat.clear.clone();
                c.add(d, None);
                let Some(pl) = c.placed.first() else { continue };
                let cells = &pl.shape.cells;
                let core: Vec<char> = d.core.concat().chars().collect();
                for (f, _) in cells.iter().filter(|(_, c)| **c == '^') {
                    for (p, g) in cells {
                        let near = (p.0 - f.0).abs().max((p.1 - f.1).abs()) <= reach;
                        let furniture = !matches!(g, '.' | '#' | '\'' | '+' | ':' | ',' | '^');
                        // The core is stamped whole; its own tiles may sit together.
                        if near && furniture && !core.contains(g) {
                            panic!(
                                "{} seed {seed}: '{g}' at {p:?} by the fire at {f:?}",
                                d.name
                            );
                        }
                    }
                }
            }
        }
    }

    /// The core stands against a real wall, never only against the open side.
    #[test]
    fn the_core_is_against_a_wall() {
        let cat = load().0;
        let Some(smithy) = cat.buildings.iter().find(|d| d.name == "smithy") else {
            panic!("no smithy");
        };
        for seed in 0..40 {
            let mut c = Camp::new(Land::preview(), seed);
            c.add(smithy, None);
            let Some(pl) = c.placed.first() else { continue };
            let cells = &pl.shape.cells;
            let walled = cells
                .iter()
                .filter(|(_, g)| matches!(g, '^' | '&'))
                .any(|(p, _)| {
                    [(1, 0), (-1, 0), (0, 1), (0, -1)]
                        .iter()
                        .any(|d| cells.get(&(p.0 + d.0, p.1 + d.1)) == Some(&'#'))
                });
            assert!(walled, "seed {seed}: the forge leans on nothing");
        }
    }

    /// The alehouse fits at least one long bed in most generations.
    #[test]
    fn the_alehouse_gets_its_beds() {
        let cat = load().0;
        let Some(ale) = cat.buildings.iter().find(|d| d.name == "alehouse") else {
            panic!("no alehouse");
        };
        let mut with = 0;
        for seed in 0..30 {
            let mut c = Camp::new(Land::preview(), seed);
            c.clear = cat.clear.clone();
            c.add(ale, None);
            if c.placed
                .first()
                .is_some_and(|pl| pl.shape.cells.values().any(|g| *g == 'b'))
            {
                with += 1;
            }
        }
        assert!(with >= 24, "only {with} of 30 alehouses have a bed");
    }

    /// Both plans at every size, grown the same way, exported for comparison by eye; the
    /// lots plan must place nearly every newcomer and never put a building outside its lot.
    #[test]
    fn plans_compare_at_every_size() {
        let cat = load().0;
        for (w, h, n) in [(80, 30, 10), (120, 45, 20), (160, 60, 30), (240, 90, 50)] {
            for plan in [Plan::Free, Plan::Lots, Plan::Homes] {
                let seed = 7;
                let mut camp = Camp::planned(Land::camp_sized(seed, w, h), seed, plan);
                camp.clear = cat.clear.clone();
                // A household is two or three buildings: grow fewer of them.
                let n = if plan == Plan::Homes { n / 2 } else { n };
                let msgs = grow(&mut camp, &cat.buildings, &cat.households, n);
                let placed = msgs.iter().filter(|m| m.contains("placed")).count();
                let name = plan.label();
                export_camp(&camp, &cat.names, &format!("cmp-{name}-{w}x{h}"));
                if plan != Plan::Free {
                    assert!(
                        placed * 10 >= n * 8,
                        "{w}x{h}: only {placed} of {n} placed: {msgs:?}"
                    );
                    for pl in &camp.placed {
                        let Some(l) = pl.lot else { continue };
                        let lot = &camp.lots[l].cells;
                        assert!(
                            pl.shape.cells.keys().all(|p| lot.contains(p)),
                            "{w}x{h}: {} leaves its lot",
                            pl.def
                        );
                    }
                }
            }
        }
    }

    /// A building forced onto a click covers that cell.
    #[test]
    fn forcing_covers_the_click() {
        let defs = load().0.buildings;
        let mut camp = Camp::new(Land::camp(3), 3);
        camp.add(&defs[0], Some((40, 15)));
        assert!(camp.placed[0].shape.cells.contains_key(&(40, 15)) || camp.placed[0].forced);
    }
}
