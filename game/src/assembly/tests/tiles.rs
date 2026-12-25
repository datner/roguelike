use crate::base::blueprint::BlueprintError;
use crate::base::tiles::*;
use crate::map::Tile;
use std::collections::BTreeMap;
use std::path::PathBuf;

fn data() -> PathBuf {
    crate::testkit::data()
}

#[test]
fn the_shipped_table_loads_and_names_its_terrain() {
    let tiles = crate::testkit::table::<Tiles>(&data()).unwrap();
    assert!(tiles.atlas.ends_with("tiles.png"));
    assert!(tiles.atlas.exists(), "the atlas ships beside the table");
    let floor = tiles.terrain(Tile::Floor).unwrap();
    assert_eq!(Some(floor), tiles.id("floor"));
    assert!(!tiles.get(floor).unwrap().frames.is_empty());
}

#[test]
fn a_new_game_shows_sprites_in_view_and_glyphs_from_memory() {
    let data = data();
    // Without the camp: a floor larger than the view, so the camera
    // follows the player.
    let blueprints = crate::base::camp::with_camp(crate::testkit::load(&data).unwrap(), None);
    let mut state = crate::start::new(3, blueprints).unwrap();
    let tiles = state.blueprints.tiles().clone();
    let view = crate::state::render_view(&state, 40, 20);
    let centre = view.get(20, 10).unwrap();
    assert_eq!(centre.glyph, '☺', "the camera follows the player");
    assert_eq!(centre.sprite, tiles.id("player"));

    // Forget the view: what was seen is remembered, as glyphs.
    state.board.memory.visible =
        crate::map::Grid::new(state.board.terrain.width, state.board.terrain.height, false);
    let view = crate::state::render_view(&state, 40, 20);
    assert!((0..20).all(|y| (0..40).all(|x| view.get(x, y).unwrap().sprite.is_none())));
}

#[test]
fn a_blueprint_naming_an_unknown_sprite_fails_at_load() {
    use crate::blueprint::{Blueprint, Blueprints, ComponentDef};
    use crate::cell::Rgb;
    use crate::entity::Appearance;
    let raw = BTreeMap::from([(
        "Ghost".to_string(),
        Blueprint {
            inherits: None,
            components: vec![ComponentDef::Appearance(Appearance {
                glyph: 'G',
                fg: Rgb(1, 1, 1),
                bg: Rgb(0, 0, 0),
                sprite: Some("ghost".into()),
            })],
            equipment: None,
            spells: None,
            techniques: None,
            style: None,
        },
    )]);
    let loaded = Blueprints::resolve(raw)
        .unwrap()
        .with_tiles(crate::testkit::table::<Tiles>(&data()).unwrap());
    assert!(matches!(
        loaded,
        Err(BlueprintError::UnknownSprite { owner, sprite }) if owner == "Ghost" && sprite == "ghost"
    ));
}

#[test]
fn frames_turn_over_on_the_clock() {
    let sprite = Sprite {
        frames: vec![(0, 0), (1, 0), (2, 0)],
        frame_ms: 100,
    };
    assert_eq!(sprite.frame(0), (0, 0));
    assert_eq!(sprite.frame(150), (1, 0));
    assert_eq!(sprite.frame(320), (0, 0));
    let still = Sprite {
        frames: vec![(4, 2), (5, 2)],
        frame_ms: 0,
    };
    assert_eq!(still.frame(10_000), (4, 2));
}

fn load(text: &str) -> Result<Tiles, BlueprintError> {
    let files = crate::content::Files::new([("tiles.ron", text)]);
    <Tiles as crate::content::Table>::build(&files, &crate::content::Content::default())
}

#[test]
fn a_bad_table_fails_at_load() {
    let unknown = load(r#"(atlas: "a.png", cell: (8, 16), terrain: {Wall: "brick"}, sprites: {})"#);
    assert!(
        matches!(unknown, Err(BlueprintError::UnknownSprite { sprite, .. }) if sprite == "brick")
    );
    let empty = load(r#"(atlas: "a.png", cell: (8, 16), sprites: { "x": (frames: []) })"#);
    assert!(matches!(empty, Err(BlueprintError::SpriteWithoutFrames(name)) if name == "x"));
}
