//! Load the verified Gemma tokenizer: our compact BPE tables, and the library's
//! normalizer, added tokens, templates and decoder around them.
use super::bpe::{Bpe, Pairs, Words};
use serde::Deserialize;
use std::{
    cell::RefCell,
    sync::{atomic::AtomicBool, Arc},
};
use tokenizers::{
    AddedToken, DecoderWrapper, NormalizerWrapper, PaddingParams, PostProcessorWrapper,
    PreTokenizerWrapper, TokenizerBuilder, TokenizerImpl, TruncationParams,
};

pub type Tokenizer = TokenizerImpl<
    Bpe,
    NormalizerWrapper,
    PreTokenizerWrapper,
    PostProcessorWrapper,
    DecoderWrapper,
>;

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
    vocab: Words,
    merges: Pairs,
}

thread_local! {
    /// Lets the owner of `load_until` stop the parser on this thread.
    static STOP: RefCell<Option<Arc<AtomicBool>>> = const { RefCell::new(None) };
}
/// Asked once for every 4,096 entries.
pub(super) fn parsing_checkpoint<E: serde::de::Error>(entries: usize) -> Result<(), E> {
    if !entries.is_multiple_of(4096) {
        return Ok(());
    }
    STOP.with_borrow(|stop| stop.as_deref().map_or(Ok(()), super::overlap::stopped))
        .map_err(E::custom)
}

impl Pipeline {
    fn build(self) -> tokenizers::Result<Tokenizer> {
        let model = self.model;
        if self.version != "1.0"
            || model.kind != "BPE"
            || !model.fuse_unk
            || !model.byte_fallback
            || model.ignore_merges
            || model.vocab.id(&model.unk_token).is_none()
        {
            return Err("Unexpected Gemma tokenizer format".into());
        }
        for extra in &self.added_tokens {
            if model.vocab.id(&extra.token.content) != Some(extra.id) {
                return Err("Unexpected Gemma added token".into());
            }
        }
        let mut tokenizer = TokenizerBuilder::new()
            .with_model(Bpe::new(model.vocab, model.merges)?)
            .with_normalizer(Some(self.normalizer))
            .with_pre_tokenizer(Some(self.pre_tokenizer))
            .with_post_processor(Some(self.post_processor))
            .with_decoder(Some(self.decoder))
            .with_padding(self.padding)
            .with_truncation(self.truncation)
            .build()?;
        tokenizer.add_tokens(self.added_tokens.into_iter().map(|extra| extra.token))?;
        Ok(tokenizer)
    }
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
    // Release the JSON before building the merge table.
    drop(bytes);
    parsing_checkpoint::<serde_json::Error>(0).map_err(|e| e.to_string())?;
    pipeline.build().map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With the 256 byte tokens that the model needs.
    fn sample() -> String {
        let bytes: String = (0..256)
            .map(|byte| format!(r#","<0x{byte:02X}>":{}"#, byte + 4))
            .collect();
        SAMPLE.replace(r#""<unk>":3"#, &format!(r#""<unk>":3{bytes}"#))
    }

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
        let sample = sample();
        let tokenizer = load(sample.clone().into_bytes()).unwrap();
        assert_eq!(tokenizer.encode("aba", false).unwrap().get_ids(), &[2, 0]);
        // Without a token of its own a character becomes its bytes.
        let bytes = tokenizer.encode("é", false).unwrap();
        assert_eq!(bytes.get_ids(), &[4 + 0xc3, 4 + 0xa9]);
        for (key, value) in [
            ("BPE", "WordLevel"),
            ("1.0", "2.0"),
            (r#"["a","b"]"#, r#""a b""#),
            (r#""dropout":null"#, r#""dropout":0.5"#),
            (r#""ab":2"#, r#""a":2"#),
            (r#""ab":2"#, r#""ab":5"#),
            (r#""ab":2"#, r#""ax":2"#),
            ("<0xFF>", "<0xff>"),
            (r#"["a","b"]"#, r#"["a","b"],["a","b"]"#),
            (r#"["a","b"]"#, r#"["a"]"#),
            (r#"["a","b"]"#, r#"["a","b","a"]"#),
            (r#""fuse_unk":true"#, r#""fuse_unk":false"#),
            (r#""byte_fallback":true"#, r#""byte_fallback":false"#),
            (r#""ignore_merges":false"#, r#""ignore_merges":true"#),
            (
                r#""added_tokens":[]"#,
                r#""added_tokens":[{"id":1,"content":"a","single_word":false,"lstrip":false,"rstrip":false,"normalized":false,"special":true}]"#,
            ),
        ] {
            let changed = sample.replace(key, value);
            assert_ne!(changed, sample);
            assert!(load(changed.into_bytes()).is_err(), "{key}");
        }
        assert!(load(vec![0xff]).is_err());
    }

    #[test]
    fn a_stopped_parser_returns_no_tokenizer_and_the_thread_can_be_used_again() {
        let bytes = || sample().into_bytes();
        // The parser itself stops, not only the check after it.
        STOP.replace(Some(Arc::new(AtomicBool::new(true))));
        assert!(load(bytes()).err().unwrap().contains("stopped"));
        STOP.take();
        assert!(load_until(bytes(), Arc::new(AtomicBool::new(true))).is_err());
        assert!(load_until(bytes(), Arc::new(AtomicBool::new(false))).is_ok());
        assert!(load(bytes()).is_ok());
    }

    #[test]
    #[ignore = "verified local Gemma bundle, generated text only"]
    fn pinned_tokenizer_matches_the_library() {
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
        let original = tokenizers::Tokenizer::from_file(&path).unwrap();
        // The library lists its merges by rank. With the same vocabulary below, that
        // covers every rank and merged token.
        let model = serde_json::to_value(original.get_model()).unwrap();
        let merges = model["merges"].as_array().unwrap();
        assert_eq!(merges.len(), 514_906);
        assert_eq!(typed.get_model().pairs().count(), merges.len());
        for (pair, merge) in typed.get_model().pairs().zip(merges) {
            assert!(pair == [merge[0].as_str().unwrap(), merge[1].as_str().unwrap()]);
        }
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
        // Every token, alone and in random company, and random characters.
        let vocabulary = typed.get_vocab(false);
        let mut words: Vec<_> = vocabulary.keys().map(String::as_str).collect();
        words.sort_unstable();
        let mut seed = 160_u64;
        let mut random = |below: usize| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 33) as usize % below
        };
        let same = |text: &str| {
            let expected = original.encode(text, true).unwrap();
            assert!(expected == typed.encode(text, true).unwrap(), "{text:?}");
        };
        for word in &words {
            same(word);
        }
        for i in 0..60_000 {
            let mut text = String::new();
            for _ in 0..1 + random(12) {
                if i % 3 == 0 {
                    text.extend(char::from_u32(random(0x11_0000) as u32));
                } else {
                    text += words[random(words.len())];
                }
                if i % 3 == 1 {
                    text.push(' ');
                }
            }
            same(&text);
        }
        for text in ["a", " ", "ha", "ab ", "é", "日本", "\u{10ffff}"] {
            same(&text.repeat(1000));
        }
        let pair = ("京都 café", "a red kite");
        assert_eq!(
            original.encode(pair, true).unwrap(),
            typed.encode(pair, true).unwrap()
        );
    }
}
