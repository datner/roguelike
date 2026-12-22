//! Sprites (ADR 0023): `data/tiles.ron` names cells of an atlas image, one or more frames each, and which sprite each terrain uses; an `Appearance` names its sprite. Loaded and checked with the blueprints, so a missing name fails at load, never in play. Drawing them, and the clock that turns frames, is a frontend's.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::Deserialize;

use crate::base::blueprint::BlueprintError;
use crate::map::Tile;

/// A sprite, by its place in `Tiles`. Assigned at load, never saved:
/// `Appearance` keeps the name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SpriteId(u16);

/// A sprite's frames, as cells of the atlas (column, row), shown
/// `frame_ms` each in turn; one frame means it stands still.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Sprite {
    pub frames: Vec<(u32, u32)>,
    #[serde(default)]
    pub frame_ms: u32,
}

impl Sprite {
    /// The atlas cell to show `elapsed_ms` into the animation.
    pub fn frame(&self, elapsed_ms: u64) -> (u32, u32) {
        let count = self.frames.len().max(1) as u64;
        let index = match self.frame_ms {
            0 => 0,
            ms => (elapsed_ms / u64::from(ms)) % count,
        };
        self.frames
            .get(usize::try_from(index).unwrap_or(0))
            .copied()
            .unwrap_or((0, 0))
    }
}

#[derive(Debug, Clone, Deserialize)]
struct TilesDef {
    atlas: PathBuf,
    cell: (u32, u32),
    /// Which sprite a kind of terrain uses; one left out is drawn as its
    /// glyph.
    #[serde(default)]
    terrain: BTreeMap<Tile, String>,
    sprites: BTreeMap<String, Sprite>,
}

/// The sprite table. Empty when content has none; then every frontend
/// shows glyphs.
#[derive(Debug, Clone, Default)]
pub struct Tiles {
    /// The atlas image, resolved against the data directory.
    pub atlas: PathBuf,
    /// One atlas cell in pixels.
    pub cell: (u32, u32),
    sprites: Vec<Sprite>,
    ids: BTreeMap<String, SpriteId>,
    terrain: BTreeMap<Tile, SpriteId>,
}

impl crate::content::Table for Tiles {
    const NAME: &'static str = "tiles";

    fn needs() -> Vec<std::any::TypeId> {
        vec![std::any::TypeId::of::<crate::damage_type::DamageTypeTable>()]
    }

    fn build(
        src: &dyn crate::content::Source,
        _: &crate::content::Content,
    ) -> Result<Self, BlueprintError> {
        let def: TilesDef = crate::content::required(src, "tiles.ron")?;
        let atlas = src
            .root()
            .map_or_else(|| def.atlas.clone(), |root| root.join(&def.atlas));
        Self::from_def(def, atlas)
    }
}

impl Tiles {
    /// Builds from `tiles.ron`. Every sprite needs a frame, and terrain may
    /// only name sprites listed.
    fn from_def(def: TilesDef, atlas: PathBuf) -> Result<Self, BlueprintError> {
        let mut tiles = Self {
            atlas,
            cell: def.cell,
            ..Self::default()
        };
        for (name, sprite) in def.sprites {
            if sprite.frames.is_empty() {
                return Err(BlueprintError::SpriteWithoutFrames(name));
            }
            let id = SpriteId(
                u16::try_from(tiles.sprites.len()).map_err(|_| BlueprintError::TooManySprites)?,
            );
            tiles.sprites.push(sprite);
            tiles.ids.insert(name, id);
        }
        for (tile, name) in def.terrain {
            let id = tiles.id(&name).ok_or(BlueprintError::UnknownSprite {
                owner: "terrain".into(),
                sprite: name,
            })?;
            tiles.terrain.insert(tile, id);
        }
        Ok(tiles)
    }

    pub fn id(&self, name: &str) -> Option<SpriteId> {
        self.ids.get(name).copied()
    }

    pub fn get(&self, id: SpriteId) -> Option<&Sprite> {
        self.sprites.get(usize::from(id.0))
    }

    pub(crate) fn terrain(&self, tile: Tile) -> Option<SpriteId> {
        self.terrain.get(&tile).copied()
    }
}
