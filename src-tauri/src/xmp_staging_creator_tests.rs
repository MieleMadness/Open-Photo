#[cfg(all(test, windows))]
mod staging_creator_tests {
    use super::step2_apply_tests::Fixture;
    use super::*;
    fn stage(path: &Path) -> PathBuf {
        fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| {
                p.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with(".openphoto-xmp-")
                    && p.extension().is_some_and(|s| s == "tmp")
            })
            .unwrap()
    }
    #[test]
    fn alias_during_handoff_refuses_publication_and_restores_exact_original() {
        let mut f = Fixture::new();
        let (row, view) = f.proposal();
        let original = fs::read(f.sidecar()).unwrap();
        let mut retained = None;
        let result = apply_on(
            &mut f.db,
            "w",
            row.id,
            &view.fingerprint,
            &row.candidate_hash,
            |point, path| {
                if point == "before_stage_reopen" {
                    let file = stage(path);
                    let alias = file.with_file_name("stage-alias.tmp");
                    fs::hard_link(&file, &alias).unwrap();
                    retained = Some((file, alias));
                }
                Ok(())
            },
        );
        assert!(result.unwrap_err().contains("aliases"));
        assert_eq!(fs::read(f.sidecar()).unwrap(), original);
        let (file, alias) = retained.unwrap();
        assert_eq!(fs::read(file).unwrap(), row.candidate.as_bytes());
        assert_eq!(fs::read(alias).unwrap(), row.candidate.as_bytes());
        let saved = load_review(&f.db, "w", row.id).unwrap();
        assert_eq!(saved.state, "review_required");
        assert_eq!(saved.original, row.original);
        assert_eq!(saved.candidate, row.candidate);
    }
    #[test]
    fn path_replacement_before_creator_pin_preserves_owned_and_foreign_stages() {
        let mut f = Fixture::new();
        let (row, view) = f.proposal();
        let original = fs::read(f.sidecar()).unwrap();
        let mut retained = None;
        let result = apply_on(
            &mut f.db,
            "w",
            row.id,
            &view.fingerprint,
            &row.candidate_hash,
            |point, path| {
                if point == "after_stage_flush" {
                    let file = stage(path);
                    let owned = file.with_file_name("owned-stage-retained.tmp");
                    fs::rename(&file, &owned).unwrap();
                    fs::write(&file, b"foreign stage").unwrap();
                    retained = Some((file, owned));
                }
                Ok(())
            },
        );
        assert!(result
            .unwrap_err()
            .contains("identity changed before creator pin"));
        assert_eq!(fs::read(f.sidecar()).unwrap(), original);
        let (foreign, owned) = retained.unwrap();
        assert_eq!(fs::read(foreign).unwrap(), b"foreign stage");
        assert_eq!(fs::read(owned).unwrap(), row.candidate.as_bytes());
        let saved = load_review(&f.db, "w", row.id).unwrap();
        assert_eq!(saved.state, "review_required");
        assert_eq!(saved.original, row.original);
        assert_eq!(saved.candidate, row.candidate);
    }
}
