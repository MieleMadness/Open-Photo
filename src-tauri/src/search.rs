//! Read-only discovery providers. Ranking and current-library intersection live in unifiedSearch.ts.
use serde::{Deserialize, Serialize};
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

pub(crate) const MAX_MATCHES: usize = 4096;
fn semantic_batch(
    cancelled: impl Fn() -> bool,
    infer: impl FnOnce() -> Result<Vec<f32>, String>,
    lookup: impl FnOnce(&[f32]) -> Result<Batch, String>,
) -> Result<Batch, String> {
    if cancelled() {
        return Err("Workspace search cancelled".into());
    }
    let vector = infer()?;
    if cancelled() {
        return Err("Workspace search cancelled".into());
    }
    lookup(&vector)
}
/// Reads the text and People indexes on a second thread while this one encodes the
/// query. Neither needs the other. Both have ended when this returns. The lookups
/// can ask whether the query is ready, and then stop any work that only fills time.
pub(crate) fn beside_query<L: Send, Q>(
    lookups: impl Fn(&dyn Fn() -> bool) -> L + Sync,
    encode: impl FnOnce() -> Q,
) -> (L, Q) {
    let ready = AtomicBool::new(false);
    let lookups = || lookups(&|| ready.load(Ordering::Relaxed));
    std::thread::scope(|scope| {
        let reading = std::thread::Builder::new()
            .name("search-lookups".into())
            .spawn_scoped(scope, &lookups);
        let encoded = encode();
        ready.store(true, Ordering::Relaxed);
        let found = match reading {
            Ok(reading) => reading
                .join()
                .unwrap_or_else(|panic| std::panic::resume_unwind(panic)),
            // No thread available, so read now.
            Err(_) => lookups(),
        };
        (found, encoded)
    })
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Ocr,
    Person,
    Semantic,
    VideoSemantic,
}
#[derive(Clone, Debug, Serialize)]
pub struct Evidence {
    pub root: String,
    pub path: String,
    pub modified_unix: i64,
    pub kind: Kind,
    pub text: String,
    pub matched_terms: Vec<String>,
    pub score: f32,
    pub timestamp_seconds: Option<f64>,
}
#[derive(Default)]
pub struct Batch {
    pub evidence: Vec<Evidence>,
    pub truncated: bool,
}
#[derive(Default, Serialize)]
pub struct Response {
    pub evidence: Vec<Evidence>,
    pub warnings: Vec<String>,
    pub cancelled: bool,
}
#[derive(Default)]
pub struct SearchState {
    requests: Arc<Mutex<Requests>>,
    gate: Arc<tokio::sync::Mutex<()>>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Request {
    request_id: String,
    workspace_id: String,
    query: String,
    terms: Vec<String>,
    person_query: String,
    include_ai: bool,
    include_semantic: bool,
    device: Option<String>,
}
#[derive(Default)]
struct Requests {
    serial: u64,
    active: String,
    cancelled: VecDeque<String>,
}
impl Requests {
    fn begin(&mut self, id: &str) -> Option<u64> {
        if self.cancelled.iter().any(|old| old == id) {
            return None;
        }
        self.serial = self.serial.wrapping_add(1);
        self.active = id.into();
        Some(self.serial)
    }
    fn cancel(&mut self, id: &str) {
        self.cancelled.push_back(id.into());
        while self.cancelled.len() > 64 {
            self.cancelled.pop_front();
        }
        if self.active == id {
            self.serial = self.serial.wrapping_add(1);
            self.active.clear();
        }
    }
    fn current(&self, id: &str, serial: u64) -> bool {
        self.active == id && self.serial == serial
    }
}
// Keep the ECMAScript whitespace set used by unifiedSearch.ts.
fn search_space(ch: char) -> bool {
    matches!(ch, '\t'..='\r' | ' ' | '\u{00a0}' | '\u{1680}' | '\u{2000}'..='\u{200a}'
        | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}')
}

pub(crate) fn normalize_text(value: &str) -> String {
    let lower = if value.is_ascii() {
        value.to_ascii_lowercase()
    } else {
        let mut normalized = tokenizers::NormalizedString::from(value);
        normalized.nfkc().get().to_lowercase()
    };
    lower
        .split(search_space)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub(crate) fn terms(value: &str) -> Vec<String> {
    normalize_text(value)
        .split(' ')
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

fn excerpt_anchor(value: &str, needle: &str) -> Option<usize> {
    use tokenizers::tokenizer::normalizer::Range;

    let offset = normalize_text(value).find(needle)?;
    let mut normalized = tokenizers::NormalizedString::from(value);
    normalized.nfkc();
    let mut folded_offset = 0;
    let mut previous_space = false;
    for (byte, ch) in normalized.get().char_indices() {
        if search_space(ch) {
            previous_space = folded_offset != 0;
            continue;
        }
        folded_offset += usize::from(previous_space);
        previous_space = false;
        // Whole-string lowercasing changes Greek sigma by context but preserves its byte length.
        folded_offset += ch.to_lowercase().map(char::len_utf8).sum::<usize>();
        if folded_offset > offset {
            return normalized
                .convert_offsets(Range::Normalized(byte..byte + ch.len_utf8()))
                .map(|range| range.start);
        }
    }
    None
}

pub(crate) fn excerpt(value: &str, query: &[String]) -> String {
    let end = value
        .char_indices()
        .nth(16_384)
        .map_or(value.len(), |(byte, _)| byte);
    let value = &value[..end];
    let start = query
        .first()
        .filter(|term| !term.is_empty())
        .and_then(|term| excerpt_anchor(value, term))
        .and_then(|byte| value.get(..byte))
        .map_or(0, |prefix| {
            prefix
                .char_indices()
                .rev()
                .nth(39)
                .map_or(0, |(byte, _)| byte)
        });
    value[start..]
        .chars()
        .take(400)
        .collect::<String>()
        .split(search_space)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
fn append(response: &mut Response, name: &str, result: Result<Batch, String>) {
    match result {
        Ok(batch) => {
            response.evidence.extend(batch.evidence);
            if batch.truncated {
                response.warnings.push(format!(
                    "{name} reached its bounded search limit; some indexed matches may be omitted."
                ));
            }
        }
        Err(error) => response
            .warnings
            .push(format!("{name} is unavailable: {error}")),
    }
}
#[tauri::command]
pub fn cancel_workspace_search(state: tauri::State<'_, SearchState>, request_id: String) {
    if request_id.len() <= 120 {
        if let Ok(mut requests) = state.requests.lock() {
            requests.cancel(&request_id);
        }
    }
}
/// Sent when typing starts, so that the first search does not wait for the model.
/// Loads nothing when the model is already there or being loaded.
#[tauri::command]
pub async fn prepare_workspace_search(device: Option<String>) -> Result<(), String> {
    static PREPARING: AtomicBool = AtomicBool::new(false);
    struct Preparing;
    impl Drop for Preparing {
        fn drop(&mut self) {
            PREPARING.store(false, Ordering::SeqCst);
        }
    }
    crate::ai_runtime::normalized_device(device.as_deref())?;
    if PREPARING.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let preparing = Preparing;
    crate::ai_work_gate::direct_query(move || {
        let _preparing = preparing;
        crate::ai_text::prepare_query_model(device.as_deref())
    })
    .await
}
#[tauri::command]
pub async fn search_workspace_evidence(
    state: tauri::State<'_, SearchState>,
    request: Request,
) -> Result<Response, String> {
    let Request {
        request_id,
        workspace_id,
        query,
        terms,
        person_query,
        include_ai,
        include_semantic,
        device,
    } = request;
    if request_id.is_empty()
        || request_id.len() > 120
        || query.chars().count() > 500
        || person_query.chars().count() > 200
        || terms.len() > 50
        || terms.iter().any(|term| term.chars().count() > 500)
    {
        return Err("Search request is invalid or too long".into());
    }
    let requests = state.requests.clone();
    let Some(serial) = requests
        .lock()
        .map_err(|e| e.to_string())?
        .begin(&request_id)
    else {
        return Ok(Response {
            cancelled: true,
            ..Default::default()
        });
    };
    let cancelled = || {
        requests
            .lock()
            .map_or(true, |state| !state.current(&request_id, serial))
    };
    let Some((permit, search)) =
        crate::ai_work_gate::foreground(state.gate.clone(), cancelled).await
    else {
        return Ok(Response {
            cancelled: true,
            ..Default::default()
        });
    };
    tauri::async_runtime::spawn_blocking(move || {
        let _permit = permit;
        let _search = search;
        let cancelled = || {
            requests
                .lock()
                .map_or(true, |state| !state.current(&request_id, serial))
        };
        if cancelled() {
            return Ok(Response {
                cancelled: true,
                ..Default::default()
            });
        }
        let roots = crate::user_data::workspace_roots(&workspace_id)?;
        let excluded = crate::ai_index::exclusions(&workspace_id)?;
        let mut response = Response::default();
        if !include_ai || roots.is_empty() {
            return Ok(response);
        }
        let name = if person_query.trim().is_empty() {
            &query
        } else {
            &person_query
        };
        let lookups = || {
            let mut found = Vec::with_capacity(2);
            if !query.trim().is_empty() {
                let text = crate::search_providers::ocr(&roots, &terms, &excluded, cancelled);
                found.push(("Indexed photo text", text));
            }
            if !cancelled() && !name.trim().is_empty() {
                let people = crate::search_providers::people(
                    &workspace_id,
                    &roots,
                    name,
                    &excluded,
                    cancelled,
                );
                found.push(("Named People", people));
            }
            found
        };
        // Inference validates the pinned bundle once, rather than repeating it for every root.
        let encode = || {
            crate::ai_text::run_semantic_text_checked(&query, device.as_deref(), |_| {
                if cancelled() {
                    Err("Workspace search cancelled".into())
                } else {
                    Ok(())
                }
            })
            .map(|inferred| inferred.values)
        };
        let (found, photos, vector) = if include_semantic && !query.trim().is_empty() {
            let read = |ready: &dyn Fn() -> bool| {
                let found = lookups();
                let photos =
                    crate::search_providers::PhotoIndex::prepare(&excluded, cancelled, ready);
                (found, photos)
            };
            let ((found, photos), vector) = beside_query(read, encode);
            (found, photos, Some(vector))
        } else {
            (lookups(), None, None)
        };
        if cancelled() {
            return Ok(Response {
                cancelled: true,
                ..Default::default()
            });
        }
        for (name, result) in found {
            append(&mut response, name, result);
        }
        if let Some(vector) = vector {
            let result = semantic_batch(
                cancelled,
                || vector,
                |vector| {
                    crate::search_providers::semantic(photos, &roots, vector, &excluded, cancelled)
                },
            );
            append(&mut response, "Image content search", result);
        }
        if cancelled() {
            return Ok(Response {
                cancelled: true,
                ..Default::default()
            });
        }
        let latest_excluded = crate::ai_index::exclusions(&workspace_id)?;
        response
            .evidence
            .retain(|item| crate::ai_index::allowed(&item.path, &latest_excluded));
        if cancelled() {
            Ok(Response {
                cancelled: true,
                ..Default::default()
            })
        } else {
            Ok(response)
        }
    })
    .await
    .map_err(|e| e.to_string())?
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Two sides that wait for each other, but never longer than a limit. Without
    /// a helper thread one side runs alone, and the test fails instead of hanging.
    #[derive(Default)]
    struct Meeting(Mutex<usize>, std::sync::Condvar);
    impl Meeting {
        fn arrive(&self, limit: Duration) -> bool {
            let mut arrived = self.0.lock().unwrap();
            *arrived += 1;
            self.1.notify_all();
            let (arrived, _) = self
                .1
                .wait_timeout_while(arrived, limit, |arrived| *arrived < 2)
                .unwrap();
            *arrived == 2
        }
    }
    #[test]
    fn a_side_that_runs_alone_stops_waiting() {
        let start = std::time::Instant::now();
        assert!(!Meeting::default().arrive(Duration::from_millis(20)));
        assert!(start.elapsed() < Duration::from_secs(10));
    }
    #[test]
    fn unicode_search_matches_frontend_contract_and_preserves_excerpt_spelling() {
        assert_eq!(normalize_text("  ＣＡＦＥ\u{feff}ﬁ  "), "cafe fi");
        assert_eq!(normalize_text("Cafe\u{301}"), "café");
        assert_eq!(normalize_text(" ΟΣ "), "ος");
        assert_eq!(normalize_text("a\u{85}b"), "a\u{85}b");
        let text = "   ﬃ   ".repeat(800) + " Ｃａｆｅ\u{301}   menu";
        let snippet = excerpt(&text, &["café menu".into()]);
        assert!(snippet.contains("Ｃａｆｅ\u{301} menu"));
        assert!(snippet.chars().count() <= 400);
    }

    #[test]
    fn lookups_run_beside_the_query_and_a_panic_reaches_the_caller() {
        let both = Meeting::default();
        // Each side reports whether it met the other one while both were running.
        let (found, encoded) = beside_query(
            |_| both.arrive(Duration::from_secs(30)),
            || both.arrive(Duration::from_secs(30)),
        );
        assert!(found && encoded, "both sides must run at the same time");
        let panicked = std::panic::catch_unwind(|| beside_query(|_| panic!("lookup"), || ()));
        assert!(panicked.is_err());
        // The lookups learn when the query is ready.
        let (seen, ()) = beside_query(
            |ready| {
                let start = std::time::Instant::now();
                while !ready() && start.elapsed() < Duration::from_secs(30) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                ready()
            },
            || (),
        );
        assert!(seen);
    }

    #[test]
    fn cancelled_or_replaced_query_cannot_start_semantic_lookup() {
        assert!(semantic_batch(
            || true,
            || panic!("cancelled inference"),
            |_| panic!("cancelled lookup")
        )
        .is_err());
        for replacement in [None, Some("new"), Some("old")] {
            let requests = Mutex::new(Requests::default());
            let serial = requests.lock().unwrap().begin("old").unwrap();
            let cancelled = || !requests.lock().unwrap().current("old", serial);
            let result = semantic_batch(
                cancelled,
                || {
                    let mut state = requests.lock().unwrap();
                    if let Some(id) = replacement {
                        state.begin(id);
                    } else {
                        state.cancel("old");
                    }
                    Ok(vec![1.; 512])
                },
                |_| panic!("obsolete query reached indexes"),
            );
            assert_eq!(result.err().unwrap(), "Workspace search cancelled");
        }
    }
    #[test]
    fn current_semantic_query_reaches_lookup_and_inference_failure_does_not() {
        let result = semantic_batch(
            || false,
            || Ok(vec![0.25; 512]),
            |vector| {
                assert_eq!(vector, &[0.25; 512]);
                Ok(Batch {
                    truncated: true,
                    ..Default::default()
                })
            },
        )
        .unwrap();
        assert!(result.truncated);
        let error = semantic_batch(
            || false,
            || Err("model failure".into()),
            |_| panic!("failed inference reached lookup"),
        )
        .err()
        .unwrap();
        assert_eq!(error, "model failure");
    }
    #[test]
    fn request_contract_matches_the_frontend_and_rejects_unknown_fields() {
        let value = serde_json::json!({"requestId":"search-id","workspaceId":"workspace","query":"burger","terms":["burger"],"personQuery":"","includeAi":true,"includeSemantic":false,"device":"cpu"});
        let request: Request = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(request.workspace_id, "workspace");
        assert_eq!(request.terms, vec!["burger"]);
        let mut bad = value;
        bad["root"] = serde_json::json!("arbitrary-folder");
        assert!(serde_json::from_value::<Request>(bad).is_err());
    }
    #[test]
    fn an_old_cancel_does_not_stop_a_new_query_and_prestart_cancel_is_honored() {
        let mut requests = Requests::default();
        let old = requests.begin("old").unwrap();
        let new = requests.begin("new").unwrap();
        requests.cancel("old");
        assert!(requests.current("new", new));
        assert!(!requests.current("old", old));
        requests.cancel("not-started");
        assert!(requests.begin("not-started").is_none());
        requests.cancel("new");
        assert!(!requests.current("new", new));
    }
    #[test]
    fn excerpts_are_bounded_unicode_safe_and_cancel_history_is_bounded() {
        let text = "世界".repeat(10000) + " burger";
        assert!(excerpt(&text, &terms("burger")).chars().count() <= 400);
        let mut requests = Requests::default();
        for index in 0..100 {
            requests.cancel(&index.to_string());
        }
        assert_eq!(requests.cancelled.len(), 64);
    }
}
