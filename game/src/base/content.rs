//! Content loads in one phase: each kind of content is a [`Table`] its module
//! owns, a [`Loader`] builds the ones asked for (and what they need) once each
//! from one [`Source`], and only the source touches the disk (ADR 0042).

use std::any::{Any, TypeId};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::de::DeserializeOwned;

use crate::base::blueprint::BlueprintError;
use crate::base::blueprints::ron_options;
use crate::base::{spark, vault};
use crate::damage_type::DamageTypeTable;

/// Where content comes from. Paths are relative to the content root and
/// `/`-separated (`"entities"`, `"telling/angles.ron"`).
pub trait Source {
    /// The text of the file; `None` when it is absent.
    fn read(&self, path: &str) -> Result<Option<String>, BlueprintError>;
    /// The sorted stems of the `*.ron` files in `dir`; `None` when there is no
    /// such folder.
    fn list(&self, dir: &str) -> Result<Option<Vec<String>>, BlueprintError>;
    /// The directory on disk the content sits in, if any: the one thing a
    /// table may resolve a path against (`tiles.ron`'s atlas image).
    fn root(&self) -> Option<&Path> {
        None
    }
}

/// A directory on disk.
pub struct Dir {
    root: PathBuf,
}

impl Dir {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn path(&self, rel: &str) -> PathBuf {
        rel.split('/')
            .fold(self.root.clone(), |path, part| path.join(part))
    }
}

impl Source for Dir {
    fn root(&self) -> Option<&Path> {
        Some(&self.root)
    }

    fn read(&self, path: &str) -> Result<Option<String>, BlueprintError> {
        let full = self.path(path);
        match std::fs::read_to_string(&full) {
            Ok(text) => Ok(Some(text)),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(BlueprintError::Io(full, err)),
        }
    }

    fn list(&self, dir: &str) -> Result<Option<Vec<String>>, BlueprintError> {
        let full = self.path(dir);
        let entries = match std::fs::read_dir(&full) {
            Ok(entries) => entries,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(err) => return Err(BlueprintError::Io(full, err)),
        };
        let mut stems = Vec::new();
        for entry in entries {
            let path = entry
                .map_err(|err| BlueprintError::Io(full.clone(), err))?
                .path();
            if path.extension().is_none_or(|ext| ext != "ron") {
                continue;
            }
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                stems.push(stem.to_string());
            }
        }
        stems.sort();
        Ok(Some(stems))
    }
}

/// Files in memory, by path: for tests and tools that never touch the disk.
#[derive(Default)]
pub struct Files {
    files: BTreeMap<String, String>,
}

impl Files {
    pub fn new<'a>(files: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        Self {
            files: files
                .into_iter()
                .map(|(path, text)| (path.to_string(), text.to_string()))
                .collect(),
        }
    }
}

impl Source for Files {
    fn read(&self, path: &str) -> Result<Option<String>, BlueprintError> {
        Ok(self.files.get(path).cloned())
    }

    fn list(&self, dir: &str) -> Result<Option<Vec<String>>, BlueprintError> {
        let prefix = format!("{}/", dir.trim_end_matches('/'));
        let mut any = false;
        let mut stems = Vec::new();
        for path in self.files.keys() {
            let Some(rest) = path.strip_prefix(&prefix) else {
                continue;
            };
            any = true;
            if let Some(stem) = rest.strip_suffix(".ron")
                && !stem.contains('/')
            {
                stems.push(stem.to_string());
            }
        }
        stems.sort();
        Ok(any.then_some(stems))
    }
}

fn parse<T: DeserializeOwned>(path: &str, text: &str) -> Result<T, BlueprintError> {
    ron_options()
        .from_str(text)
        .map_err(|err| BlueprintError::Parse(PathBuf::from(path), Box::new(err)))
}

/// A file that must be there: absent is an `Io` error naming the path.
pub fn required<T: DeserializeOwned>(src: &dyn Source, path: &str) -> Result<T, BlueprintError> {
    match src.read(path)? {
        Some(text) => parse(path, &text),
        None => Err(BlueprintError::Io(
            Path::new(path).to_path_buf(),
            std::io::Error::new(std::io::ErrorKind::NotFound, "no such file"),
        )),
    }
}

/// A file with a default: absent is `None`.
pub fn optional<T: DeserializeOwned>(
    src: &dyn Source,
    path: &str,
) -> Result<Option<T>, BlueprintError> {
    src.read(path)?.map(|text| parse(path, &text)).transpose()
}

/// Every `*.ron` file in a folder, by stem; empty when the folder is absent.
pub fn folder<T: DeserializeOwned>(
    src: &dyn Source,
    dir: &str,
) -> Result<BTreeMap<String, T>, BlueprintError> {
    let mut out = BTreeMap::new();
    for stem in src.list(dir)?.unwrap_or_default() {
        let path = format!("{dir}/{stem}.ron");
        out.insert(stem, required(src, &path)?);
    }
    Ok(out)
}

/// One table of the game's content from `data`, with what it needs, for the
/// tests of the module that owns it.
#[cfg(test)]
pub(crate) fn table<T: Table>(data: &Path) -> Result<T, BlueprintError> {
    let mut loader = Loader::all();
    loader.wanted.clear();
    loader.want::<T>();
    let got = loader.load(&Dir::new(data))?;
    got.require::<T>().cloned()
}

/// What a table that names damage types needs: the loader builds it inside
/// `damage_type::scoped`.
pub(crate) fn after_damage_types() -> Vec<TypeId> {
    vec![TypeId::of::<DamageTypeTable>()]
}

/// One kind of content, owned by the module that reads it.
pub trait Table: Clone + Send + Sync + 'static {
    const NAME: &'static str;

    /// The tables `build` reads from `got` (built with `TypeId::of`).
    fn needs() -> Vec<TypeId> {
        Vec::new()
    }

    fn build(src: &dyn Source, got: &Content) -> Result<Self, BlueprintError>;
}

/// The tables built so far, cloned cheaply. A `BTreeMap` keeps iteration
/// deterministic (ADR 0005).
#[derive(Clone, Default)]
pub struct Content {
    tables: BTreeMap<TypeId, Arc<dyn Any + Send + Sync>>,
}

impl Content {
    /// `T` need not be a `Table` yet: the loader reads `DamageTypeTable` here
    /// before slice 2 makes it one.
    pub fn get<T: Any + Send + Sync>(&self) -> Option<&T> {
        self.tables
            .get(&TypeId::of::<T>())
            .and_then(|table| table.downcast_ref::<T>())
    }

    /// Stores `value` by its type, replacing any earlier one.
    pub fn insert<T: Any + Send + Sync>(&mut self, value: T) {
        self.tables.insert(TypeId::of::<T>(), Arc::new(value));
    }

    pub fn require<T: Table>(&self) -> Result<&T, BlueprintError> {
        self.get::<T>().ok_or(BlueprintError::Missing(T::NAME))
    }
}

type BuildFn = fn(&dyn Source, &Content) -> Result<Arc<dyn Any + Send + Sync>, BlueprintError>;

struct Entry {
    id: TypeId,
    name: &'static str,
    needs: Vec<TypeId>,
    build: BuildFn,
}

/// Collects the tables asked for, adds what they need and builds each once.
#[derive(Default)]
pub struct Loader {
    registered: Vec<Entry>,
    wanted: Vec<TypeId>,
}

impl Loader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Every table the game has, in the order content was once read, all
    /// wanted.
    pub fn all() -> Self {
        use crate::base::blueprints::RawEntities;
        use crate::base::camp::{CampFile, Settlement};
        use crate::base::craft::Crafting;
        use crate::base::discovery::DiscoveryDefs;
        use crate::base::dungeon::Dungeon;
        use crate::base::explain::ExplanationsDef;
        use crate::base::find::FindDef;
        use crate::base::hint::Hints;
        use crate::base::legacy::Legacy;
        use crate::base::means_table::MeansTable;
        use crate::base::origin::OriginDef;
        use crate::base::phase::Phase;
        use crate::base::rarity::Rarities;
        use crate::base::reasons::Reasons;
        use crate::base::skill_book::SkillBook;
        use crate::base::telling::Words;
        use crate::base::thought::ThoughtsDef;
        use crate::base::tiles::Tiles;
        let mut loader = Self::new();
        loader
            .register::<DamageTypeTable>()
            .register::<SkillBook>()
            .register::<Words>()
            .register::<RawEntities>()
            .register::<DiscoveryDefs>()
            .register::<spark::SparkTable>()
            .register::<ThoughtsDef>()
            .register::<ExplanationsDef>()
            .register::<Tiles>()
            .register::<Vec<OriginDef>>()
            .register::<Vec<Phase>>()
            .register::<BTreeMap<String, Dungeon>>()
            .register::<Rarities>()
            .register::<BTreeMap<String, vault::Vault>>()
            .register::<Legacy>()
            .register::<Reasons>()
            .register::<Hints>()
            .register::<MeansTable>()
            .register::<Crafting>()
            .register::<Vec<FindDef>>()
            .register::<CampFile>()
            .register::<Settlement>();
        loader
            .want::<DamageTypeTable>()
            .want::<SkillBook>()
            .want::<Words>()
            .want::<RawEntities>()
            .want::<DiscoveryDefs>()
            .want::<spark::SparkTable>()
            .want::<ThoughtsDef>()
            .want::<ExplanationsDef>()
            .want::<Tiles>()
            .want::<Vec<OriginDef>>()
            .want::<Vec<Phase>>()
            .want::<BTreeMap<String, Dungeon>>()
            .want::<Rarities>()
            .want::<BTreeMap<String, vault::Vault>>()
            .want::<Legacy>()
            .want::<Reasons>()
            .want::<Hints>()
            .want::<MeansTable>()
            .want::<Crafting>()
            .want::<Vec<FindDef>>()
            .want::<CampFile>()
            .want::<Settlement>();
        loader
    }

    /// Makes `T` known, in registration order (which breaks ordering ties).
    pub fn register<T: Table>(&mut self) -> &mut Self {
        let id = TypeId::of::<T>();
        if !self.registered.iter().any(|entry| entry.id == id) {
            self.registered.push(Entry {
                id,
                name: T::NAME,
                needs: T::needs(),
                build: |src, got| Ok(Arc::new(T::build(src, got)?)),
            });
        }
        self
    }

    pub fn want<T: Table>(&mut self) -> &mut Self {
        self.wanted.push(TypeId::of::<T>());
        self
    }

    /// Builds what was wanted and what it needs, needs first. A need that is
    /// not registered, or a cycle, is `Missing` and refused before any read.
    pub fn load(&self, src: &dyn Source) -> Result<Content, BlueprintError> {
        let order = self.order()?;
        let damage = TypeId::of::<DamageTypeTable>();
        let mut got = Content::default();
        for entry in order {
            let built = if entry.needs.contains(&damage) {
                let table = got
                    .get::<DamageTypeTable>()
                    .ok_or(BlueprintError::Missing(entry.name))?
                    .clone();
                crate::damage_type::scoped(&table, || (entry.build)(src, &got))?
            } else {
                (entry.build)(src, &got)?
            };
            got.tables.insert(entry.id, built);
        }
        Ok(got)
    }

    /// The wanted tables and their needs, each after its needs; ties by
    /// registration order.
    fn order(&self) -> Result<Vec<&Entry>, BlueprintError> {
        let find = |id: &TypeId, by: &'static str| {
            self.registered
                .iter()
                .position(|entry| entry.id == *id)
                .ok_or(BlueprintError::Missing(by))
        };
        let mut include = vec![false; self.registered.len()];
        let mut stack = Vec::new();
        for id in &self.wanted {
            stack.push(find(id, "wanted table")?);
        }
        while let Some(index) = stack.pop() {
            if std::mem::replace(&mut include[index], true) {
                continue;
            }
            let entry = &self.registered[index];
            for need in &entry.needs {
                stack.push(find(need, entry.name)?);
            }
        }
        let mut done = vec![false; self.registered.len()];
        let mut order = Vec::new();
        loop {
            let next = (0..self.registered.len()).find(|&i| {
                include[i]
                    && !done[i]
                    && self.registered[i].needs.iter().all(|need| {
                        self.registered
                            .iter()
                            .position(|entry| entry.id == *need)
                            .is_some_and(|j| done[j])
                    })
            });
            match next {
                Some(i) => {
                    done[i] = true;
                    order.push(&self.registered[i]);
                }
                None => break,
            }
        }
        if let Some(stuck) = (0..self.registered.len()).find(|&i| include[i] && !done[i]) {
            return Err(BlueprintError::Missing(self.registered[stuck].name));
        }
        Ok(order)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[derive(Clone)]
    struct A(i32);
    #[derive(Clone)]
    struct B(i32);
    #[derive(Clone)]
    struct C(i32);

    /// Counts reads, so a table built twice shows.
    struct Counting(Files, AtomicUsize);
    impl Source for Counting {
        fn read(&self, path: &str) -> Result<Option<String>, BlueprintError> {
            self.1.fetch_add(1, Ordering::SeqCst);
            self.0.read(path)
        }
        fn list(&self, dir: &str) -> Result<Option<Vec<String>>, BlueprintError> {
            self.0.list(dir)
        }
    }

    impl Table for A {
        const NAME: &'static str = "a";
        fn build(src: &dyn Source, _: &Content) -> Result<Self, BlueprintError> {
            Ok(A(required(src, "a.ron")?))
        }
    }

    impl Table for B {
        const NAME: &'static str = "b";
        fn needs() -> Vec<TypeId> {
            vec![TypeId::of::<A>()]
        }
        fn build(_: &dyn Source, got: &Content) -> Result<Self, BlueprintError> {
            Ok(B(got.require::<A>()?.0 + 1))
        }
    }

    impl Table for C {
        const NAME: &'static str = "c";
        fn needs() -> Vec<TypeId> {
            vec![TypeId::of::<A>()]
        }
        fn build(_: &dyn Source, got: &Content) -> Result<Self, BlueprintError> {
            Ok(C(got.require::<A>()?.0 + 2))
        }
    }

    fn files() -> Files {
        Files::new([("a.ron", "5")])
    }

    #[test]
    fn a_shared_need_is_built_once() {
        let mut loader = Loader::new();
        loader.register::<A>().register::<B>().register::<C>();
        loader.want::<B>().want::<C>();
        let src = Counting(files(), AtomicUsize::new(0));
        let got = loader.load(&src).unwrap();
        assert_eq!(src.1.load(Ordering::SeqCst), 1);
        assert_eq!(got.get::<B>().unwrap().0, 6);
        assert_eq!(got.get::<C>().unwrap().0, 7);
    }

    #[test]
    fn needs_are_built_before_the_table_that_needs_them() {
        // B is registered first but needs A.
        let mut loader = Loader::new();
        loader.register::<B>().register::<A>();
        loader.want::<B>();
        assert_eq!(loader.load(&files()).unwrap().get::<B>().unwrap().0, 6);
    }

    struct Unreadable;
    impl Source for Unreadable {
        fn read(&self, _: &str) -> Result<Option<String>, BlueprintError> {
            panic!("read before the order was settled");
        }
        fn list(&self, _: &str) -> Result<Option<Vec<String>>, BlueprintError> {
            panic!("list before the order was settled");
        }
    }

    #[derive(Clone)]
    struct P;
    #[derive(Clone)]
    struct Q;

    impl Table for P {
        const NAME: &'static str = "p";
        fn needs() -> Vec<TypeId> {
            vec![TypeId::of::<Q>()]
        }
        fn build(_: &dyn Source, _: &Content) -> Result<Self, BlueprintError> {
            Ok(P)
        }
    }

    impl Table for Q {
        const NAME: &'static str = "q";
        fn needs() -> Vec<TypeId> {
            vec![TypeId::of::<P>()]
        }
        fn build(_: &dyn Source, _: &Content) -> Result<Self, BlueprintError> {
            Ok(Q)
        }
    }

    #[test]
    fn a_cycle_is_refused_before_any_read() {
        let mut loader = Loader::new();
        loader.register::<P>().register::<Q>().want::<P>();
        assert!(matches!(
            loader.load(&Unreadable),
            Err(BlueprintError::Missing(_))
        ));
    }

    #[test]
    fn an_unregistered_need_is_refused_before_any_read() {
        let mut loader = Loader::new();
        loader.register::<B>().want::<B>();
        assert!(matches!(
            loader.load(&Unreadable),
            Err(BlueprintError::Missing("b"))
        ));
    }

    #[test]
    fn optional_absent_is_none_and_required_absent_names_the_path() {
        let src = files();
        assert_eq!(optional::<i32>(&src, "none.ron").unwrap(), None);
        assert_eq!(optional::<i32>(&src, "a.ron").unwrap(), Some(5));
        match required::<i32>(&src, "none.ron") {
            Err(BlueprintError::Io(path, _)) => assert_eq!(path, PathBuf::from("none.ron")),
            other => panic!("expected Io, got {:?}", other.map(|_| ())),
        }
    }

    #[test]
    fn a_folder_lists_stems_in_order_and_skips_other_names() {
        let src = Files::new([
            ("d/b.ron", "2"),
            ("d/a.ron", "1"),
            ("d/notes.txt", "x"),
            ("d/sub/c.ron", "3"),
            ("e/z.ron", "9"),
        ]);
        let got = folder::<i32>(&src, "d").unwrap();
        assert_eq!(
            got.into_iter().collect::<Vec<_>>(),
            [("a".to_string(), 1), ("b".to_string(), 2)]
        );
        assert!(folder::<i32>(&src, "missing").unwrap().is_empty());
        assert_eq!(src.list("missing").unwrap(), None);
    }

    #[test]
    fn a_partial_load_holds_only_what_was_wanted_and_its_needs() {
        let mut loader = Loader::new();
        loader.register::<A>().register::<B>().register::<C>();
        loader.want::<B>();
        let got = loader.load(&files()).unwrap();
        assert!(got.get::<A>().is_some());
        assert!(got.get::<B>().is_some());
        assert!(got.get::<C>().is_none());
        assert!(matches!(
            got.require::<C>(),
            Err(BlueprintError::Missing("c"))
        ));
    }

    #[test]
    fn dir_reads_a_file_and_lists_a_folder() {
        let root = std::env::temp_dir().join("content_dir_reads_a_file_and_lists_a_folder");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("d")).unwrap();
        std::fs::write(root.join("top.ron"), "7").unwrap();
        std::fs::write(root.join("d/b.ron"), "2").unwrap();
        std::fs::write(root.join("d/a.ron"), "1").unwrap();
        std::fs::write(root.join("d/skip.txt"), "x").unwrap();
        let dir = Dir::new(&root);
        assert_eq!(required::<i32>(&dir, "top.ron").unwrap(), 7);
        assert_eq!(dir.read("none.ron").unwrap(), None);
        assert_eq!(dir.list("d").unwrap(), Some(vec!["a".into(), "b".into()]));
        assert_eq!(dir.list("none").unwrap(), None);
        let _ = std::fs::remove_dir_all(&root);
    }
}
