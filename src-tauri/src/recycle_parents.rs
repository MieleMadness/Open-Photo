//! Bounded, metadata-only selected-path ancestors. Never an execution receipt.
use super::FolderObservation;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

const MAX_DEPTH: usize = 64;
const MAX_DIRECTORIES: usize = 128;
const MAX_PATHS: usize = 20;
pub(crate) struct ParentObservations {
    directories: BTreeMap<PathBuf, Option<FolderObservation>>,
    // Include already-retained roots in the total budget without opening them twice.
    root_count: usize,
}
impl ParentObservations {
    pub(crate) fn observe<'a>(
        paths: impl IntoIterator<Item = &'a Path>,
        roots: impl IntoIterator<Item = &'a Path>,
        check: &dyn Fn() -> Result<(), String>,
    ) -> Result<Self, String> {
        let planned = plan(paths, roots, check)?;
        let mut directories = BTreeMap::new();
        // BTree ordering opens ordinary parent prefixes before their children.
        // This retains observations, not locked name bindings or relative opens.
        for path in planned.directories.keys() {
            check()?;
            super::super::recycle_review::ordinary_checked(path, false, check)?;
            let observed = FolderObservation::observe_parent(path)?;
            super::super::recycle_review::ordinary_checked(path, false, check)?;
            directories.insert(path.clone(), observed);
        }
        check()?;
        Ok(Self {
            directories,
            root_count: planned.root_count,
        })
    }
    pub(crate) fn recheck(&self, check: &dyn Fn() -> Result<(), String>) -> Result<(), String> {
        if self.directories.len() + self.root_count > MAX_DIRECTORIES {
            return Err(
                "Parent observations exceed 128 directories; separate review required".into(),
            );
        }
        for (path, observed) in &self.directories {
            check()?;
            super::super::recycle_review::ordinary_checked(path, false, check)?;
            if let Some(observed) = observed {
                observed.recheck(path)?;
            }
        }
        check()
    }
    #[cfg(test)]
    pub(crate) fn count(&self) -> usize {
        self.directories.len() + self.root_count
    }
}

fn plan<'a>(
    paths: impl IntoIterator<Item = &'a Path>,
    roots: impl IntoIterator<Item = &'a Path>,
    check: &dyn Fn() -> Result<(), String>,
) -> Result<ParentObservations, String> {
    check()?;
    let mut roots_set = BTreeSet::new();
    let mut root_count = 0;
    for root in roots {
        check()?;
        if !root.is_absolute() {
            return Err("Parent observations require absolute selected roots".into());
        }
        roots_set.insert(root.to_path_buf());
        root_count += 1;
        if root_count > MAX_DIRECTORIES {
            return Err(
                "Parent observations exceed 128 directories; separate review required".into(),
            );
        }
    }
    let mut directories = BTreeMap::new();
    for (position, path) in paths.into_iter().enumerate() {
        check()?;
        if position >= MAX_PATHS {
            return Err("Parent observations exceed 20 selected paths".into());
        }
        if !path.is_absolute() {
            return Err("Parent observations require absolute selected paths".into());
        }
        let parent = path
            .parent()
            .ok_or("Selected original has no parent directory")?;
        for (depth, ancestor) in parent.ancestors().enumerate() {
            check()?;
            if depth >= MAX_DEPTH {
                return Err(
                    "Selected path exceeds 64 parent directories; separate review required".into(),
                );
            }
            if !roots_set.contains(ancestor) {
                directories.insert(ancestor.to_path_buf(), None);
            }
            if directories.len() + root_count > MAX_DIRECTORIES {
                return Err(
                    "Parent observations exceed 128 directories; separate review required".into(),
                );
            }
        }
    }
    check()?;
    Ok(ParentObservations {
        directories,
        root_count,
    })
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use std::{cell::Cell, fs};
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "openphoto-parent-observations-{}",
                crate::video_project::id()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn source(&self) -> PathBuf {
            self.0.join("selected/nested/photo.jpg")
        }
        fn prepare(&self) {
            fs::create_dir_all(self.0.join("selected/nested")).unwrap();
            fs::write(self.source(), b"synthetic original").unwrap();
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
    fn capture(path: &Path) -> ParentObservations {
        ParentObservations::observe([path], [], &|| Ok(())).unwrap()
    }
    #[test]
    fn shared_parents_are_observed_once_without_content_or_directory_enumeration() {
        let f = Fixture::new();
        f.prepare();
        let source = f.source();
        let copy = source.with_file_name("copy.jpg");
        fs::write(&copy, b"other").unwrap();
        let first = capture(&source);
        let both = ParentObservations::observe([source.as_path(), copy.as_path()], [], &|| Ok(()))
            .unwrap();
        assert_eq!(first.count(), both.count());
        both.recheck(&|| Ok(())).unwrap();
        assert_eq!(fs::read(source).unwrap(), b"synthetic original");
    }
    #[test]
    fn replacing_intermediate_parent_is_detected_even_if_the_selected_root_is_unchanged() {
        let f = Fixture::new();
        f.prepare();
        let source = f.source();
        let observed = capture(&source);
        let nested = f.0.join("selected/nested");
        let old = f.0.join("selected/old");
        fs::rename(&nested, &old).unwrap();
        fs::create_dir(&nested).unwrap();
        fs::rename(old.join("photo.jpg"), &source).unwrap();
        assert!(observed.recheck(&|| Ok(())).is_err());
        assert_eq!(fs::read(source).unwrap(), b"synthetic original");
    }
    #[test]
    fn replacing_an_ancestor_above_selected_root_is_detected() {
        let f = Fixture::new();
        f.prepare();
        let source = f.source();
        let observed = capture(&source);
        let ancestor = f.0.join("selected");
        let old = f.0.join("old");
        let moved = f.0.join("moved-nested");
        // Windows blocks moving an ancestor while a descendant is open.
        // Move that descendant first, replace its parent, then restore it.
        fs::rename(ancestor.join("nested"), &moved).unwrap();
        fs::rename(&ancestor, &old).unwrap();
        fs::create_dir(&ancestor).unwrap();
        fs::rename(&moved, ancestor.join("nested")).unwrap();
        assert!(observed.recheck(&|| Ok(())).is_err());
        assert_eq!(fs::read(source).unwrap(), b"synthetic original");
    }
    #[test]
    fn child_changes_are_not_misreported_as_parent_replacement() {
        let f = Fixture::new();
        f.prepare();
        let observed = capture(&f.source());
        fs::create_dir(f.0.join("selected/other")).unwrap();
        fs::write(f.0.join("selected/new.txt"), b"unrelated").unwrap();
        observed.recheck(&|| Ok(())).unwrap();
    }
    #[test]
    fn planning_enforces_depth_before_any_missing_path_is_opened() {
        let mut parent = PathBuf::from("C:\\");
        for _ in 0..63 {
            parent.push("missing");
        }
        let source = parent.join("photo.jpg");
        assert_eq!(
            plan([source.as_path()], [], &|| Ok(())).unwrap().count(),
            64
        );
        let deeper = parent.join("extra/photo.jpg");
        assert!(plan([deeper.as_path()], [], &|| Ok(()))
            .err()
            .unwrap()
            .contains("64 parent"));
    }
    #[test]
    fn planning_enforces_total_and_selected_path_limits_including_existing_roots() {
        let paths: Vec<_> = (0..20)
            .map(|i| PathBuf::from(format!("C:\\missing-{i}\\a\\b\\c\\d\\e\\f\\g\\photo.jpg")))
            .collect();
        assert!(plan(paths.iter().map(PathBuf::as_path), [], &|| Ok(()))
            .err()
            .unwrap()
            .contains("128 directories"));
        let p = Path::new("C:\\photo.jpg");
        assert!(plan(std::iter::repeat_n(p, 20), [], &|| Ok(())).is_ok());
        assert!(plan(std::iter::repeat_n(p, 21), [], &|| Ok(()))
            .err()
            .unwrap()
            .contains("20 selected"));
        let root = Path::new("C:\\");
        assert_eq!(
            plan([p], std::iter::repeat_n(root, 128), &|| Ok(()))
                .unwrap()
                .count(),
            128
        );
        assert!(plan([p], std::iter::repeat_n(root, 129), &|| Ok(()))
            .err()
            .unwrap()
            .contains("128 directories"));
        assert!(plan([Path::new("relative.jpg")], [], &|| Ok(())).is_err());
    }
    #[test]
    fn cancellation_precedes_opens_and_releases_a_partially_observed_prefix() {
        let f = Fixture::new();
        f.prepare();
        let source = f.source();
        let planned = Cell::new(0);
        let prepared = plan([source.as_path()], [], &|| {
            planned.set(planned.get() + 1);
            Ok(())
        })
        .unwrap();
        let metadata_checks = Cell::new(0);
        super::super::super::recycle_review::ordinary_checked(
            prepared.directories.keys().next().unwrap(),
            false,
            &|| {
                metadata_checks.set(metadata_checks.get() + 1);
                Ok(())
            },
        )
        .unwrap();
        let cancel_at = planned.get() + 2 + 2 * metadata_checks.get();
        let calls = Cell::new(0);
        let error = ParentObservations::observe([source.as_path()], [], &|| {
            calls.set(calls.get() + 1);
            if calls.get() == cancel_at {
                Err("synthetic cancellation".into())
            } else {
                Ok(())
            }
        })
        .err()
        .unwrap();
        assert_eq!(error, "synthetic cancellation");
        assert_eq!(
            ParentObservations::observe([Path::new("C:\\missing\\photo.jpg")], [], &|| Err(
                "cancel before open".into()
            ))
            .err()
            .unwrap(),
            "cancel before open"
        );
        assert_eq!(fs::read(source).unwrap(), b"synthetic original");
    }
    #[test]
    fn missing_parent_and_junction_paths_cannot_become_successful_observations() {
        let f = Fixture::new();
        f.prepare();
        assert!(ParentObservations::observe(
            [f.0.join("missing/photo.jpg").as_path()],
            [],
            &|| Ok(())
        )
        .is_err());
        let target = f.0.join("target");
        fs::create_dir(&target).unwrap();
        fs::write(target.join("sentinel"), b"preserved").unwrap();
        let link = f.0.join("link");
        let result = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(&target)
            .output()
            .unwrap();
        assert!(result.status.success(), "{result:?}");
        assert!(
            ParentObservations::observe([link.join("photo.jpg").as_path()], [], &|| Ok(()))
                .is_err()
        );
        assert_eq!(fs::read(target.join("sentinel")).unwrap(), b"preserved");
        fs::remove_dir(link).unwrap();
    }
}
