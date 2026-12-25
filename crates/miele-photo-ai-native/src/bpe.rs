//! The pinned Gemma BPE tables in a few flat allocations. The library's own model
//! keeps a string for every token and every side of a merge, and building it took
//! most of the load of a first search. The merge rules are the library's. An
//! ignored test in `tokenizer.rs` compares every table entry and the results.
use super::tokenizer::parsing_checkpoint;
use serde::de::{
    DeserializeSeed, Deserializer, Error as _, IgnoredAny, MapAccess, SeqAccess, Visitor,
};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
    fmt::Formatter,
    path::{Path, PathBuf},
    result::Result,
};
use tokenizers::{models::bpe::BpeTrainer, Model, Token};

/// Appends one JSON string to a shared buffer.
struct Append<'a>(&'a mut String);
impl<'de> DeserializeSeed<'de> for Append<'_> {
    type Value = ();
    fn deserialize<D: Deserializer<'de>>(self, input: D) -> Result<(), D::Error> {
        input.deserialize_str(self)
    }
}
impl Visitor<'_> for Append<'_> {
    type Value = ();
    fn expecting(&self, f: &mut Formatter) -> std::fmt::Result {
        f.write_str("a string")
    }
    fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<(), E> {
        self.0.push_str(value);
        Ok(())
    }
}

fn end<E: serde::de::Error>(text: &str) -> Result<u32, E> {
    u32::try_from(text.len()).map_err(E::custom)
}

fn mix(hash: u64) -> u64 {
    let hash = (hash ^ (hash >> 32)).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    hash ^ (hash >> 29)
}
/// For keys of the pinned file only, so without protection against chosen keys.
fn hash(word: &[u8]) -> u64 {
    let (blocks, rest) = word.as_chunks::<8>();
    let mut last = [0; 8];
    last[..rest.len()].copy_from_slice(rest);
    let mut hash = word.len() as u64;
    for block in blocks.iter().chain([&last]) {
        hash = mix(hash ^ u64::from_le_bytes(*block));
    }
    hash
}

/// Open addressing, at most half full. A slot holds the entry number plus one, and
/// above it the high half of the hash. The caller compares the entries themselves.
struct Slots(Vec<u64>);
impl Slots {
    fn new(entries: usize) -> Self {
        Self(vec![0; (entries * 2).next_power_of_two().max(2)])
    }
    /// The entry, or else the free slot where it belongs.
    fn find(&self, hash: u64, same: impl Fn(u32) -> bool) -> Result<u32, usize> {
        let mask = self.0.len() - 1;
        let mut at = hash as usize & mask;
        loop {
            let slot = self.0[at];
            if slot == 0 {
                return Err(at);
            }
            let entry = slot as u32 - 1;
            if slot >> 32 == hash >> 32 && same(entry) {
                return Ok(entry);
            }
            at = (at + 1) & mask;
        }
    }
    fn fill(&mut self, at: usize, hash: u64, entry: u32) {
        self.0[at] = ((hash >> 32) << 32) | u64::from(entry + 1);
    }
}

/// Every token, in the order of its number.
pub(super) struct Words {
    text: String,
    ends: Vec<u32>,
    slots: Slots,
}
impl Words {
    /// The pinned number of tokens. A larger file is refused.
    const LIMIT: usize = 262_144;
    fn get(&self, id: u32) -> &str {
        let id = id as usize;
        let start = id.checked_sub(1).map_or(0, |last| self.ends[last]);
        &self.text[start as usize..self.ends[id] as usize]
    }
    pub(super) fn id(&self, word: &str) -> Option<u32> {
        let same = |id| self.get(id) == word;
        self.slots.find(hash(word.as_bytes()), same).ok()
    }
}
impl<'de> serde::Deserialize<'de> for Words {
    fn deserialize<D: Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        struct Tokens;
        impl<'de> Visitor<'de> for Tokens {
            type Value = Words;
            fn expecting(&self, f: &mut Formatter) -> std::fmt::Result {
                f.write_str("Gemma vocabulary")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Words, A::Error> {
                let mut words = Words {
                    text: String::with_capacity(4 << 20),
                    ends: Vec::with_capacity(Words::LIMIT),
                    slots: Slots::new(Words::LIMIT),
                };
                let mut start = 0;
                while map.next_key_seed(Append(&mut words.text))?.is_some() {
                    let id = words.ends.len();
                    parsing_checkpoint(id)?;
                    if id == Words::LIMIT || map.next_value::<u32>()? as usize != id {
                        return Err(A::Error::custom("Unexpected Gemma token number"));
                    }
                    let word = &words.text[start..];
                    let hash = hash(word.as_bytes());
                    let Err(free) = words.slots.find(hash, |id| words.get(id) == word) else {
                        return Err(A::Error::custom("Duplicate Gemma token"));
                    };
                    words.slots.fill(free, hash, id as u32);
                    words.ends.push(end(&words.text)?);
                    start = words.text.len();
                }
                Ok(words)
            }
        }
        input.deserialize_map(Tokens)
    }
}

/// The merges in order. The two sides of a merge lie next to each other in the text,
/// which is also the token they form.
pub(super) struct Pairs {
    text: String,
    ends: Vec<[u32; 2]>,
}
impl<'de> serde::Deserialize<'de> for Pairs {
    fn deserialize<D: Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        struct Pair<'a>(&'a mut Pairs);
        impl<'de> DeserializeSeed<'de> for Pair<'_> {
            type Value = ();
            fn deserialize<D: Deserializer<'de>>(self, input: D) -> Result<(), D::Error> {
                input.deserialize_seq(self)
            }
        }
        impl<'de> Visitor<'de> for Pair<'_> {
            type Value = ();
            fn expecting(&self, f: &mut Formatter) -> std::fmt::Result {
                f.write_str("two merged tokens")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
                let mut ends = [0; 2];
                for (side, at) in ends.iter_mut().enumerate() {
                    seq.next_element_seed(Append(&mut self.0.text))?
                        .ok_or_else(|| A::Error::invalid_length(side, &"two merged tokens"))?;
                    *at = end(&self.0.text)?;
                }
                if seq.next_element::<IgnoredAny>()?.is_some() {
                    return Err(A::Error::invalid_length(3, &"two merged tokens"));
                }
                self.0.ends.push(ends);
                Ok(())
            }
        }
        struct Merges;
        impl<'de> Visitor<'de> for Merges {
            type Value = Pairs;
            fn expecting(&self, f: &mut Formatter) -> std::fmt::Result {
                f.write_str("Gemma merges")
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Pairs, A::Error> {
                // The pinned merges fit. More of them only cost a reallocation.
                let mut pairs = Pairs {
                    text: String::with_capacity(8 << 20),
                    ends: Vec::with_capacity(514_906),
                };
                while seq.next_element_seed(Pair(&mut pairs))?.is_some() {
                    parsing_checkpoint(pairs.ends.len())?;
                }
                Ok(pairs)
            }
        }
        input.deserialize_seq(Merges)
    }
}

/// BPE with byte fallback, and without dropout, prefixes, suffixes or unknown tokens.
pub struct Bpe {
    words: Words,
    /// The left, right and merged token of every rank.
    merges: Vec<[u32; 3]>,
    ranks: Slots,
    /// The tokens `<0x00>` to `<0xFF>`. As all of them exist, no text is ever unknown.
    bytes: [u32; 256],
}

#[derive(Clone, Copy)]
struct Symbol {
    id: u32,
    /// In bytes of the input. 0 once it was merged into an earlier one.
    length: usize,
    previous: Option<usize>,
    next: Option<usize>,
}

impl Bpe {
    pub(super) fn new(words: Words, pairs: Pairs) -> Result<Self, String> {
        let known = |word: &str| words.id(word).ok_or("Gemma merge outside the vocabulary");
        let mut bytes = [0; 256];
        for (byte, id) in bytes.iter_mut().enumerate() {
            *id = known(&format!("<0x{byte:02X}>"))?;
        }
        let mut merges: Vec<[u32; 3]> = Vec::with_capacity(pairs.ends.len());
        let mut ranks = Slots::new(pairs.ends.len());
        let mut start = 0;
        for (rank, &[middle, end]) in pairs.ends.iter().enumerate() {
            parsing_checkpoint::<serde_json::Error>(rank).map_err(|e| e.to_string())?;
            let (middle, end) = (middle as usize, end as usize);
            let left = known(&pairs.text[start..middle])?;
            let right = known(&pairs.text[middle..end])?;
            let hash = Self::pair(left, right);
            let same = |rank: u32| merges[rank as usize][..2] == [left, right];
            let Err(free) = ranks.find(hash, same) else {
                return Err("Duplicate Gemma merge".into());
            };
            ranks.fill(free, hash, rank as u32);
            merges.push([left, right, known(&pairs.text[start..end])?]);
            start = end;
        }
        Ok(Self {
            words,
            merges,
            ranks,
            bytes,
        })
    }
    fn pair(left: u32, right: u32) -> u64 {
        mix((u64::from(left) << 32) | u64::from(right))
    }
    /// The rank and the merged token.
    fn merge(&self, left: u32, right: u32) -> Option<(u32, u32)> {
        let same = |rank: u32| self.merges[rank as usize][..2] == [left, right];
        let rank = self.ranks.find(Self::pair(left, right), same).ok()?;
        Some((rank, self.merges[rank as usize][2]))
    }
    fn symbols(&self, text: &str) -> Vec<Symbol> {
        let mut symbols: Vec<Symbol> = Vec::with_capacity(text.len());
        let mut add = |id, length| {
            let at = symbols.len();
            if let Some(last) = symbols.last_mut() {
                last.next = Some(at);
            }
            symbols.push(Symbol {
                id,
                length,
                previous: at.checked_sub(1),
                next: None,
            });
        };
        for character in text.chars() {
            let mut buffer = [0; 4];
            let character = &*character.encode_utf8(&mut buffer);
            if let Some(id) = self.words.id(character) {
                add(id, character.len());
            } else {
                for byte in character.bytes() {
                    add(self.bytes[usize::from(byte)], 1);
                }
            }
        }
        symbols
    }
    /// The lowest rank first, and then the leftmost pair.
    fn apply(&self, symbols: &mut [Symbol]) {
        let mut queue: BinaryHeap<_> = symbols
            .windows(2)
            .enumerate()
            .filter_map(|(at, pair)| {
                let (rank, merged) = self.merge(pair[0].id, pair[1].id)?;
                Some(Reverse((rank, at, merged)))
            })
            .collect();
        while let Some(Reverse((_, at, merged))) = queue.pop() {
            let left = symbols[at];
            let Some(next) = left.next.filter(|_| left.length != 0) else {
                continue;
            };
            let right = symbols[next];
            // Another merge may have changed this pair since it was queued.
            if self.merge(left.id, right.id).map(|found| found.1) != Some(merged) {
                continue;
            }
            symbols[at].id = merged;
            symbols[at].length += right.length;
            symbols[at].next = right.next;
            symbols[next].length = 0;
            if let Some(before) = left.previous {
                if let Some((rank, id)) = self.merge(symbols[before].id, merged) {
                    queue.push(Reverse((rank, before, id)));
                }
            }
            if let Some(after) = right.next {
                symbols[after].previous = Some(at);
                if let Some((rank, id)) = self.merge(merged, symbols[after].id) {
                    queue.push(Reverse((rank, at, id)));
                }
            }
        }
    }
    /// Both sides of every merge, in order.
    #[cfg(test)]
    pub(super) fn pairs(&self) -> impl Iterator<Item = [&str; 2]> {
        let word = |id| self.words.get(id);
        self.merges.iter().map(move |m| [word(m[0]), word(m[1])])
    }
}

impl Model for Bpe {
    type Trainer = BpeTrainer;
    fn tokenize(&self, text: &str) -> tokenizers::Result<Vec<Token>> {
        let mut symbols = self.symbols(text);
        self.apply(&mut symbols);
        let mut start = 0;
        let left = symbols.iter().filter(|symbol| symbol.length != 0);
        Ok(left
            .map(|symbol| {
                let offsets = (start, start + symbol.length);
                start = offsets.1;
                Token::new(symbol.id, self.words.get(symbol.id).into(), offsets)
            })
            .collect())
    }
    fn token_to_id(&self, token: &str) -> Option<u32> {
        self.words.id(token)
    }
    fn id_to_token(&self, id: u32) -> Option<String> {
        ((id as usize) < self.words.ends.len()).then(|| self.words.get(id).into())
    }
    fn get_vocab(&self) -> HashMap<String, u32> {
        (0..self.words.ends.len() as u32)
            .map(|id| (self.words.get(id).into(), id))
            .collect()
    }
    fn get_vocab_size(&self) -> usize {
        self.words.ends.len()
    }
    fn save(&self, _: &Path, _: Option<&str>) -> tokenizers::Result<Vec<PathBuf>> {
        Err("The pinned Gemma tokenizer cannot be saved".into())
    }
    fn get_trainer(&self) -> BpeTrainer {
        BpeTrainer::default()
    }
}
