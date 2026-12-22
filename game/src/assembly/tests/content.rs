use crate::base::blueprint::BlueprintError;
use crate::base::blueprints::ron_options;
use crate::damage_type::DamageTypeTable;
use crate::testkit;
use serde::de::DeserializeOwned;
use std::any::{Any, TypeId};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::base::content::*;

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
