//! Optional bounded setup after bundle verification and environment creation.
use super::Checkpoint;
use tokenizers::{
    models::bpe::BPE, DecoderWrapper, NormalizerWrapper, PostProcessorWrapper, PreTokenizerWrapper,
    Tokenizer, TokenizerImpl,
};

// The verified Gemma bundle pins a BPE model. Deserialize it directly so
// model detection doesn't materialize another copy of the vocabulary and
// merges as generic JSON. The library still reads every pipeline setting.
type GemmaTokenizer = TokenizerImpl<
    BPE,
    NormalizerWrapper,
    PreTokenizerWrapper,
    PostProcessorWrapper,
    DecoderWrapper,
>;

pub(super) fn tokenizer(path: &std::path::Path) -> Result<Tokenizer, String> {
    GemmaTokenizer::from_file(path)
        .map(Into::into)
        .map_err(|e| e.to_string())
}

pub(super) struct Loaded<T> {
    pub value: T,
    #[cfg(feature = "diagnostics")]
    pub ms: u128,
}

// Durations can overlap. They describe the individual components, not a
// partition of wall time when a host opts into parallel setup.
pub(super) fn measure<T>(load: impl FnOnce() -> Result<T, String>) -> Result<Loaded<T>, String> {
    #[cfg(feature = "diagnostics")]
    let start = std::time::Instant::now();
    let value = load()?;
    Ok(Loaded {
        value,
        #[cfg(feature = "diagnostics")]
        ms: start.elapsed().as_millis(),
    })
}

// Keep the host callback on its owning thread. Check all three permissions
// before starting any work. Never detach a loader from the session lease.
pub(super) fn parallel<T: Send, V: Send, K>(
    check: &mut impl FnMut(Checkpoint) -> Result<(), String>,
    text: impl Fn() -> Result<T, String> + Sync,
    vision: impl Fn() -> Result<V, String> + Sync,
    tokenizer: impl FnOnce() -> Result<K, String>,
) -> Result<(T, V, K), String> {
    check(Checkpoint::LoadText)?;
    check(Checkpoint::LoadVision)?;
    check(Checkpoint::LoadTokenizer)?;
    std::thread::scope(|scope| {
        let a = std::thread::Builder::new().spawn_scoped(scope, &text);
        let b = std::thread::Builder::new().spawn_scoped(scope, &vision);
        let tokens = tokenizer();
        // If a helper thread is unavailable, perform that step locally.
        // Collect both results before returning any error.
        let text = finish(a, &text);
        let vision = finish(b, &vision);
        Ok((text?, vision?, tokens?))
    })
}

fn finish<T>(
    thread: std::io::Result<std::thread::ScopedJoinHandle<'_, Result<T, String>>>,
    local: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    match thread {
        Ok(handle) => handle.join().map_err(|_| "CPU model loader panicked")?,
        Err(_) => local(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn typed_tokenizer_preserves_merges_and_rejects_another_model_type() {
        let json = r#"{"version":"1.0","model":{"type":"BPE","vocab":{"a":0,"b":1,"ab":2},"merges":[["a","b"]]}}"#;
        let parsed: GemmaTokenizer = serde_json::from_str(json).unwrap();
        let tokenizer: Tokenizer = parsed.into();
        assert_eq!(tokenizer.encode("aba", false).unwrap().get_ids(), &[2, 0]);
        assert!(serde_json::from_str::<GemmaTokenizer>(&json.replace("BPE", "WordLevel")).is_err());
    }

    #[test]
    #[ignore = "verified local Gemma bundle, generated text only"]
    fn pinned_tokenizer_matches_generic_loader() {
        let root = std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap();
        let path = crate::verify_bundle(std::path::Path::new(&root))
            .unwrap()
            .join("tokenizer.json");
        let original = Tokenizer::from_file(&path).unwrap();
        let typed = tokenizer(&path).unwrap();
        assert_eq!(original.get_vocab(true), typed.get_vocab(true));
        for text in [
            "",
            "a red kite over a tree",
            "  family\tpicnic\nby the sea  ",
            "Café Cafe\u{301} — Straße",
            "京都の桜 · 한강 · 上海",
            "صورة للعائلة २०२६",
            "📷🌦️ 👨‍👩‍👧‍👦",
            "IMG_0012.jpg <bos> <eos> <pad>",
        ] {
            for special in [false, true] {
                let expected = original.encode(text, special).unwrap();
                let actual = typed.encode(text, special).unwrap();
                assert_eq!(expected.get_ids(), actual.get_ids());
                assert_eq!(expected.get_tokens(), actual.get_tokens());
                assert_eq!(expected.get_offsets(), actual.get_offsets());
                assert_eq!(
                    expected.get_special_tokens_mask(),
                    actual.get_special_tokens_mask()
                );
                assert_eq!(
                    original.decode(expected.get_ids(), special).unwrap(),
                    typed.decode(actual.get_ids(), special).unwrap()
                );
            }
        }
    }

    #[test]
    fn cancellation_at_any_admission_prevents_all_construction() {
        let calls = AtomicUsize::new(0);
        let build = || Ok(calls.fetch_add(1, Ordering::SeqCst));
        for stop in [
            Checkpoint::LoadText,
            Checkpoint::LoadVision,
            Checkpoint::LoadTokenizer,
        ] {
            let result = parallel(
                &mut |p| {
                    if p == stop {
                        Err("stop".into())
                    } else {
                        Ok(())
                    }
                },
                build,
                build,
                build,
            );
            assert_eq!(result.unwrap_err(), "stop");
        }
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }
    #[test]
    fn failure_waits_for_every_component_and_preserves_error_order() {
        let calls = AtomicUsize::new(0);
        let build = || Ok(calls.fetch_add(1, Ordering::SeqCst));
        let result = parallel(
            &mut |_| Ok(()),
            || Err::<(), _>("text".into()),
            build,
            build,
        );
        assert_eq!(result.unwrap_err(), "text");
        assert_eq!(calls.load(Ordering::SeqCst), 2);
        assert_eq!(
            finish(Err(std::io::Error::other("thread unavailable")), || Ok(4)),
            Ok(4)
        );
    }
}
