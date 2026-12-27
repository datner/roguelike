//! The hovering panel's state: inventory, equipment, skills and styles tabs, the focused row, and picking an item for an empty body part. Pure state; a frontend draws it from the accessors and performs the actions `handle` returns.

use std::collections::BTreeSet;

use game::{
    Domain, GameState, IdeaView, ItemRef, ItemView, PartView, PlayerAction, SkillView, StyleView,
    TechniqueView, equipment_view, ideas, inventory_view, proficiencies, skills, styles,
    techniques,
};

use crate::input::OverlayInput;
use crate::pack::{self, PackRow, Section};
use crate::text::{self, Row, Seg};

/// What the panel asks the session to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayAction {
    Close,
    /// Take this as the player's turn; the panel stays open.
    Act(PlayerAction),
}

/// What the panel shows, from `game`'s views, fetched fresh for each key
/// and frame so it never goes stale after a turn.
pub struct Contents<'a> {
    pub inventory: &'a [ItemView],
    pub equipment: &'a [PartView],
    pub skills: &'a [SkillView],
    pub proficiencies: &'a [game::ProficiencyView],
    pub ideas: &'a [IdeaView],
    pub styles: &'a [StyleView],
    pub techniques: &'a [TechniqueView],
}

/// The views `Contents` borrows, fetched from the game in one go.
pub struct Views {
    pub inventory: Vec<ItemView>,
    pub equipment: Vec<PartView>,
    pub skills: Vec<SkillView>,
    pub proficiencies: Vec<game::ProficiencyView>,
    pub ideas: Vec<IdeaView>,
    pub styles: Vec<StyleView>,
    pub techniques: Vec<TechniqueView>,
}

impl Views {
    pub fn of(state: &GameState) -> Self {
        Self {
            inventory: inventory_view(state),
            equipment: equipment_view(state),
            skills: skills(state),
            proficiencies: proficiencies(state),
            ideas: ideas(state),
            styles: styles(state),
            techniques: techniques(state),
        }
    }

    pub fn contents(&self) -> Contents<'_> {
        Contents {
            inventory: &self.inventory,
            equipment: &self.equipment,
            skills: &self.skills,
            proficiencies: &self.proficiencies,
            ideas: &self.ideas,
            styles: &self.styles,
            techniques: &self.techniques,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Inventory,
    Equipment,
    Skills,
    /// Styles, proficiencies, techniques and ideas.
    Styles,
}

#[derive(Debug)]
pub struct Overlay {
    tab: Tab,
    selected: usize,
    /// Choosing a carried item for this empty body part (equipment view).
    picking: Option<Picking>,
    /// The focused row's action menu, open over the inventory: which of its
    /// `actions` is focused. Enter opens it; a verb key still acts directly.
    menu: Option<usize>,
    notice: Option<String>,
    /// Skills that rose since the Skills tab was last shown, taken from the
    /// session when it is (`take_grown`): drawn bright and marked "risen".
    grown: BTreeSet<String>,
    /// Ideas that formed since the Styles tab was last shown, taken from the
    /// session when it is (`take_new_ideas`): drawn bright and marked "new".
    new_ideas: BTreeSet<String>,
    /// Carried things gained since the Inventory tab was last shown, taken
    /// from the session when it is (`take_new_items`): listed first, under
    /// New.
    new_items: BTreeSet<ItemRef>,
}

/// Choosing a carried item for the empty body part `part` (its
/// `PartView::index`); `selected` indexes the items that fit it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Picking {
    pub part: u32,
    pub selected: usize,
}

impl Overlay {
    pub fn new(tab: Tab) -> Self {
        Self {
            tab,
            selected: 0,
            picking: None,
            menu: None,
            notice: None,
            grown: BTreeSet::new(),
            new_ideas: BTreeSet::new(),
            new_items: BTreeSet::new(),
        }
    }

    /// While the Inventory tab is up, takes what is carried and not in
    /// `seen`, the session's, as new, then marks everything carried seen:
    /// New lasts until the tab is next opened.
    pub fn take_new_items(&mut self, carried: &[ItemView], seen: &mut BTreeSet<ItemRef>) {
        if self.tab == Tab::Inventory {
            for item in carried {
                if seen.insert(item.item) {
                    self.new_items.insert(item.item);
                }
            }
        }
    }

    /// While the Styles tab is up, takes the ideas that formed out of
    /// `new_ideas`, the session's: shown once, as `take_grown`.
    pub fn take_new_ideas(&mut self, new_ideas: &mut BTreeSet<String>) {
        if self.tab == Tab::Styles {
            self.new_ideas.append(new_ideas);
        }
    }

    /// While the Skills tab is up, takes the skills that rose (as the log
    /// names them) out of `grown`, the session's: shown once, they are not
    /// shown again.
    pub fn take_grown(&mut self, grown: &mut BTreeSet<String>) {
        if self.tab == Tab::Skills {
            self.grown.append(grown);
        }
    }

    pub fn tab(&self) -> Tab {
        self.tab
    }

    /// The focused row of the tab's list; it may be past the end of a list
    /// that shrank since, so clamp it when drawing.
    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn picking(&self) -> Option<Picking> {
        self.picking
    }

    /// A one-off message from the last key, such as why nothing happened.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    pub fn handle(&mut self, input: OverlayInput, contents: &Contents) -> Option<OverlayAction> {
        self.notice = None;
        let shown = |tab| match input {
            OverlayInput::Inventory => tab == Tab::Inventory,
            OverlayInput::Equipment => tab == Tab::Equipment,
            OverlayInput::Skills => tab == Tab::Skills,
            OverlayInput::Styles => tab == Tab::Styles,
            _ => false,
        };
        match input {
            OverlayInput::Close if self.menu.is_some() => self.menu = None,
            OverlayInput::Close if self.picking.is_some() => self.picking = None,
            OverlayInput::Close => return Some(OverlayAction::Close),
            OverlayInput::Inventory
            | OverlayInput::Equipment
            | OverlayInput::Skills
            | OverlayInput::Styles
                if shown(self.tab) && self.picking.is_none() =>
            {
                return Some(OverlayAction::Close);
            }
            OverlayInput::Inventory => self.show(Tab::Inventory),
            OverlayInput::Equipment => self.show(Tab::Equipment),
            OverlayInput::Skills => self.show(Tab::Skills),
            OverlayInput::Styles => self.show(Tab::Styles),
            OverlayInput::SwitchTab => self.show(self.tab_after(1)),
            OverlayInput::PreviousTab => self.show(self.tab_after(TABS.len() - 1)),
            _ => {
                return match (self.tab, self.picking) {
                    (Tab::Inventory, _) => self.handle_inventory(input, contents),
                    (Tab::Equipment, None) => self.handle_equipment(input, contents),
                    (Tab::Equipment, Some(picking)) => {
                        self.handle_picking(input, picking, contents)
                    }
                    (Tab::Skills, _) => {
                        move_selection(&mut self.selected, input, contents.skills.len());
                        None
                    }
                    (Tab::Styles, _) => self.handle_styles(input, contents),
                };
            }
        }
        None
    }

    fn show(&mut self, tab: Tab) {
        let grown = std::mem::take(&mut self.grown);
        let new_ideas = std::mem::take(&mut self.new_ideas);
        let new_items = std::mem::take(&mut self.new_items);
        *self = Self::new(tab);
        self.grown = grown;
        self.new_ideas = new_ideas;
        self.new_items = new_items;
    }

    /// The tab `steps` along `TABS` from this one, wrapping.
    fn tab_after(&self, steps: usize) -> Tab {
        let at = TABS
            .iter()
            .position(|&(tab, _)| tab == self.tab)
            .unwrap_or(0);
        TABS[(at + steps) % TABS.len()].0
    }

    fn handle_inventory(
        &mut self,
        input: OverlayInput,
        contents: &Contents,
    ) -> Option<OverlayAction> {
        let rows = self.pack(contents);
        move_selection(&mut self.selected, input, rows.len());
        // The action menu, while it is open, takes the keys it names.
        if let Some(at) = self.menu {
            let actions = self.actions(contents);
            match input {
                OverlayInput::Up => self.menu = Some(at.saturating_sub(1)),
                OverlayInput::Down => {
                    self.menu = Some((at + 1).min(actions.len().saturating_sub(1)));
                }
                OverlayInput::Select => {
                    self.menu = None;
                    return run_inventory(actions.get(at)?.1, rows.get(self.selected)?);
                }
                _ => {}
            }
            return None;
        }
        match input {
            OverlayInput::PreviousSection | OverlayInput::NextSection => {
                self.selected = section_jump(&rows, self.selected, input);
                return None;
            }
            OverlayInput::Select => {
                if !rows.is_empty() {
                    self.menu = Some(0);
                }
                return None;
            }
            _ => {}
        }
        let row = rows.get(self.selected)?;
        let outcome = run_inventory(input, row);
        // A verb key that does not apply says so, instead of doing nothing.
        if outcome.is_none()
            && let Some(verb) = verb_of(input)
        {
            self.notice = Some(format!("You can't {verb} the {}.", row.view.name));
        }
        outcome
    }

    /// The Inventory tab's rows: what is carried, stacked under sections.
    pub fn pack(&self, contents: &Contents) -> Vec<PackRow> {
        pack::rows(contents.inventory, &self.new_items)
    }

    /// Every row can be focused to read it; the only choice is which style
    /// to follow, and styles are the first rows.
    fn handle_styles(&mut self, input: OverlayInput, contents: &Contents) -> Option<OverlayAction> {
        move_selection(&mut self.selected, input, way_count(contents));
        let style = contents.styles.get(self.selected)?;
        (input == OverlayInput::Select)
            .then_some(OverlayAction::Act(PlayerAction::FollowStyle(style.style)))
    }

    fn handle_equipment(
        &mut self,
        input: OverlayInput,
        contents: &Contents,
    ) -> Option<OverlayAction> {
        move_selection(&mut self.selected, input, contents.equipment.len());
        if input != OverlayInput::Select {
            return None;
        }
        let part = contents.equipment.get(self.selected)?;
        if let Some(item) = &part.item {
            return Some(OverlayAction::Act(PlayerAction::Unequip(item.item)));
        }
        if fitting(contents.inventory, part).next().is_none() {
            self.notice = Some("Nothing you carry fits there.".to_string());
            return None;
        }
        self.picking = Some(Picking {
            part: part.index,
            selected: 0,
        });
        None
    }

    fn handle_picking(
        &mut self,
        input: OverlayInput,
        mut picking: Picking,
        contents: &Contents,
    ) -> Option<OverlayAction> {
        let part = contents
            .equipment
            .iter()
            .find(|p| p.index == picking.part)?;
        let candidates: Vec<&ItemView> = fitting(contents.inventory, part).collect();
        move_selection(&mut picking.selected, input, candidates.len());
        self.picking = Some(picking);
        if input != OverlayInput::Select {
            return None;
        }
        let item = candidates.get(picking.selected)?.item;
        self.picking = None;
        Some(OverlayAction::Act(PlayerAction::Equip {
            item,
            part: Some(part.index),
        }))
    }
}

/// The row acted on by `input`, a shortcut key or a menu choice: its first
/// item, if the row offers that action.
fn run_inventory(input: OverlayInput, row: &PackRow) -> Option<OverlayAction> {
    pack::item_actions(&row.view)
        .iter()
        .any(|&(_, action)| action == input)
        .then_some(())?;
    let item = *row.items.first()?;
    let act = match input {
        OverlayInput::Select => PlayerAction::Equip { item, part: None },
        OverlayInput::Drop => PlayerAction::Drop(item),
        OverlayInput::Study => PlayerAction::Study(item),
        OverlayInput::Salvage => PlayerAction::Salvage(item),
        OverlayInput::Sell => PlayerAction::Sell(item),
        OverlayInput::Deliver => PlayerAction::Deliver(item),
        OverlayInput::Deposit => PlayerAction::Deposit(item),
        OverlayInput::Claim => PlayerAction::Claim(item),
        OverlayInput::Use => PlayerAction::Use(item),
        OverlayInput::Nock => PlayerAction::Nock(item),
        OverlayInput::Quiver => PlayerAction::Quiver(item),
        _ => return None,
    };
    Some(OverlayAction::Act(act))
}

/// The first row of the section before or after the focused row's, or the
/// focused row at either end.
fn section_jump(rows: &[PackRow], selected: usize, input: OverlayInput) -> usize {
    let Some(here) = rows.get(selected).map(|row| row.section) else {
        return selected;
    };
    let first_of = |section: Section| rows.iter().position(|row| row.section == section);
    let target = if input == OverlayInput::NextSection {
        rows.iter().map(|row| row.section).find(|&s| s > here)
    } else {
        rows.iter().map(|row| row.section).rfind(|&s| s < here)
    };
    target.and_then(first_of).unwrap_or(selected)
}

/// Clamps `selected` into a list of `len` (it may have shrunk since the
/// last key) and applies Up/Down.
fn move_selection(selected: &mut usize, input: OverlayInput, len: usize) {
    let last = len.saturating_sub(1);
    *selected = (*selected).min(last);
    match input {
        OverlayInput::Up => *selected = selected.saturating_sub(1),
        OverlayInput::Down => *selected = (*selected + 1).min(last),
        OverlayInput::Focus(row) => *selected = row.min(last),
        _ => {}
    }
}

/// The action menu under the list: each choice, the focused one marked.
fn menu_lines(actions: &[(&'static str, OverlayInput)], at: usize) -> Vec<PanelLine> {
    let mut lines = vec![PanelLine::heading("Do what?")];
    lines.extend(
        actions
            .iter()
            .enumerate()
            .map(|(index, &(label, _))| PanelLine {
                row: vec![Seg::Plain(label.to_string())],
                kind: if index == at {
                    LineKind::Selected
                } else {
                    LineKind::Plain
                },
                index: None,
            }),
    );
    lines
}

/// The verb a shortcut key is, for a notice when it does not apply.
fn verb_of(input: OverlayInput) -> Option<&'static str> {
    match input {
        OverlayInput::Study => Some("study"),
        OverlayInput::Salvage => Some("take apart"),
        OverlayInput::Sell => Some("sell"),
        OverlayInput::Deliver => Some("deliver"),
        OverlayInput::Deposit => Some("leave at the inn"),
        OverlayInput::Claim => Some("claim a box with"),
        OverlayInput::Use => Some("use"),
        OverlayInput::Nock => Some("nock"),
        OverlayInput::Quiver => Some("put in a quiver"),
        OverlayInput::Drop => Some("drop"),
        _ => None,
    }
}

/// The carried items that fit `part`, in carried order: what picking offers.
pub fn fitting<'a>(items: &'a [ItemView], part: &PartView) -> impl Iterator<Item = &'a ItemView> {
    let kind = part.kind;
    items.iter().filter(move |item| item.fits == Some(kind))
}

/// The panel ready to draw: a title, lines, the line to keep in view as a
/// long list scrolls, and the keys this view takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelView {
    pub title: Title,
    pub lines: Vec<PanelLine>,
    pub focus: Option<usize>,
    pub hint: &'static str,
    /// About the focused row, shown apart from the list.
    pub details: Vec<Row>,
    /// The Inventory tab (docs/plans/pack.md): a wider panel, rows with air
    /// between them, and the details beside the list instead of under it.
    pub wide: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Title {
    /// Every tab's name, this one active (`TABS`).
    Tabs(Tab),
    Text(String),
}

/// Tab names in the order they are shown and cycled.
pub const TABS: [(Tab, &str); 4] = [
    (Tab::Inventory, "Inventory"),
    (Tab::Equipment, "Equipment"),
    (Tab::Skills, "Skills"),
    (Tab::Styles, "Styles"),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelLine {
    pub row: Row,
    pub kind: LineKind,
    /// For a row that can be focused, its position in the list
    /// (`OverlayInput::Focus`); headings and notes have none.
    pub index: Option<usize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Plain,
    Heading,
    /// The focused row: what Enter and the row's keys act on.
    Selected,
}

impl PanelLine {
    fn plain(row: Row) -> Self {
        Self {
            row,
            kind: LineKind::Plain,
            index: None,
        }
    }

    fn heading(text: &str) -> Self {
        Self {
            row: vec![Seg::Plain(text.to_string())],
            kind: LineKind::Heading,
            index: None,
        }
    }

    /// Row `index` of a list where `selected` is focused.
    fn row(row: Row, index: usize, selected: usize) -> Self {
        let kind = if index == selected {
            LineKind::Selected
        } else {
            LineKind::Plain
        };
        Self {
            row,
            kind,
            index: Some(index),
        }
    }
}

impl Overlay {
    /// What can be done to the focused row, as the inputs that do it: for a
    /// context menu, and the same choices the hint line names.
    pub fn actions(&self, contents: &Contents) -> Vec<(&'static str, OverlayInput)> {
        use OverlayInput::Select;
        match (self.tab, self.picking) {
            (Tab::Equipment, Some(_)) => vec![("Equip", Select)],
            (Tab::Equipment, None) => match contents.equipment.get(self.selected) {
                Some(part) if part.item.is_some() => vec![("Unequip", Select)],
                Some(_) => vec![("Choose what to equip", Select)],
                None => Vec::new(),
            },
            (Tab::Inventory, _) => self
                .pack(contents)
                .get(self.selected)
                .map(|row| pack::item_actions(&row.view))
                .unwrap_or_default(),
            (Tab::Styles, _) => match contents.styles.get(self.selected) {
                Some(style) if style.followed => vec![("Set aside", Select)],
                Some(_) => vec![("Follow", Select)],
                None => Vec::new(),
            },
            (Tab::Skills, _) => Vec::new(),
        }
    }
}

impl Overlay {
    pub fn view(&self, contents: &Contents) -> PanelView {
        let picking_part = self
            .picking
            .and_then(|picking| contents.equipment.iter().find(|p| p.index == picking.part));
        let mut styles_details = None;
        let (title, mut lines, focus, hint) = match (self.tab, self.picking, picking_part) {
            (Tab::Equipment, Some(picking), Some(part)) => {
                let fits: Vec<ItemView> = fitting(contents.inventory, part).cloned().collect();
                (
                    Title::Text(format!("Equip on {}", part.name)),
                    item_lines(&fits, picking.selected),
                    Some(picking.selected),
                    "Enter equip  Esc back",
                )
            }
            (Tab::Equipment, _, _) => (
                Title::Tabs(Tab::Equipment),
                part_lines(contents.equipment, self.selected),
                Some(self.selected),
                "Enter unequip / choose  Tab skills  Esc close",
            ),
            (Tab::Skills, _, _) => {
                let (lines, focus) = skill_lines(contents, self.selected, &self.grown);
                (
                    Title::Tabs(Tab::Skills),
                    lines,
                    focus,
                    "j/k scroll  Tab styles  Esc close",
                )
            }
            (Tab::Styles, _, _) => {
                let ways = way_lines(contents, self.selected, &self.new_ideas);
                styles_details = Some(ways.details);
                (
                    Title::Tabs(Tab::Styles),
                    ways.lines,
                    ways.focus,
                    if self.selected < contents.styles.len() {
                        "Enter follow / set aside  Tab inventory  Esc close"
                    } else {
                        "j/k move  Tab inventory  Esc close"
                    },
                )
            }
            (Tab::Inventory, _, _) => {
                let rows = self.pack(contents);
                let (mut lines, focus) = pack_lines(&rows, self.selected);
                if let Some(at) = self.menu {
                    lines.extend(menu_lines(&self.actions(contents), at));
                }
                let chosen = rows.get(self.selected).map(|row| &row.view);
                let ammo = chosen.is_some_and(|item| item.ammo);
                let lesson = chosen.is_some_and(|item| item.lesson);
                let salvage = chosen.is_some_and(|item| item.salvage);
                let usable = chosen.is_some_and(|item| item.usable);
                let hint = if self.menu.is_some() {
                    "Enter choose  Esc back"
                } else if ammo {
                    "Enter actions  n nock  v quiver  d drop  [ ] section  Esc close"
                } else if usable {
                    "Enter actions  u use  d drop  [ ] section  Esc close"
                } else if lesson && salvage {
                    "Enter actions  r study  x take apart  d drop  [ ] section  Esc close"
                } else if lesson {
                    "Enter actions  r study  d drop  [ ] section  Esc close"
                } else if salvage {
                    "Enter actions  x take apart  d drop  [ ] section  Esc close"
                } else {
                    "Enter actions  d drop  [ ] section  Esc close"
                };
                (Title::Tabs(Tab::Inventory), lines, focus, hint)
            }
        };
        if let Some(notice) = &self.notice {
            lines.push(PanelLine::plain(Vec::new()));
            lines.push(PanelLine::plain(vec![Seg::Plain(notice.clone())]));
        }
        PanelView {
            title,
            lines,
            focus,
            hint,
            details: styles_details.unwrap_or_else(|| self.details(contents, picking_part)),
            wide: self.tab == Tab::Inventory && self.picking.is_none(),
        }
    }

    fn details(&self, contents: &Contents, picking_part: Option<&PartView>) -> Vec<Row> {
        match (self.tab, self.picking, picking_part) {
            (Tab::Equipment, Some(picking), Some(part)) => fitting(contents.inventory, part)
                .nth(picking.selected)
                .map(item_details)
                .unwrap_or_default(),
            (Tab::Equipment, _, _) => match contents.equipment.get(self.selected) {
                Some(PartView {
                    item: Some(item), ..
                }) => item_details(item),
                Some(part) => vec![vec![quiet(format!("Nothing on your {}.", part.name))]],
                None => Vec::new(),
            },
            (Tab::Inventory, _, _) => {
                let rows = self.pack(contents);
                rows.get(self.selected.min(rows.len().saturating_sub(1)))
                    .map(|row| {
                        let mut details = item_details(&row.view);
                        if row.count() > 1 {
                            details.push(vec![
                                quiet("carrying "),
                                Seg::Plain(row.count().to_string()),
                            ]);
                        }
                        details
                    })
                    .unwrap_or_default()
            }
            (Tab::Skills, _, _) => contents
                .skills
                .get(self.selected.min(contents.skills.len().saturating_sub(1)))
                .map(skill_details)
                .unwrap_or_default(),
            // The Styles tab's come with its lines, from `way_lines`.
            (Tab::Styles, _, _) => Vec::new(),
        }
    }
}

/// The focused skill: its name, what it does, and whether it counts in a use's
/// level. Not "weight": the glossary keeps that word for a blow.
fn skill_details(skill: &SkillView) -> Vec<Row> {
    let mut rows = vec![vec![Seg::Plain(skill.name.clone())]];
    rows.extend(
        skill
            .explains
            .iter()
            .map(|says| vec![Seg::Plain(says.clone())]),
    );
    let counts = if skill.counts && skill.weight > 0 {
        format!("counts \u{d7}{} in an action's level", skill.weight)
    } else {
        "a tag: counts toward no level".to_string()
    };
    rows.push(vec![quiet(counts)]);
    rows
}

fn quiet(text: impl Into<String>) -> Seg {
    Seg::Quiet(text.into())
}

/// The focused item: its name, what it does, where it goes, what it trains.
fn item_details(item: &ItemView) -> Vec<Row> {
    let mut rows = vec![text::item(item)];
    rows.extend(item.facts.iter().map(|fact| vec![Seg::Plain(fact.clone())]));
    if let Some(kind) = item.fits {
        rows.push(vec![quiet("worn on "), Seg::Plain(kind.noun().to_string())]);
    }
    if !item.trains.is_empty() {
        let trains = item.trains.join(", ").to_lowercase();
        rows.push(vec![quiet("trains "), Seg::Plain(trains)]);
    }
    rows
}

/// The focused style: its name and explanation, what it follows and whether
/// each need is met, whether what is in hand meets it now, then its
/// principles, each from the level it switches on at.
fn style_details(style: &StyleView) -> Vec<Row> {
    let mut rows = vec![vec![Seg::Plain(style.name.clone())]];
    rows.extend(
        style
            .explains
            .iter()
            .map(|says| vec![Seg::Plain(says.clone())]),
    );
    rows.push(vec![quiet("follows")]);
    for need in &style.needs {
        let what = if need.in_hand {
            format!("  {} in hand", need.skill.to_lowercase())
        } else {
            format!("  {}", need.skill.to_lowercase())
        };
        let state = if need.met {
            Seg::Plain("  met".to_string())
        } else {
            quiet("  unmet")
        };
        rows.push(vec![Seg::Plain(what), state]);
    }
    rows.push(vec![Seg::Plain(match &style.fit {
        game::Fit::Met => "Right now: met.".to_string(),
        game::Fit::Unmet(why) => {
            let why: Vec<String> = why.iter().map(text::unmet_words).collect();
            format!("Right now: unmet, because {}.", why.join("; "))
        }
    })]);
    if style.principles.is_empty() {
        rows.push(vec![quiet("No principles yet.")]);
    }
    rows.extend(style.principles.iter().map(|(level, says)| {
        let state = if style.level >= *level { "on" } else { "off" };
        let mut row = vec![quiet(format!("level {level:>2} ({state})  "))];
        row.extend(says.iter().map(|s| Seg::Plain(s.clone())));
        row
    }));
    rows
}

/// The carried things under a heading per section, each row's verbs in one
/// column, with the focused row's line to keep in view.
fn pack_lines(rows: &[PackRow], selected: usize) -> (Vec<PanelLine>, Option<usize>) {
    if rows.is_empty() {
        return (
            vec![PanelLine::plain(vec![Seg::Plain(
                "You carry nothing.".to_string(),
            )])],
            None,
        );
    }
    let selected = selected.min(rows.len() - 1);
    let width = rows.iter().map(text::pack_width).max().unwrap_or(0);
    // The rule spans the name and verb columns.
    let rule = rows
        .iter()
        .map(|row| {
            let verbs = pack::verbs(&row.view).chars().count();
            if verbs == 0 {
                width
            } else {
                width + text::VERB_GAP + verbs
            }
        })
        .max()
        .unwrap_or(width);
    let mut lines = Vec::new();
    let mut focus = None;
    let mut section = None;
    for (i, row) in rows.iter().enumerate() {
        if section != Some(row.section) {
            if section.is_some() {
                lines.push(PanelLine::plain(Vec::new()));
            }
            section = Some(row.section);
            lines.push(PanelLine {
                row: text::pack_heading(row.section, rule),
                kind: LineKind::Heading,
                index: None,
            });
        }
        if i == selected {
            focus = Some(lines.len());
        }
        lines.push(PanelLine::row(text::pack_row(row, width), i, selected));
    }
    (lines, focus)
}

fn item_lines(items: &[ItemView], selected: usize) -> Vec<PanelLine> {
    if items.is_empty() {
        return vec![PanelLine::plain(vec![Seg::Plain(
            "You carry nothing.".to_string(),
        )])];
    }
    let selected = selected.min(items.len() - 1);
    items
        .iter()
        .enumerate()
        .map(|(i, item)| PanelLine::row(text::item(item), i, selected))
        .collect()
}

/// The skills under a heading per domain: name, level, and XP toward the
/// next level, with the selected skill's line to keep in view.
fn skill_lines(
    contents: &Contents,
    selected: usize,
    grown: &BTreeSet<String>,
) -> (Vec<PanelLine>, Option<usize>) {
    let skills = contents.skills;
    if skills.is_empty() {
        return (
            vec![PanelLine::plain(vec![Seg::Plain(
                "You have learned nothing yet.".to_string(),
            )])],
            None,
        );
    }
    let selected = selected.min(skills.len() - 1);
    let mut focus = None;
    let width = skills
        .iter()
        .map(|skill| skill.name.chars().count())
        .max()
        .unwrap_or(0);
    let mut lines = Vec::new();
    let mut domain = None;
    for (i, skill) in skills.iter().enumerate() {
        if domain != Some(skill.domain) {
            domain = Some(skill.domain);
            lines.push(PanelLine::heading(domain_name(skill.domain)));
        }
        let progress = match skill.next {
            Some(next) => format!("  {}/{next} xp", skill.xp),
            None => "  mastered".to_string(),
        };
        let text = format!("  {:<width$}  {:>2}", skill.name, skill.level);
        let row = if grown.contains(&skill.name.to_lowercase()) {
            vec![Seg::Bright(text), quiet(progress), quiet("  risen")]
        } else {
            vec![Seg::Plain(text), quiet(progress)]
        };
        if i == selected {
            focus = Some(lines.len());
        }
        lines.push(PanelLine::row(row, i, selected));
    }
    (lines, focus)
}

/// What the player has made of their skills: styles (the selected one
/// focused), proficiencies, abilities (if any), techniques and half-formed
/// ideas.
fn way_lines(contents: &Contents, selected: usize, new_ideas: &BTreeSet<String>) -> Ways {
    let none = |text: &str| PanelLine::plain(vec![quiet(format!("  {text}"))]);
    let mut ways = Ways {
        lines: vec![PanelLine::heading("Styles")],
        focus: None,
        details: Vec::new(),
        selected: selected.min(way_count(contents).saturating_sub(1)),
        next: 0,
    };
    if contents.styles.is_empty() {
        ways.lines.push(none("None discovered yet."));
    }
    for style in contents.styles {
        let following = if style.followed { "  following" } else { "" };
        let mut row = vec![
            Seg::Plain(format!("  {}  {:>2}", style.name, style.level)),
            quiet(following),
        ];
        if style.followed && style.fit != game::Fit::Met {
            row.push(quiet(", unmet"));
        }
        ways.add(row, || style_details(style));
    }
    ways.lines.push(PanelLine::heading("Proficiencies"));
    if contents.proficiencies.is_empty() {
        ways.lines.push(none("None attained yet."));
    }
    for p in contents.proficiencies {
        ways.add(vec![Seg::Plain(format!("  {}", p.name))], || {
            let mut rows = vec![vec![Seg::Plain(p.name.clone())]];
            rows.extend(p.explains.iter().map(|says| vec![Seg::Plain(says.clone())]));
            rows.extend(p.facts.iter().map(|fact| vec![quiet(fact.clone())]));
            rows
        });
    }
    let (abilities, learned): (Vec<&TechniqueView>, Vec<&TechniqueView>) =
        contents.techniques.iter().partition(|t| t.ability);
    let techniques = |ways: &mut Ways, list: Vec<&TechniqueView>| {
        for technique in list {
            let (main, notes) = crate::targeting::technique_row(technique);
            let mut row = vec![Seg::Plain(format!("  {main}"))];
            row.extend(notes.iter().map(|note| quiet(format!("  {note}"))));
            ways.add(row, || technique_details(technique, &notes));
        }
    };
    if !abilities.is_empty() {
        ways.lines.push(PanelLine::heading("Abilities"));
        techniques(&mut ways, abilities);
    }
    ways.lines.push(PanelLine::heading("Techniques"));
    if learned.is_empty() {
        ways.lines.push(none("None known yet."));
    }
    techniques(&mut ways, learned);
    if !contents.ideas.is_empty() {
        ways.lines.push(PanelLine::heading("Ideas"));
        for idea in contents.ideas {
            let met: Vec<String> = idea
                .met
                .iter()
                .map(|(skill, level)| format!("{skill} {level}"))
                .collect();
            let text = if idea.missing.is_empty() {
                let more = match idea.unmet {
                    0 => String::new(),
                    n => format!(" + {n} more"),
                };
                format!("{}{more}", met.join(", "))
            } else {
                // Read of in a journal: named, with what is still needed.
                let needs: Vec<String> = idea
                    .missing
                    .iter()
                    .map(|(skill, level)| format!("{skill} {level}"))
                    .collect();
                format!("{}: needs {}", idea.name, needs.join(", "))
            };
            // Where it must happen, and whether you are there.
            let text = match &idea.phase {
                Some((phase, true)) => format!("{text}; in {phase}, as now"),
                Some((phase, false)) => format!("{text}; only in {phase}"),
                None => text,
            };
            // The character's own words, so in quotes; set apart by quiet.
            let thought: Vec<String> = idea
                .thought
                .iter()
                .flat_map(|t| {
                    crate::text::wrap(&format!("\"{t}\""), crate::menu::IDEA_WIDTH - 4, "")
                })
                .collect();
            // A new idea is bright and marked until the tab has been shown.
            let row = if new_ideas.contains(&idea.name) {
                vec![
                    Seg::Plain("  ? ".to_string()),
                    Seg::Bright(text.clone()),
                    quiet("  new"),
                ]
            } else {
                vec![Seg::Plain("  ? ".to_string()), quiet(text.clone())]
            };
            ways.add(row, || {
                let mut rows = vec![
                    vec![Seg::Plain("An idea, half-formed".to_string())],
                    vec![quiet(text)],
                ];
                rows.extend(thought.iter().map(|line| vec![quiet(line.clone())]));
                rows
            });
            // Not rows to move between: lines of the idea's own.
            for line in &thought {
                ways.lines
                    .push(PanelLine::plain(vec![quiet(format!("    {line}"))]));
            }
        }
    }
    ways
}

/// The Styles tab: every entry is a row to focus, numbered in the order
/// shown, so any of them can be read in the details.
struct Ways {
    lines: Vec<PanelLine>,
    focus: Option<usize>,
    details: Vec<Row>,
    selected: usize,
    next: usize,
}

impl Ways {
    fn add(&mut self, row: Row, details: impl FnOnce() -> Vec<Row>) {
        if self.next == self.selected {
            self.focus = Some(self.lines.len());
            self.details = details();
        }
        self.lines
            .push(PanelLine::row(row, self.next, self.selected));
        self.next += 1;
    }
}

/// How many rows the Styles tab has to move between.
fn way_count(contents: &Contents) -> usize {
    contents.styles.len()
        + contents.proficiencies.len()
        + contents.techniques.len()
        + contents.ideas.len()
}

/// A technique's details. Where a known style's bonus moves a number, that
/// line is `Seg::Styled` and the style is named, so the player sees what
/// following it gives.
fn technique_details(technique: &TechniqueView, notes: &[String]) -> Vec<Row> {
    let (low, high) = technique.damage;
    let changes = &technique.changes;
    let moved =
        |part: fn(&game::StyleChange) -> i32| changes.iter().any(|change| part(change) != 0);
    let damage = format!("{low}-{high}");
    let mut rows = vec![
        vec![Seg::Plain(technique.name.clone())],
        vec![
            quiet("reach "),
            Seg::Plain(technique.reach.to_string()),
            quiet("  damage "),
            if moved(|change| change.damage_pct) {
                Seg::Styled(damage)
            } else {
                Seg::Plain(damage)
            },
        ],
    ];
    for note in notes {
        // The style's lines come below, one each, with their numbers.
        if note.starts_with("with ") {
            continue;
        }
        let recharge = note.ends_with("turn recharge") && moved(|change| change.recharge_pct);
        rows.push(vec![if recharge {
            Seg::Styled(note.clone())
        } else {
            Seg::Plain(note.clone())
        }]);
    }
    for change in changes {
        let mut says = Vec::new();
        let signed = |n: i32| format!("{n:+}");
        if change.accuracy != 0 {
            says.push(format!("{} to hit", signed(change.accuracy)));
        }
        if change.damage_pct != 0 {
            says.push(format!("{}% damage", signed(change.damage_pct)));
        }
        if change.recharge_pct != 0 {
            says.push(format!("{}% recharge", signed(change.recharge_pct)));
        }
        if change.stamina_pct != 0 {
            says.push(format!("{}% stamina", signed(change.stamina_pct)));
        }
        if change.rider {
            says.push("a further effect".to_string());
        }
        rows.push(vec![Seg::Styled(format!(
            "{}: {}",
            change.style,
            says.join(", ")
        ))]);
    }
    rows
}

fn domain_name(domain: Domain) -> &'static str {
    match domain {
        Domain::Martial => "Martial",
        Domain::Defence => "Defence",
        Domain::Magic => "Magic",
        Domain::Lore => "Lore",
        Domain::Attunement => "Attunement",
        Domain::Craft => "Craft",
    }
}

/// One line per body part: its name, then what it holds or a dash.
fn part_lines(parts: &[PartView], selected: usize) -> Vec<PanelLine> {
    if parts.is_empty() {
        return vec![PanelLine::plain(vec![Seg::Plain(
            "You have no body to equip.".to_string(),
        )])];
    }
    let width = parts
        .iter()
        .map(|part| part.name.chars().count())
        .max()
        .unwrap_or(0);
    let selected = selected.min(parts.len() - 1);
    parts
        .iter()
        .enumerate()
        .map(|(i, part)| {
            let mut row = vec![Seg::Plain(format!("{:<width$}  ", part.name))];
            match &part.item {
                Some(item) => row.extend(text::item(item)),
                None => row.push(quiet("-")),
            }
            PanelLine::row(row, i, selected)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::state;

    #[test]
    fn abilities_are_listed_under_their_own_heading() {
        let mut views = Views::of(&state());
        let trip = views.techniques.first().unwrap().name.clone();
        let text = |views: &Views| -> Vec<String> {
            way_lines(&views.contents(), 0, &BTreeSet::new())
                .lines
                .iter()
                .map(|line| {
                    line.row
                        .iter()
                        .map(|seg| match seg {
                            Seg::Plain(text)
                            | Seg::Quiet(text)
                            | Seg::Bright(text)
                            | Seg::Marked(text)
                            | Seg::Styled(text)
                            | Seg::Coloured(text, _)
                            | Seg::Tone(text, _) => text.trim().to_string(),
                            Seg::Glyph(..) => String::new(),
                        })
                        .collect::<Vec<_>>()
                        .join(" ")
                })
                .collect()
        };
        assert!(!text(&views).contains(&"Abilities".to_string()));

        views.techniques[0].ability = true;
        let lines = text(&views);
        let at = |wanted: &str| lines.iter().position(|line| line.starts_with(wanted));
        let (abilities, techniques) = (at("Abilities").unwrap(), at("Techniques").unwrap());
        let row = at(&trip).unwrap();
        assert!(abilities < row && row < techniques, "{lines:?}");
        assert!(!lines[row].contains("ability"), "the heading says it");
        let (_, notes) = crate::targeting::technique_text(&views.techniques[0]);
        assert_eq!(notes.first().map(String::as_str), Some("ability"));
    }

    #[test]
    fn a_styles_bonus_colours_the_lines_it_changes_and_names_the_style() {
        let mut technique = Views::of(&state()).techniques[0].clone();
        technique.changes = vec![game::StyleChange {
            style: "Bow dancing".into(),
            accuracy: 1,
            damage_pct: 0,
            recharge_pct: -33,
            stamina_pct: 0,
            rider: false,
        }];
        let notes = vec![
            "with Bow dancing".to_string(),
            "4 turn recharge".to_string(),
        ];
        let rows = technique_details(&technique, &notes);
        let styled: Vec<String> = rows
            .iter()
            .flatten()
            .filter_map(|seg| match seg {
                Seg::Styled(text) => Some(text.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            styled,
            ["4 turn recharge", "Bow dancing: +1 to hit, -33% recharge"]
        );
    }

    fn words(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|row| {
                row.iter()
                    .map(|seg| match seg {
                        Seg::Plain(t)
                        | Seg::Quiet(t)
                        | Seg::Bright(t)
                        | Seg::Marked(t)
                        | Seg::Styled(t)
                        | Seg::Coloured(t, _)
                        | Seg::Tone(t, _) => t.clone(),
                        Seg::Glyph(..) => String::new(),
                    })
                    .collect::<String>()
            })
            .collect()
    }

    #[test]
    fn the_skills_tab_details_name_the_selected_skill_and_say_what_it_does() {
        let views = Views::of(&state());
        let overlay = Overlay::new(Tab::Skills);
        let contents = views.contents();
        let skill = &contents.skills[0];
        let rows = words(&overlay.view(&contents).details);
        assert_eq!(rows[0], skill.name);
        if let Some(says) = &skill.explains {
            assert_eq!(&rows[1], says);
        }
        assert!(rows.last().unwrap().starts_with("counts"), "{rows:?}");
    }

    #[test]
    fn a_skill_that_counts_toward_no_level_is_tagged() {
        let mut skill = Views::of(&state()).skills[0].clone();
        skill.counts = false;
        let rows = words(&skill_details(&skill));
        assert_eq!(rows.last().unwrap(), "a tag: counts toward no level");
        skill.counts = true;
        skill.weight = 0;
        let rows = words(&skill_details(&skill));
        assert_eq!(rows.last().unwrap(), "a tag: counts toward no level");
    }

    #[test]
    fn a_styles_details_list_each_need_and_how_it_stands_right_now() {
        let need = |skill: &str, in_hand, met| game::Need {
            skill: skill.into(),
            in_hand,
            met,
        };
        let mut style = Views::of(&state())
            .styles
            .first()
            .cloned()
            .unwrap_or_else(|| {
                let mut state = state();
                game::testing::give(&mut state, "Fencing").expect("a fencing style");
                Views::of(&state).styles[0].clone()
            });
        style.needs = vec![
            need("Pierce", false, true),
            need("Empty offhand", false, false),
        ];
        style.fit = game::Fit::Unmet(vec![game::Unmet::OffhandHolds("buckler".into())]);
        let rows = words(&style_details(&style));
        assert_eq!(rows[0], style.name);
        assert!(rows.contains(&"  pierce  met".to_string()), "{rows:?}");
        assert!(
            rows.contains(&"  empty offhand  unmet".to_string()),
            "{rows:?}"
        );
        assert!(
            rows.contains(
                &"Right now: unmet, because your other hand holds a buckler.".to_string()
            )
        );
        style.fit = game::Fit::Met;
        assert!(words(&style_details(&style)).contains(&"Right now: met.".to_string()));
    }

    #[test]
    fn each_unmet_reason_is_worded() {
        use game::Unmet::*;
        let said = |why| text::unmet_words(&why);
        assert_eq!(
            said(OffhandHolds("axe".into())),
            "your other hand holds an axe"
        );
        assert_eq!(said(NoWeapon), "you hold no weapon");
        assert_eq!(
            said(BlowLacks {
                with: "sabre".into(),
                skill: "Pierce".into()
            }),
            "a blow with your sabre uses no pierce"
        );
        assert_eq!(
            said(NotWielding("Short bow".into())),
            "it needs a short bow in hand"
        );
    }

    #[test]
    fn an_ideas_thought_is_quoted_under_its_row_and_in_its_details() {
        let idea =
            |name: &str, thought: Option<&str>, missing: Vec<(String, u32)>| game::IdeaView {
                name: name.into(),
                met: vec![("Poise".into(), 2)],
                unmet: 1,
                missing,
                phase: None,
                thought: thought.map(String::from),
            };
        let words = "My feet are steady enough. I'm just still standing where the blows land.";
        let mut views = Views::of(&state());
        views.ideas = vec![
            idea("Footwork", Some(words), Vec::new()),
            idea("Brawling", None, vec![("Dodge".into(), 3)]),
        ];
        let contents = views.contents();
        let ways = way_lines(&contents, way_count(&contents) - 2, &BTreeSet::new());
        let flat: Vec<String> = ways.lines.iter().map(|l| text::flat(&l.row)).collect();
        let row = flat
            .iter()
            .position(|l| l.contains("Poise 2 + 1 more"))
            .unwrap();
        assert!(flat[row + 1].starts_with("    \"My feet"), "{flat:?}");
        assert!(flat[row + 2].trim_end().ends_with("land.\""), "{flat:?}");
        assert!(
            flat[row + 3].contains("Brawling: needs"),
            "a read-of idea has none"
        );
        let details: Vec<String> = ways.details.iter().map(|r| text::flat(r)).collect();
        assert!(
            details.iter().any(|l| l.starts_with("\"My feet")),
            "{details:?}"
        );
        // The thought's lines are not rows to move between.
        assert_eq!(
            way_count(&contents),
            contents.styles.len() + contents.proficiencies.len() + contents.techniques.len() + 2
        );
        assert_eq!(
            ways.lines.iter().filter(|l| l.index.is_some()).count(),
            way_count(&contents)
        );
    }

    #[test]
    fn focusing_a_row_selects_it_and_offers_its_actions() {
        let views = Views::of(&state());
        let contents = views.contents();
        let mut overlay = Overlay::new(Tab::Equipment);
        let held = contents
            .equipment
            .iter()
            .position(|part| part.item.is_some())
            .unwrap();
        assert_eq!(overlay.handle(OverlayInput::Focus(held), &contents), None);
        assert_eq!(overlay.selected(), held);
        assert_eq!(
            overlay.actions(&contents),
            [("Unequip", OverlayInput::Select)]
        );
        // Past the end is clamped, as a shrunken list would be.
        overlay.handle(OverlayInput::Focus(99), &contents);
        assert_eq!(overlay.selected(), contents.equipment.len() - 1);
    }

    #[test]
    fn panel_lines_carry_the_row_they_focus() {
        let views = Views::of(&state());
        let contents = views.contents();
        let view = Overlay::new(Tab::Equipment).view(&contents);
        let indices: Vec<usize> = view.lines.iter().filter_map(|line| line.index).collect();
        assert_eq!(indices, (0..contents.equipment.len()).collect::<Vec<_>>());
        assert_eq!(view.lines[0].kind, LineKind::Selected);
    }

    #[test]
    fn every_way_can_be_focused_and_read() {
        let views = Views::of(&state());
        let contents = views.contents();
        let mut overlay = Overlay::new(Tab::Styles);
        let rows = way_count(&contents);
        assert!(rows > contents.styles.len(), "techniques count as rows");
        for _ in 0..rows {
            overlay.handle(OverlayInput::Down, &contents);
        }
        assert_eq!(overlay.selected(), rows - 1);
        let view = overlay.view(&contents);
        let focused = view
            .lines
            .iter()
            .filter(|line| line.kind == LineKind::Selected);
        assert_eq!(focused.count(), 1);
        assert!(!view.details.is_empty());
        // Only a style can be followed.
        assert_eq!(overlay.handle(OverlayInput::Select, &contents), None);
    }

    #[test]
    fn details_describe_the_focused_row() {
        let views = Views::of(&state());
        let contents = views.contents();
        let mut overlay = Overlay::new(Tab::Equipment);
        let bow = contents
            .equipment
            .iter()
            .position(|part| part.item.as_ref().is_some_and(|i| i.name == "short bow"))
            .unwrap();
        overlay.handle(OverlayInput::Focus(bow), &contents);
        let details: Vec<String> = overlay
            .view(&contents)
            .details
            .iter()
            .map(|row| text::flat(row))
            .collect();
        assert!(details[0].ends_with("short bow"), "{details:?}");
        assert!(
            details
                .iter()
                .any(|line| line.starts_with("shoots arrows up to"))
        );
        let empty = contents
            .equipment
            .iter()
            .position(|p| p.item.is_none())
            .unwrap();
        overlay.handle(OverlayInput::Focus(empty), &contents);
        assert!(text::flat(&overlay.view(&contents).details[0]).starts_with("Nothing on your"));
    }

    /// The views of a game with `things` added to what the player carries.
    fn carrying(things: &[&str]) -> Views {
        let mut game = state();
        for thing in things {
            game::testing::give(&mut game, thing).unwrap();
        }
        Views::of(&game)
    }

    /// The inventory row of the item named `name`, focused.
    fn focused(overlay: &mut Overlay, views: &Views, name: &str) -> PackRow {
        let contents = views.contents();
        let rows = overlay.pack(&contents);
        let row = rows.iter().position(|row| row.view.name == name).unwrap();
        overlay.handle(OverlayInput::Focus(row), &contents);
        rows[row].clone()
    }

    #[test]
    fn enter_opens_the_action_menu_and_its_choice_runs() {
        let views = carrying(&["RatHide"]);
        let mut overlay = Overlay::new(Tab::Inventory);
        let item = focused(&mut overlay, &views, "rat hide").items[0];
        let contents = views.contents();

        assert_eq!(overlay.handle(OverlayInput::Select, &contents), None);
        let drawn = overlay.view(&contents);
        let menu: Vec<String> = drawn
            .lines
            .iter()
            .filter(|line| line.kind != LineKind::Plain)
            .map(|line| text::flat(&line.row))
            .collect();
        assert!(menu.contains(&"Do what?".to_string()), "{menu:?}");
        assert_eq!(drawn.hint, "Enter choose  Esc back");

        assert_eq!(overlay.handle(OverlayInput::Down, &contents), None);
        assert_eq!(
            overlay.handle(OverlayInput::Select, &contents),
            Some(OverlayAction::Act(PlayerAction::Drop(item)))
        );
    }

    #[test]
    fn a_verb_key_that_does_not_apply_says_so() {
        let views = carrying(&["RatHide"]);
        let mut overlay = Overlay::new(Tab::Inventory);
        focused(&mut overlay, &views, "rat hide");
        let contents = views.contents();
        assert!(overlay.handle(OverlayInput::Study, &contents).is_none());
        assert_eq!(overlay.notice(), Some("You can't study the rat hide."));
    }

    #[test]
    fn esc_closes_the_menu_without_acting() {
        let views = carrying(&["RatHide"]);
        let mut overlay = Overlay::new(Tab::Inventory);
        focused(&mut overlay, &views, "rat hide");
        let contents = views.contents();
        overlay.handle(OverlayInput::Select, &contents);
        assert_eq!(overlay.handle(OverlayInput::Close, &contents), None);
        let hint = overlay.view(&contents).hint;
        assert!(hint.starts_with("Enter actions"), "{hint}");
    }
}
