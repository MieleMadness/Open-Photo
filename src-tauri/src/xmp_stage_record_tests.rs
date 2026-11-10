#[cfg(all(test, windows))]
mod stage_record_tests {
    use super::step2_apply_tests::Fixture;
    use super::*;

    fn creations(db: &Connection) -> Vec<(String, String, String, i64)> {
        db.prepare("SELECT name,creator_identity,candidate_hash,candidate_bytes FROM xmp_stage_creations ORDER BY name")
            .unwrap().query_map([], |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?)))
            .unwrap().collect::<Result<Vec<_>,_>>().unwrap()
    }
    fn run(
        f: &mut Fixture,
        existing: bool,
        checkpoint: impl FnMut(&str, &Path) -> Result<(), String>,
    ) -> Result<(), String> {
        if existing {
            let (row, view) = f.proposal();
            apply_on(
                &mut f.db,
                "w",
                row.id,
                &view.fingerprint,
                &row.candidate_hash,
                checkpoint,
            )
            .map(|_| ())
        } else {
            fs::remove_file(f.sidecar()).unwrap();
            let result = batch_with_checkpoint(
                &mut f.db,
                "w".into(),
                f.root.to_str().unwrap().into(),
                vec![f.source.to_str().unwrap().into()],
                vec!["New".into()],
                checkpoint,
            )?;
            if result.errors.is_empty() {
                Ok(())
            } else {
                Err(result.errors.join("; "))
            }
        }
    }
    fn assert_empty_stage(f: &Fixture) {
        let entries = fs::read_dir(&f.root)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|s| s == "tmp"))
            .collect::<Vec<_>>();
        assert_eq!(entries.len(), 1);
        assert_eq!(fs::metadata(&entries[0]).unwrap().len(), 0);
    }
    #[test]
    fn creation_bindings_are_durable_before_bytes_or_original_moves() {
        for existing in [false, true] {
            let mut f = Fixture::new();
            let original = fs::read(f.sidecar()).unwrap();
            let database = f.root.join("user-data.sqlite");
            run(&mut f, existing, |point, path| {
                if point == "after_stage_binding_commit" {
                    let db = Connection::open(&database).unwrap();
                    let records = creations(&db);
                    assert_eq!(records.len(), 1);
                    let (name, creator, candidate_hash, candidate_bytes) = &records[0];
                    let held = fs::OpenOptions::new()
                        .read(true)
                        .open(path.with_file_name(name))
                        .unwrap();
                    assert_eq!(identity(&held).unwrap(), *creator);
                    assert_eq!(held.metadata().unwrap().len(), 0);
                    let row = list(&db, "w").unwrap().remove(0);
                    assert_eq!(*candidate_hash, row.candidate_hash);
                    assert_eq!(*candidate_bytes, row.candidate.len() as i64);
                    assert_eq!(path.exists(), existing);
                    return Err("stop after durable binding".into());
                }
                Ok(())
            })
            .unwrap_err();
            f.reopen();
            assert_eq!(creations(&f.db).len(), 1);
            assert_empty_stage(&f);
            if existing {
                assert_eq!(fs::read(f.sidecar()).unwrap(), original);
            } else {
                assert!(!f.sidecar().exists());
            }
        }
    }
    #[test]
    fn refused_insert_or_commit_preserves_original_and_unwritten_stage() {
        for existing in [false, true] {
            for insert_failure in [false, true] {
                let mut f = Fixture::new();
                let original = fs::read(f.sidecar()).unwrap();
                if insert_failure {
                    f.db.execute_batch("CREATE TRIGGER refuse_stage BEFORE INSERT ON xmp_stage_creations BEGIN SELECT RAISE(ABORT,'fixture refused creation journal'); END").unwrap();
                }
                run(&mut f, existing, |point, _| {
                    if point == "before_stage_binding_commit" {
                        Err("fixture commit refusal".into())
                    } else {
                        Ok(())
                    }
                })
                .unwrap_err();
                f.reopen();
                assert!(creations(&f.db).is_empty());
                assert_empty_stage(&f);
                if existing {
                    assert_eq!(fs::read(f.sidecar()).unwrap(), original);
                } else {
                    assert!(!f.sidecar().exists());
                }
                let row = list(&f.db, "w").unwrap().remove(0);
                assert!(row.integrity_error.is_none());
            }
        }
    }
    #[test]
    fn altered_creation_bindings_cannot_publish_or_move_original() {
        let changes = [
            "DELETE FROM xmp_stage_creations",
            "UPDATE xmp_stage_creations SET workspace='other'",
            "UPDATE xmp_stage_creations SET operation=operation+1",
            "UPDATE xmp_stage_creations SET name='other.tmp'",
            "UPDATE xmp_stage_creations SET format_version=3",
            "UPDATE xmp_stage_creations SET creator_identity='changed'",
            "UPDATE xmp_stage_creations SET parent_identity='changed'",
            "UPDATE xmp_stage_creations SET candidate_hash='changed'",
            "UPDATE xmp_stage_creations SET candidate_bytes=candidate_bytes+1",
            "UPDATE xmp_stage_creations SET intent_hash='changed'",
            "UPDATE xmp_stage_creations SET intent_state='changed'",
            "UPDATE xmp_stage_creations SET intent_backup_name='changed'",
            "UPDATE xmp_stage_creations SET intent_decision_hash='changed'",
        ];
        for existing in [false, true] {
            for sql in changes {
                let mut f = Fixture::new();
                let original = fs::read(f.sidecar()).unwrap();
                let database = f.root.join("user-data.sqlite");
                let error = run(&mut f, existing, |point, _| {
                    if point == "after_stage_binding_commit" {
                        Connection::open(&database)
                            .unwrap()
                            .execute_batch(sql)
                            .unwrap();
                    }
                    Ok(())
                })
                .unwrap_err();
                assert!(
                    error.contains("Staging creation record changed"),
                    "{sql}: {error}"
                );
                assert_empty_stage(&f);
                if existing {
                    assert_eq!(fs::read(f.sidecar()).unwrap(), original);
                } else {
                    assert!(!f.sidecar().exists());
                }
            }
        }
    }
    #[test]
    fn actual_sqlite_commit_failure_precedes_all_candidate_writes_and_moves() {
        for existing in [false, true] {
            let mut f = Fixture::new();
            let original = fs::read(f.sidecar()).unwrap();
            f.db.execute_batch("PRAGMA foreign_keys=ON;
                CREATE TABLE fixture_parent(id INTEGER PRIMARY KEY);
                CREATE TABLE fixture_commit_failure(id INTEGER REFERENCES fixture_parent(id) DEFERRABLE INITIALLY DEFERRED);
                CREATE TRIGGER fail_stage_commit AFTER INSERT ON xmp_stage_creations BEGIN INSERT INTO fixture_commit_failure VALUES(1); END;").unwrap();
            let error = run(&mut f, existing, |_, _| Ok(())).unwrap_err();
            assert!(error.contains("FOREIGN KEY constraint failed"), "{error}");
            f.reopen();
            assert!(creations(&f.db).is_empty());
            assert_empty_stage(&f);
            if existing {
                assert_eq!(fs::read(f.sidecar()).unwrap(), original);
            } else {
                assert!(!f.sidecar().exists());
            }
        }
    }
    #[test]
    fn newly_arrived_legacy_recovery_file_is_preserved_and_blocks_publication() {
        for existing in [false, true] {
            let mut f = Fixture::new();
            let original = fs::read(f.sidecar()).unwrap();
            let legacy = f.root.join("photo.jpg.xmp.openphoto.bak");
            let error = run(&mut f, existing, |point, _| {
                if point == "after_stage_binding_commit" {
                    fs::write(&legacy, b"foreign legacy recovery").unwrap();
                }
                Ok(())
            })
            .unwrap_err();
            assert!(error.contains("Legacy recovery files"), "{error}");
            assert_eq!(fs::read(legacy).unwrap(), b"foreign legacy recovery");
            assert_eq!(creations(&f.db).len(), 1);
            assert_empty_stage(&f);
            if existing {
                assert_eq!(fs::read(f.sidecar()).unwrap(), original);
            } else {
                assert!(!f.sidecar().exists());
            }
        }
    }
    #[test]
    fn renewed_transaction_rechecks_intent_and_authorization() {
        for existing in [false, true] {
            for sql in [
                "UPDATE xmp_operations SET state='cancelled'",
                "UPDATE xmp_operations SET candidate='changed',candidate_hash='changed'",
                "UPDATE xmp_operations SET source_hash='changed'",
                "UPDATE xmp_operations SET decision_hash='changed'",
                "UPDATE xmp_operations SET root='changed'",
                "UPDATE user_data SET value='[]'",
                "UPDATE xmp_folder_bindings SET identity='changed'",
            ] {
                let mut f = Fixture::new();
                let original = fs::read(f.sidecar()).unwrap();
                let database = f.root.join("user-data.sqlite");
                run(&mut f, existing, |point, _| {
                    if point == "after_stage_binding_commit" {
                        Connection::open(&database)
                            .unwrap()
                            .execute_batch(sql)
                            .unwrap();
                    }
                    Ok(())
                })
                .unwrap_err();
                assert_eq!(creations(&f.db).len(), 1);
                assert_empty_stage(&f);
                if existing {
                    assert_eq!(fs::read(f.sidecar()).unwrap(), original);
                } else {
                    assert!(!f.sidecar().exists());
                }
            }
        }
    }
    #[test]
    fn successful_publication_retains_creator_record_for_both_save_paths() {
        for existing in [false, true] {
            let mut f = Fixture::new();
            run(&mut f, existing, |_, _| Ok(())).unwrap();
            f.reopen();
            let records = creations(&f.db);
            assert_eq!(records.len(), 1);
            let (name, creator, digest, length) = &records[0];
            assert!(!f.root.join(name).exists());
            let current = fs::File::open(f.sidecar()).unwrap();
            assert_eq!(identity(&current).unwrap(), *creator);
            let bytes = fs::read(f.sidecar()).unwrap();
            assert_eq!(hash(&bytes), *digest);
            assert_eq!(bytes.len() as i64, *length);
            let row = list_history(&f.db, "w", true).unwrap().remove(0);
            assert_eq!(row.state, if existing { "applied" } else { "published" });
        }
    }
    #[test]
    fn retried_apply_appends_instead_of_replacing_the_previous_attempt() {
        let mut f = Fixture::new();
        let (row, view) = f.proposal();
        apply_on(
            &mut f.db,
            "w",
            row.id,
            &view.fingerprint,
            &row.candidate_hash,
            |point, _| {
                if point == "after_stage_flush" {
                    Err("fixture retained candidate".into())
                } else {
                    Ok(())
                }
            },
        )
        .unwrap_err();
        let first = creations(&f.db);
        assert_eq!(first.len(), 1);
        assert_eq!(
            fs::read(f.root.join(&first[0].0)).unwrap(),
            row.candidate.as_bytes()
        );
        let fresh = review_snapshot_on(&mut f.db, "w", row.id).unwrap();
        assert!(fresh.can_apply);
        f.apply(&row, &fresh).unwrap();
        f.reopen();
        let records = creations(&f.db);
        assert_eq!(records.len(), 2);
        assert!(records.contains(&first[0]));
        assert_eq!(
            fs::read(f.root.join(&first[0].0)).unwrap(),
            row.candidate.as_bytes()
        );
    }
    #[test]
    fn schema_upgrade_preserves_reviews_and_does_not_invent_old_creator_records() {
        let mut f = Fixture::new();
        let (row, _) = f.proposal();
        f.db.execute_batch("DROP TABLE xmp_stage_creations")
            .unwrap();
        schema(&f.db).unwrap();
        schema(&f.db).unwrap();
        assert_eq!(load_review(&f.db, "w", row.id).unwrap(), row);
        assert!(creations(&f.db).is_empty());
        assert!(
            review_snapshot_on(&mut f.db, "w", row.id)
                .unwrap()
                .can_apply
        );
    }
}
