//! What one library file really adds to a review, for the limits in the roadmap.
use super::tests::{settings, ROOT};
use super::*;
use rusqlite::params;

/// Every AI store, with the columns and keys the app creates.
struct Library {
    work: Connection,
    vectors: Connection,
    text: Connection,
    people: Connection,
}
fn version() -> String {
    format!("source-v1:4000000:1700000000:123456700:{}", "a".repeat(64))
}
fn model() -> String {
    // The real keys hold one or two SHA-256 values and policy names.
    "m".repeat(200)
}
impl Library {
    fn new() -> Self {
        let open = |sql: &str| {
            let db = Connection::open_in_memory().unwrap();
            db.execute_batch(sql).unwrap();
            crate::source_version::initialize(&db).unwrap();
            db
        };
        let vectors = Connection::open_in_memory().unwrap();
        crate::ai_embeddings::initialize(&vectors).unwrap();
        Self {
            work: open("CREATE TABLE jobs(workspace TEXT,root TEXT,path TEXT,modified INTEGER,bytes INTEGER,service TEXT,model TEXT,status TEXT,error TEXT,attempted INTEGER,source_version TEXT,PRIMARY KEY(workspace,root,path,service))"),
            vectors,
            text: open("CREATE TABLE ocr_index(root TEXT,path TEXT,modified_unix INTEGER,detector_key TEXT,recognizer_key TEXT,text TEXT,regions_json TEXT,PRIMARY KEY(root,path))"),
            people: open("CREATE TABLE people(id TEXT PRIMARY KEY,name TEXT);CREATE TABLE person_faces(face_key TEXT PRIMARY KEY,person_id TEXT);CREATE TABLE face_index_state(root TEXT,path TEXT,modified_unix INTEGER,detector_key TEXT,embedder_key TEXT,faces INTEGER,PRIMARY KEY(root,path));CREATE TABLE face_embeddings(root TEXT,path TEXT,face_index INTEGER,modified_unix INTEGER,detector_key TEXT,embedder_key TEXT,x REAL,y REAL,width REAL,height REAL,score REAL,landmarks BLOB,dimensions INTEGER,vector BLOB,PRIMARY KEY(root,path,face_index))"),
        }
    }
    fn bind(db: &Connection, path: &str) {
        db.execute(
            "INSERT INTO ai_source_versions VALUES(?1,?2,?3)",
            params![ROOT, path, version()],
        )
        .unwrap();
    }
    fn job(&self, path: &str, service: &str) {
        self.work.execute("INSERT INTO jobs VALUES('one',?1,?2,1700000000,4000000,?3,?4,'indexed',NULL,1700000001,?5)", params![ROOT,path,service,model(),version()]).unwrap();
    }
    /// A fully indexed photo with 20 lines of text and `faces` named faces.
    fn photo(&self, path: &str, faces: u32) {
        for service in ["semantic", "ocr", "people"] {
            self.job(path, service);
        }
        self.vectors
            .execute(
                "INSERT INTO semantic_embeddings VALUES(?1,?2,1700000000,?3,512,zeroblob(2048))",
                params![ROOT, path, model()],
            )
            .unwrap();
        let line = "generated text line";
        let regions: Vec<_> = (0..20)
            .map(|n| serde_json::json!({"x":10.5,"y":f64::from(n)*20.0,"width":300.25,"height":18.5,"text":line,"confidence":0.98765}))
            .collect();
        let regions = serde_json::to_string(&regions).unwrap();
        self.text
            .execute(
                "INSERT INTO ocr_index VALUES(?1,?2,1700000000,?3,?3,?4,?5)",
                params![ROOT, path, model(), [line; 20].join("\n"), regions],
            )
            .unwrap();
        self.people
            .execute(
                "INSERT INTO face_index_state VALUES(?1,?2,1700000000,?3,?3,?4)",
                params![ROOT, path, model(), faces],
            )
            .unwrap();
        for face in 0..faces {
            let mut vector = vec![0_u8; 512];
            vector[..32].copy_from_slice(&Sha256::digest(format!("{path}:{face}")));
            self.people.execute("INSERT INTO face_embeddings VALUES(?1,?2,?3,1700000000,?4,?4,1.0,2.0,3.0,4.0,0.9,zeroblob(40),128,?5)", params![ROOT,path,face,model(),vector]).unwrap();
            self.people
                .execute(
                    "INSERT INTO person_faces VALUES(?1,'person')",
                    [crate::ai_faces::face_key(&model(), &vector)],
                )
                .unwrap();
        }
        for db in [&self.vectors, &self.text, &self.people] {
            Self::bind(db, path);
        }
    }
    /// An indexed video with the most samples the app takes.
    fn video(&self, path: &str) {
        self.job(path, "video");
        Self::bind(&self.vectors, path);
        self.vectors
            .execute(
                "INSERT INTO video_index_state VALUES(?1,?2,1700000000,4000000,?3)",
                params![ROOT, path, model()],
            )
            .unwrap();
        for seconds in crate::video_semantic::samples(7200.0).unwrap() {
            self.vectors.execute("INSERT INTO video_frames VALUES(?1,?2,1700000000,4000000,?3,?4,zeroblob(2048))",params![ROOT,path,model(),seconds]).unwrap();
        }
    }
    fn stores(&self) -> Stores<'_> {
        Stores {
            ai_work: Some(&self.work),
            gemma_cache: Some(&self.vectors),
            ocr_cache: Some(&self.text),
            people_cache: Some(&self.people),
            ..Stores::default()
        }
    }
    /// Rows and fingerprinted bytes that count against the library limits.
    fn cost(&self) -> (usize, u64) {
        let mut scan = Scan {
            remaining: MAX_BYTES,
            references: 0,
            documents: 0,
            library_rows: 0,
            library_bytes: 0,
            roots: 0,
            paths: 0,
            workspaces: 0,
            names: BTreeMap::new(),
            stamp: Sha256::new(),
            report: Impact::default(),
            keys: vec![],
            content: vec![],
            xmp_paths: BTreeMap::new(),
            check: &|| Ok(()),
        };
        scan.ai_work_references(&self.work).unwrap();
        scan.image_cache_references(&self.vectors).unwrap();
        scan.ocr_cache_references(&self.text).unwrap();
        scan.people_cache_references(&self.people).unwrap();
        (scan.library_rows, scan.library_bytes)
    }
}
fn path(number: usize) -> String {
    let folder = "A folder with a long name ".repeat(4);
    format!("{ROOT}\\{}\\IMG_{number:06}.jpg", folder.trim())
}

#[test]
fn one_full_photo_folder_fits_the_library_limits_and_long_videos_do_not() {
    let files = crate::MAX_FOLDER_MEDIA;
    for faces in [0, 1, 2, 5, 6] {
        let library = Library::new();
        library.photo(&path(0), faces);
        let (rows, bytes) = library.cost();
        println!(
            "PHOTO {faces} faces: {rows} rows, {bytes} bytes; {files} files: {} rows, {} MiB",
            rows * files,
            bytes * files as u64 / 1024 / 1024
        );
        assert_eq!(rows, 9 + 2 * faces as usize);
        assert!(bytes * (files as u64) < MAX_LIBRARY_BYTES);
        // Six named faces in every photo is where a full folder stops fitting.
        assert_eq!(rows * files <= MAX_LIBRARY_ROWS, faces < 6);
    }
    let library = Library::new();
    library.video(&path(0));
    let (rows, bytes) = library.cost();
    println!("VIDEO: {rows} rows, {bytes} bytes");
    assert_eq!(rows, 51);
    assert_eq!(MAX_LIBRARY_ROWS / rows, 98_039);
}

#[test]
fn twenty_indexed_photos_with_several_faces_ask_for_a_smaller_selection() {
    let settings = settings();
    settings
        .execute(
            "UPDATE user_data SET value=?1",
            [serde_json::json!([{"id":"one","name":"Library","roots":[ROOT]}]).to_string()],
        )
        .unwrap();
    let library = Library::new();
    for number in 0..40 {
        library.photo(&path(number), if number < 20 { 2 } else { 1 });
    }
    library.video(&path(40));
    let review = |numbers: std::ops::Range<usize>| {
        let selection: Vec<Selection> = numbers
            .map(|number| serde_json::from_value(serde_json::json!({"root":ROOT,"path":path(number),"expected_source_version":"saved"})).unwrap())
            .collect();
        let content = vec![None; selection.len()];
        scan_with_stores(
            &settings,
            library.stores(),
            &selection,
            &content,
            &|| Ok(()),
        )
        .map(|(impact, _)| impact.items[0].references.len())
    };
    // The folder, three jobs, a result and its source version for each of the
    // three searches, then two for each named face.
    assert_eq!(review(20..40), Ok(12));
    assert_eq!(review(0..18), Ok(14));
    assert!(review(0..20).unwrap_err().contains("Select fewer files"));
    // One video uses a fifth of the limit.
    assert_eq!(review(40..41), Ok(52));
}
