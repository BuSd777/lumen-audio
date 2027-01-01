//! Select a chromatic cover region instead of averaging borders and shadows.
pub fn dominant(picture: &image::RgbImage) -> [u8; 3] {
    let tiny = image::imageops::resize(picture, 48, 48, image::imageops::FilterType::Triangle);
    let mut buckets = [(0_f64, [0_f64; 3]); 36];
    for p in tiny.pixels() {
        let [r, g, b] = p.0.map(|v| f64::from(v) / 255.);
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        let saturation = if max > 0. { delta / max } else { 0. };
        if max < 0.22 || saturation < 0.25 || min > 0.84 {
            continue;
        }
        let hue = if max == r {
            ((g - b) / delta).rem_euclid(6.)
        } else if max == g {
            (b - r) / delta + 2.
        } else {
            (r - g) / delta + 4.
        };
        if (1.1..2.9).contains(&hue) && max < 0.48 && saturation < 0.65 {
            continue;
        }
        let weight = saturation.powf(2.5) * max.powf(1.4);
        let bucket = &mut buckets[((hue * 6.) as usize).min(35)];
        bucket.0 += weight;
        for (sum, value) in bucket.1.iter_mut().zip(p.0) {
            *sum += f64::from(value) * weight;
        }
    }
    let Some((weight, sum)) = buckets
        .iter()
        .filter(|b| b.0 > 0.)
        .max_by(|a, b| a.0.total_cmp(&b.0))
    else {
        return [124, 147, 163];
    };
    std::array::from_fn(|i| (sum[i] / weight).round().clamp(0., 255.) as u8)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vivid_region_wins_over_gray_black_and_muddy_green() {
        for backdrop in [[13, 17, 15], [77, 85, 79], [45, 67, 42]] {
            let mut image = image::RgbImage::from_pixel(100, 100, image::Rgb(backdrop));
            for x in 40..60 {
                for y in 0..100 {
                    image.put_pixel(x, y, image::Rgb([231, 78, 40]));
                }
            }
            let c = dominant(&image);
            assert!(c[0] > 190 && c[1] < 110 && c[2] < 80, "{c:?}");
        }
        assert_eq!(
            dominant(&image::RgbImage::from_pixel(
                10,
                10,
                image::Rgb([50, 50, 50])
            )),
            [124, 147, 163]
        );
    }
    #[test]
    fn saturated_green_is_kept_when_it_is_the_cover() {
        let c = dominant(&image::RgbImage::from_pixel(
            10,
            10,
            image::Rgb([20, 210, 70]),
        ));
        assert_eq!(c, [20, 210, 70]);
    }
}
