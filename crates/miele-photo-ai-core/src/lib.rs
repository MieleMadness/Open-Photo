//! Shared Gemma input/output contract. No filesystem, network, database or runtime ownership.
//! Hosts admit/decode/orient media and verify the model bundle before using these tensors.

pub const MODEL_KEY: &str =
    "embeddinggemma2-daa72c51243991dfcaf9f9137d2c573d8f7790c0-q8-affine64-v1-512";
pub const NATIVE_DIMENSIONS: usize = 768;
pub const OUTPUT_DIMENSIONS: usize = 512;
pub const MAX_PATCHES: usize = 2520;
pub const MAX_INPUT_PIXELS: u64 = 50_000_000;
pub const QUERY_PREFIX: &str = "task: search result | query: ";

/// Canonical portable asset names; adapted from Offline's read-only AI-pack preflight.
pub fn valid_asset_name(name: &str) -> bool {
    name.len() <= 180
        && !name.is_empty()
        && !name.starts_with('/')
        && !name.contains('\\')
        && name
            .split('/')
            .all(|part| !part.is_empty() && part != "." && part != "..")
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'/'))
}

pub struct ImageInputs {
    /// HWC RGB values in 16x16 patch order, padded to [1,2520,768].
    pub pixel_values: Vec<f32>,
    /// [column,row] per patch, padded with -1, shape [1,2520,2].
    pub pixel_position_ids: Vec<i64>,
    pub soft_tokens: usize,
}

pub fn validate_query(text: &str) -> Result<&str, String> {
    let text = text.trim();
    if text.is_empty() || text.chars().count() > 500 {
        return Err("Enter a semantic search phrase of at most 500 characters".into());
    }
    Ok(text)
}
pub fn search_query(text: &str) -> Result<String, String> {
    Ok(format!("{QUERY_PREFIX}{}", validate_query(text)?))
}

/// Validate this graph's native shape/values, truncate, then renormalize.
pub fn normalize_embedding(values: &[f32]) -> Result<Vec<f32>, String> {
    if values.len() != NATIVE_DIMENSIONS || values.iter().any(|v| !v.is_finite()) {
        return Err("Gemma returned an invalid embedding".into());
    }
    let norm = values[..OUTPUT_DIMENSIONS]
        .iter()
        .map(|v| f64::from(*v).powi(2))
        .sum::<f64>()
        .sqrt();
    if !norm.is_finite() || norm == 0.0 {
        return Err("Gemma returned an empty embedding".into());
    }
    Ok(values[..OUTPUT_DIMENSIONS]
        .iter()
        .map(|v| (f64::from(*v) / norm) as f32)
        .collect())
}

// Corner-aligned affine Catmull-Rom, 64 phases, 12-bit coefficients, zero background.
fn affine_rgb(
    source: &[u8],
    source_width: u32,
    source_height: u32,
    width: u32,
    height: u32,
) -> Vec<u8> {
    let weights = |coordinate: u32, input: u32, output: u32| {
        let p = f64::from(coordinate) * f64::from(input) / f64::from(output);
        let base = p.floor() as i64;
        let t = ((p - p.floor()) * 64.0).round() / 64.0;
        let cubic = |x: f64| {
            let x = x.abs();
            if x <= 1.0 {
                1.5 * x.powi(3) - 2.5 * x.powi(2) + 1.0
            } else if x < 2.0 {
                -0.5 * x.powi(3) + 2.5 * x.powi(2) - 4.0 * x + 2.0
            } else {
                0.0
            }
        };
        (
            base,
            [cubic(t + 1.0), cubic(t), cubic(1.0 - t), cubic(2.0 - t)].map(|v| (v * 4096.0) as i64),
        )
    };
    let xs: Vec<_> = (0..width)
        .map(|x| weights(x, source_width, width))
        .collect();
    let ys: Vec<_> = (0..height)
        .map(|y| weights(y, source_height, height))
        .collect();
    let mut output = vec![0u8; width as usize * height as usize * 3];
    for y in 0..height {
        for x in 0..width {
            let (sx, wx) = xs[x as usize];
            let (sy, wy) = ys[y as usize];
            let mut values = [0i64; 3];
            for (dy, weight_y) in wy.iter().enumerate() {
                let mut row = [0i64; 3];
                for (dx, weight_x) in wx.iter().enumerate() {
                    let px = sx + dx as i64 - 1;
                    let py = sy + dy as i64 - 1;
                    if px >= 0
                        && py >= 0
                        && px < i64::from(source_width)
                        && py < i64::from(source_height)
                    {
                        let pixel = (py as usize * source_width as usize + px as usize) * 3;
                        for c in 0..3 {
                            row[c] += i64::from(source[pixel + c]) * weight_x;
                        }
                    }
                }
                for c in 0..3 {
                    values[c] += ((row[c] + 2048) >> 12) * weight_y;
                }
            }
            let pixel = (y as usize * width as usize + x as usize) * 3;
            for (c, v) in values.into_iter().enumerate() {
                output[pixel + c] = ((v + 2048) >> 12).clamp(0, 255) as u8;
            }
        }
    }
    output
}

/// Input is contiguous, already oriented RGB8. Host byte/format/ownership limits stay in force.
pub fn prepare_rgb(width: u32, height: u32, source: &[u8]) -> Result<ImageInputs, String> {
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0
        || pixels > MAX_INPUT_PIXELS
        || pixels.checked_mul(3) != Some(source.len() as u64)
    {
        return Err("Invalid or oversized Gemma RGB input".into());
    }
    let (width, height) = (f64::from(width), f64::from(height));
    let factor = ((MAX_PATCHES * 256) as f64 / (width * height)).sqrt();
    let mut h = ((factor * height / 48.0).floor() as u32) * 48;
    let mut w = ((factor * width / 48.0).floor() as u32) * 48;
    if h == 0 && w == 0 {
        return Err("Invalid Gemma resize".into());
    }
    if h == 0 {
        h = 48;
        w = ((width / height).floor() as u32)
            .saturating_mul(48)
            .min(13440);
    } else if w == 0 {
        w = 48;
        h = ((height / width).floor() as u32)
            .saturating_mul(48)
            .min(13440);
    }
    let count = (w / 16) as usize * (h / 16) as usize;
    if count == 0 || count > MAX_PATCHES {
        return Err("Gemma image exceeds patch budget".into());
    }
    let rgb = affine_rgb(source, width as u32, height as u32, w, h);
    let mut pixels = vec![0f32; MAX_PATCHES * 768];
    let mut positions = vec![-1i64; MAX_PATCHES * 2];
    let mut offset = 0;
    for row in 0..h / 16 {
        for col in 0..w / 16 {
            let patch = (row * (w / 16) + col) as usize;
            positions[patch * 2] = i64::from(col);
            positions[patch * 2 + 1] = i64::from(row);
            for dy in 0..16 {
                for dx in 0..16 {
                    for c in 0..3 {
                        let pixel =
                            ((row * 16 + dy) as usize * w as usize + (col * 16 + dx) as usize) * 3;
                        pixels[offset] = f32::from(rgb[pixel + c]) / 255.0;
                        offset += 1;
                    }
                }
            }
        }
    }
    Ok(ImageInputs {
        pixel_values: pixels,
        pixel_position_ids: positions,
        soft_tokens: count / 9,
    })
}
