//! Large 8-bit editor previews. Stream the two Lanczos passes through one row
//! per worker instead of retaining a source-width RGBA float image.
//! Keep pixel centers, edge normalization and rounding aligned with image 0.25.
use image::{imageops::FilterType, DynamicImage, GenericImageView};

struct Span {
    first: usize,
    weights: Vec<f32>,
}

fn sinc(x: f32) -> f32 {
    if x == 0.0 {
        return 1.0;
    }
    let angle = std::f32::consts::PI * x;
    angle.sin() / angle
}

fn spans(input: usize, output: usize) -> Vec<Span> {
    let scale = input as f32 / output as f32;
    debug_assert!(scale >= 1.);
    (0..output)
        .map(|index| {
            let center = (index as f32 + 0.5) * scale;
            let first = ((center - 3. * scale).floor() as usize).min(input - 1);
            let end = ((center + 3. * scale).ceil() as usize).clamp(first + 1, input);
            let mut weights: Vec<_> = (first..end)
                .map(|i| {
                    let x = (i as f32 - (center - 0.5)) / scale;
                    if x.abs() < 3. {
                        sinc(x) * sinc(x / 3.)
                    } else {
                        0.
                    }
                })
                .collect();
            let total = weights.iter().sum::<f32>();
            for weight in &mut weights {
                *weight /= total;
            }
            Span { first, weights }
        })
        .collect()
}

fn downsample<const N: usize>(
    pixels: &[u8],
    stride: usize,
    width: usize,
    height: usize,
    output: &mut [u8],
) {
    let horizontal = spans(stride / N, width);
    let vertical = spans(pixels.len() / stride, height);
    let workers = std::thread::available_parallelism().map_or(1, |n| (n.get() / 2).clamp(1, 4));
    let rows = height.div_ceil(workers);
    std::thread::scope(|scope| {
        for (band, targets) in output
            .chunks_mut(rows * width * N)
            .zip(vertical.chunks(rows))
        {
            let horizontal = &horizontal;
            scope.spawn(move || {
                let mut line = vec![0f32; stride];
                for (row, y) in band.chunks_exact_mut(width * N).zip(targets) {
                    line.fill(0.);
                    let source = pixels[y.first * stride..].chunks_exact(stride);
                    for (weight, scan) in y.weights.iter().zip(source) {
                        for (acc, &channel) in line.iter_mut().zip(scan) {
                            *acc += f32::from(channel) * weight;
                        }
                    }
                    for (dest, x) in row.as_chunks_mut::<N>().0.iter_mut().zip(horizontal) {
                        let mut values = [0f32; N];
                        let (samples, _) = line[x.first * N..].as_chunks::<N>();
                        for (weight, sample) in x.weights.iter().zip(samples) {
                            for channel in 0..N {
                                values[channel] += sample[channel] * weight;
                            }
                        }
                        for (channel, value) in dest.iter_mut().zip(values) {
                            *channel = value.round() as u8;
                        }
                    }
                }
            });
        }
    });
}

pub(super) fn resize(image: DynamicImage, width: u32, height: u32) -> DynamicImage {
    let (w, h) = image.dimensions();
    if (w, h) == (width, height) {
        return image;
    }
    if w <= 20000
        && h <= 20000
        && w >= width
        && h >= height
        && width > 0
        && height > 0
        && u64::from(w) * u64::from(h) >= 1_000_000
    {
        match &image {
            DynamicImage::ImageRgb8(rgb) => {
                let mut preview = image::RgbImage::new(width, height);
                downsample::<3>(
                    rgb.as_raw(),
                    w as usize * 3,
                    width as usize,
                    height as usize,
                    preview.as_mut(),
                );
                return DynamicImage::ImageRgb8(preview);
            }
            DynamicImage::ImageRgba8(rgba) => {
                let mut preview = image::RgbaImage::new(width, height);
                downsample::<4>(
                    rgba.as_raw(),
                    w as usize * 4,
                    width as usize,
                    height as usize,
                    preview.as_mut(),
                );
                return DynamicImage::ImageRgba8(preview);
            }
            _ => {}
        }
    }
    image.resize_exact(width, height, FilterType::Lanczos3)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn matches_lanczos_across_edges_bands_and_transparency() {
        for (w, h, x, y) in [
            (257, 149, 91, 53),
            (199, 65, 31, 7),
            (3, 37, 1, 21),
            (43, 1, 9, 1),
            (24, 29, 23, 26),
        ] {
            let rgba = image::RgbaImage::from_fn(w, h, |a, b| {
                image::Rgba([(a * 41) as u8, (b * 83) as u8, (a ^ b) as u8, (a * b) as u8])
            });
            let original = DynamicImage::ImageRgba8(rgba);
            for input in [
                original.clone(),
                DynamicImage::ImageRgb8(original.to_rgb8()),
            ] {
                let expected = input.resize_exact(x, y, FilterType::Lanczos3);
                let mut actual = vec![0; expected.as_bytes().len()];
                if input.as_rgb8().is_some() {
                    downsample::<3>(
                        input.as_bytes(),
                        w as usize * 3,
                        x as usize,
                        y as usize,
                        &mut actual,
                    );
                } else {
                    downsample::<4>(
                        input.as_bytes(),
                        w as usize * 4,
                        x as usize,
                        y as usize,
                        &mut actual,
                    );
                }
                assert_eq!(actual, expected.as_bytes());
            }
        }
    }
}
