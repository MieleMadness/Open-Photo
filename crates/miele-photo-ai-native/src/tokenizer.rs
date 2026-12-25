//! Load the verified Gemma tokenizer with the library's BPE and pipeline builders.
use serde::Deserialize;
use std::{
    cell::RefCell,
    sync::{atomic::AtomicBool, Arc},
};
use tokenizers::{
    models::bpe::{Merges, Vocab, BPE},
    AddedToken, DecoderWrapper, NormalizerWrapper, PaddingParams, PostProcessorWrapper,
    PreTokenizerWrapper, Tokenizer, TokenizerBuilder, TruncationParams,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pipeline {
    version: String,
    truncation: Option<TruncationParams>,
    padding: Option<PaddingParams>,
    added_tokens: Vec<Extra>,
    normalizer: NormalizerWrapper,
    pre_tokenizer: PreTokenizerWrapper,
    post_processor: PostProcessorWrapper,
    decoder: DecoderWrapper,
    model: Model,
}

#[derive(Deserialize)]
struct Extra {
    id: u32,
    #[serde(flatten)]
    token: AddedToken,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Model {
    #[serde(rename = "type")]
    kind: String,
    // The pinned model requires null for all three optional BPE transforms.
    #[serde(rename = "dropout")]
    _dropout: (),
    unk_token: String,
    #[serde(rename = "continuing_subword_prefix")]
    _continuing_subword_prefix: (),
    #[serde(rename = "end_of_word_suffix")]
    _end_of_word_suffix: (),
    fuse_unk: bool,
    byte_fallback: bool,
    ignore_merges: bool,
    #[serde(deserialize_with = "vocabulary")]
    vocab: Vocab,
    // Deserialize directly as ordered string pairs. The library's general
    // reader buffers every merge to distinguish pairs from legacy strings.
    #[serde(deserialize_with = "pairs")]
    merges: Merges,
}

thread_local! {
    /// Lets the owner of `load_until` stop the parser on this thread.
    static STOP: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}
/// Asked once for every 4,096 entries.
fn parsing_checkpoint<E: serde::de::Error>(entries: usize) -> Result<(), E> {
    if !entries.is_multiple_of(4096) {
        return Ok(());
    }
    STOP.with_borrow(|stop| stop.as_deref().map_or(Ok(()), super::overlap::stopped))
        .map_err(E::custom)
}

impl Pipeline {
    fn build(self) -> tokenizers::Result<Tokenizer> {
        let model = self.model;
        if self.version != "1.0" || model.kind != "BPE" {
            return Err("Unexpected Gemma tokenizer format".into());
        }
        for extra in &self.added_tokens {
            if model.vocab.get(&extra.token.content) != Some(&extra.id) {
                return Err("Unexpected Gemma added token".into());
            }
        }
        let bpe = BPE::builder()
            .vocab_and_merges(model.vocab, model.merges)
            .unk_token(model.unk_token)
            .fuse_unk(model.fuse_unk)
            .byte_fallback(model.byte_fallback)
            .ignore_merges(model.ignore_merges)
            .build()?;
        let mut tokenizer = TokenizerBuilder::new()
            .with_model(bpe)
            .with_normalizer(Some(self.normalizer))
            .with_pre_tokenizer(Some(self.pre_tokenizer))
            .with_post_processor(Some(self.post_processor))
            .with_decoder(Some(self.decoder))
            .with_padding(self.padding)
            .with_truncation(self.truncation)
            .build()?;
        tokenizer.add_tokens(self.added_tokens.into_iter().map(|extra| extra.token))?;
        Ok(tokenizer.into())
    }
}

// Reserve once for the verified vocabulary. JSON maps have no size hint.
fn vocabulary<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vocab, D::Error> {
    struct Words;
    impl<'de> serde::de::Visitor<'de> for Words {
        type Value = Vocab;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("Gemma vocabulary")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Vocab, A::Error> {
            let mut words = Vocab::with_capacity(262_144);
            while let Some((word, id)) = map.next_entry()? {
                parsing_checkpoint(words.len())?;
                if words.insert(word, id).is_some() {
                    return Err(serde::de::Error::custom("Duplicate Gemma token"));
                }
            }
            Ok(words)
        }
    }
    deserializer.deserialize_map(Words)
}

fn pairs<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Merges, D::Error> {
    struct Pairs;
    impl<'de> serde::de::Visitor<'de> for Pairs {
        type Value = Merges;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("Gemma merges")
        }
        fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Merges, A::Error> {
            // The pinned file has this many. Another number only costs a reallocation.
            let mut merges = Merges::with_capacity(514_906);
            while let Some(pair) = seq.next_element()? {
                parsing_checkpoint(merges.len())?;
                merges.push(pair);
            }
            Ok(merges)
        }
    }
    deserializer.deserialize_seq(Pairs)
}

/// Like `load`, for a helper thread whose owner can stop it.
pub(super) fn load_until(bytes: Vec<u8>, stop: Arc<AtomicBool>) -> Result<Tokenizer, String> {
    struct Reset;
    impl Drop for Reset {
        fn drop(&mut self) {
            STOP.take();
        }
    }
    let _reset = Reset;
    STOP.replace(Some(stop.clone()));
    let tokenizer = load(bytes)?;
    super::overlap::stopped(&stop)?;
    Ok(tokenizer)
}

pub(super) fn load(bytes: Vec<u8>) -> Result<Tokenizer, String> {
    let json = std::str::from_utf8(&bytes).map_err(|e| e.to_string())?;
    let pipeline: Pipeline = serde_json::from_str(json).map_err(|e| e.to_string())?;
    // Release the JSON before building the reverse vocabulary and merge map.
    drop(bytes);
    parsing_checkpoint::<serde_json::Error>(0).map_err(|e| e.to_string())?;
    pipeline.build().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
        "version":"1.0", "added_tokens":[],
        "normalizer":{"type":"NFC"},
        "pre_tokenizer":{"type":"WhitespaceSplit"},
        "post_processor":{"type":"ByteLevel","add_prefix_space":false,"trim_offsets":false},
        "decoder":{"type":"ByteLevel","add_prefix_space":false,"trim_offsets":false},
        "model":{"type":"BPE","dropout":null,"unk_token":"<unk>",
            "continuing_subword_prefix":null,"end_of_word_suffix":null,
            "fuse_unk":true,"byte_fallback":true,"ignore_merges":false,
            "vocab":{"a":0,"b":1,"ab":2,"<unk>":3},"merges":[["a","b"]]}
    }"#;

    #[test]
    fn direct_pairs_preserve_merges_and_reject_other_formats() {
        let tokenizer = load(SAMPLE.as_bytes().to_vec()).unwrap();
        assert_eq!(tokenizer.encode("aba", false).unwrap().get_ids(), &[2, 0]);
        for (key, value) in [
            ("BPE", "WordLevel"),
            ("1.0", "2.0"),
            (r#"["a","b"]"#, r#""a b""#),
            (r#""dropout":null"#, r#""dropout":0.5"#),
            (r#""ab":2"#, r#""a":2"#),
            (
                r#""added_tokens":[]"#,
                r#""added_tokens":[{"id":1,"content":"a","single_word":false,"lstrip":false,"rstrip":false,"normalized":false,"special":true}]"#,
            ),
        ] {
            assert!(
                load(SAMPLE.replace(key, value).into_bytes()).is_err(),
                "{key}"
            );
        }
        assert!(load(vec![0xff]).is_err());
    }

    #[test]
    fn a_stopped_parser_returns_no_tokenizer_and_the_thread_can_be_used_again() {
        let bytes = || SAMPLE.as_bytes().to_vec();
        // The parser itself stops, not only the check after it.
        STOP.replace(Some(Arc::new(AtomicBool::new(true))));
        assert!(load(bytes()).unwrap_err().contains("stopped"));
        STOP.take();
        assert!(load_until(bytes(), Arc::new(AtomicBool::new(true))).is_err());
        assert!(load_until(bytes(), Arc::new(AtomicBool::new(false))).is_ok());
        assert!(load(bytes()).is_ok());
    }

    #[test]
    #[ignore = "verified local Gemma bundle, generated text only"]
    fn pinned_tokenizer_matches_generic_loader() {
        let root = std::env::var_os("OPENPHOTO_GEMMA_BUNDLE").unwrap();
        let verified = crate::verify_files(
            std::path::Path::new(&root),
            |_| Ok(()),
            Some(crate::SessionOptions::new(false, 1).unwrap()),
        )
        .unwrap();
        let path = verified.root.join("tokenizer.json");
        assert_eq!(verified.tokenizer, std::fs::read(&path).unwrap());
        let typed = load(verified.tokenizer).unwrap();
        let original = Tokenizer::from_file(&path).unwrap();
        // Model equality covers both vocabularies, every merge rank and output ID.
        assert!(original.get_model() == typed.get_model());
        assert_eq!(
            original.get_added_tokens_decoder(),
            typed.get_added_tokens_decoder()
        );
        assert_eq!(original.get_vocab(true), typed.get_vocab(true));
        for text in [
            "",
            "a red kite over a tree",
            "  family\tpicnic\nby the sea  ",
            "Café Cafe\u{301} — Straße",
            "京都の桜 · 한강 · 上海",
            "صورة للعائلة २०२६",
            "📷🌦️ 👨‍👩‍👧‍👦",
            "<|image><|image|><|image|><image|>",
            "\0\r\n \t  👁️ \u{10ffff}",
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
        let pair = ("京都 café", "a red kite");
        assert_eq!(
            original.encode(pair, true).unwrap(),
            typed.encode(pair, true).unwrap()
        );
    }
}
