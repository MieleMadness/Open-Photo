//! Real exports by the bundled FFmpeg while another program competes for the staging file.
use super::{engine, ffmpeg, Fixture};
use crate::{
    video_export::{self, Control, ExportReport, Request, Stage},
    video_probe,
    video_project::{self, Project},
    video_render::ExportSize,
};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

const OTHER: &[u8] = b"someone's work";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Attack {
    /// Move the staging file aside and take its name.
    Rename,
    /// Move another file over it.
    Overwrite,
    Delete,
    /// Move the export folder, or the folder above it, and rebuild the same path.
    Folder,
    Ancestor,
    /// Create the final name first.
    Destination,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum When {
    BeforeFfmpeg,
    WhileWriting,
    WhileChecking,
}
#[derive(Default)]
struct Outcome {
    tried: Vec<When>,
    /// The other program's file, once an attack worked.
    planted: Option<PathBuf>,
}
struct Interloper {
    outer: PathBuf,
    folder: PathBuf,
    attack: Attack,
    /// Leave earlier moments alone, so that each moment is really tested.
    from: When,
    cancel: bool,
    cancelled: AtomicBool,
    outcome: Mutex<Outcome>,
}
impl Interloper {
    fn attack(&self, when: When) {
        let mut outcome = self.outcome.lock().unwrap();
        if outcome.planted.is_some() {
            return;
        }
        let Some(staging) = staged(&self.folder) else {
            return;
        };
        let aside = |path: &Path| path.with_extension("aside");
        let done = match self.attack {
            Attack::Rename => fs::rename(&staging, aside(&staging)),
            Attack::Overwrite => {
                let source = aside(&staging);
                fs::write(&source, OTHER).unwrap();
                let moved = fs::rename(&source, &staging);
                if moved.is_err() {
                    fs::remove_file(source).unwrap();
                }
                moved
            }
            Attack::Delete => fs::remove_file(&staging),
            Attack::Folder => fs::rename(&self.folder, aside(&self.folder)),
            Attack::Ancestor => fs::rename(&self.outer, aside(&self.outer)),
            Attack::Destination => Ok(()),
        };
        outcome.tried.push(when);
        if done.is_ok() {
            fs::create_dir_all(&self.folder).unwrap();
            let planted = if self.attack == Attack::Destination {
                self.folder.join("export.mp4")
            } else {
                staging
            };
            fs::write(&planted, OTHER).unwrap();
            outcome.planted = Some(planted);
        }
    }
}
impl Control for Interloper {
    fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
    fn update(&self, stage: Stage, fraction: Option<f64>, _: u64) {
        let when = match (stage, fraction) {
            // The only update without progress comes just before FFmpeg starts.
            (Stage::Encoding, Some(0.0)) => When::BeforeFfmpeg,
            // At 0.9 FFmpeg may already have finished.
            (Stage::Encoding, Some(done)) if done < 0.9 => When::WhileWriting,
            (Stage::CheckingOutput | Stage::DecodingOutput, _) => When::WhileChecking,
            _ => return,
        };
        if when as u8 >= self.from as u8 {
            self.attack(when);
        }
        if self.cancel && when == When::WhileWriting {
            self.cancelled.store(true, Ordering::SeqCst);
        }
    }
    fn begin_publish(&self) -> Result<(), String> {
        Ok(())
    }
}
fn staged(folder: &Path) -> Option<PathBuf> {
    fs::read_dir(folder)
        .ok()?
        .map(|entry| entry.unwrap().path())
        .find(|path| {
            let name = path.file_name().unwrap().to_str().unwrap();
            name.starts_with(".openphoto-") && name.ends_with(".tmp")
        })
}

/// One generated source for many exports. Each output is a few megabytes at most.
struct Scene {
    fixture: Fixture,
    project: Project,
}
impl Scene {
    fn new() -> Self {
        let fixture = Fixture::new();
        let source = fixture.0.join("source.mp4");
        ffmpeg(
            &[
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=1280x720:rate=30:duration=10",
                "-c:v",
                "libopenh264",
                "-b:v",
                "2000k",
            ],
            &source,
        );
        let info = video_probe::probe(&engine(), &source, || false).unwrap();
        let mut project =
            video_project::new_project(fixture.0.to_str().unwrap(), &source, info).unwrap();
        (project.output.width, project.output.height) = (1280, 720);
        Self { fixture, project }
    }
    fn export(
        &self,
        name: &str,
        attack: Attack,
        from: When,
        cancel: bool,
    ) -> (Arc<Interloper>, Result<ExportReport, String>) {
        let outer = self.fixture.0.join(name);
        let folder = outer.join("exports");
        fs::create_dir_all(&folder).unwrap();
        let control = Arc::new(Interloper {
            outer,
            folder: folder.clone(),
            attack,
            from,
            cancel,
            cancelled: AtomicBool::new(false),
            outcome: Mutex::default(),
        });
        let result = video_export::export_file(
            Request {
                engine: &engine(),
                root: self.fixture.0.to_str().unwrap(),
                project: &self.project,
                destination: &folder.join("export.mp4"),
                size: ExportSize::Project,
                acknowledge_first_audio: false,
            },
            control.clone(),
        );
        (control, result)
    }
}
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

/// The harm itself comes first: a file that an attack managed to plant must keep its content.
/// Then the stronger rule: no attack may work at any moment, and the export must be complete.
#[test]
fn nothing_can_take_the_staging_path_before_or_while_ffmpeg_writes() {
    let scene = Scene::new();
    let mut problems = vec![];
    for (index, (attack, from)) in [
        (Attack::Rename, When::BeforeFfmpeg),
        (Attack::Overwrite, When::BeforeFfmpeg),
        (Attack::Delete, When::BeforeFfmpeg),
        (Attack::Folder, When::BeforeFfmpeg),
        (Attack::Ancestor, When::BeforeFfmpeg),
        (Attack::Rename, When::WhileWriting),
        (Attack::Overwrite, When::WhileWriting),
        (Attack::Folder, When::WhileWriting),
        (Attack::Rename, When::WhileChecking),
    ]
    .into_iter()
    .enumerate()
    {
        let label = format!("{attack:?} from {from:?}");
        let (control, result) = scene.export(&format!("run-{index}"), attack, from, false);
        let outcome = control.outcome.lock().unwrap();
        if let Some(planted) = &outcome.planted {
            let kept = fs::read(planted).is_ok_and(|bytes| bytes == OTHER);
            problems.push(format!("{label}: planted, content kept: {kept}"));
            continue;
        }
        for when in [When::BeforeFfmpeg, When::WhileWriting, When::WhileChecking] {
            if when as u8 >= from as u8 && !outcome.tried.contains(&when) {
                problems.push(format!("{label}: never tried {when:?}"));
            }
        }
        let report = match result {
            Ok(report) => report,
            Err(error) => {
                problems.push(format!("{label}: {error}"));
                continue;
            }
        };
        let saved = control.folder.join("export.mp4");
        assert_eq!(names(&control.folder), ["export.mp4"], "{label}");
        assert_eq!(fs::metadata(&saved).unwrap().len(), report.bytes);
        let info = video_probe::probe(&engine(), &saved, || false).unwrap();
        assert!((info.duration_seconds - 10.0).abs() < 0.1, "{label}");
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn cancelling_ffmpeg_under_attack_removes_only_the_unfinished_export() {
    let scene = Scene::new();
    for attack in [Attack::Rename, Attack::Folder] {
        let name = format!("{attack:?}");
        let (control, result) = scene.export(&name, attack, When::BeforeFfmpeg, true);
        assert!(result.is_err());
        let outcome = control.outcome.lock().unwrap();
        assert!(outcome.tried.contains(&When::WhileWriting));
        assert!(outcome.planted.is_none(), "{attack:?} worked");
        assert!(names(&control.folder).is_empty());
    }
}

#[test]
fn a_destination_created_while_ffmpeg_writes_is_kept_and_the_export_fails_cleanly() {
    let scene = Scene::new();
    for cancel in [false, true] {
        let name = format!("cancel-{cancel}");
        let (control, result) =
            scene.export(&name, Attack::Destination, When::WhileWriting, cancel);
        assert!(result.is_err());
        assert_eq!(names(&control.folder), ["export.mp4"]);
        assert_eq!(fs::read(control.folder.join("export.mp4")).unwrap(), OTHER);
    }
}
