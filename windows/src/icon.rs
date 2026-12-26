//! Notification-area artwork: a clock face as alpha coverage, so the adapter
//! can tint it for light or dark taskbars at any DPI. Replace it with your own.

/// Samples per pixel along each axis.
const SAMPLES: u32 = 4;

/// Whether a point is inked, with the icon spanning -1 to 1 on both axes.
fn inked(x: f64, y: f64) -> bool {
    let distance = x.hypot(y);
    let rim = (0.66..=0.88).contains(&distance);
    let minute_hand = x.abs() <= 0.1 && (-0.5..=0.1).contains(&y);
    let hour_hand = y.abs() <= 0.1 && (-0.1..=0.4).contains(&x);
    rim || minute_hand || hour_hand
}

/// Alpha coverage from 0 to 255 for a `size` × `size` icon, in rows from the top.
#[must_use]
pub fn alpha(size: u32) -> Vec<u8> {
    let samples = f64::from(size * SAMPLES);
    let position =
        |pixel: u32, sample: u32| f64::from(2 * (pixel * SAMPLES + sample) + 1) / samples - 1.0;
    let mut pixels = Vec::with_capacity((size * size) as usize);
    for row in 0..size {
        for column in 0..size {
            let covered = (0..SAMPLES * SAMPLES)
                .filter(|sample| {
                    inked(
                        position(column, sample % SAMPLES),
                        position(row, sample / SAMPLES),
                    )
                })
                .count();
            let level = covered * 255 / (SAMPLES * SAMPLES) as usize;
            pixels.push(u8::try_from(level).unwrap_or(u8::MAX));
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clock_is_recognisable_at_every_tray_size() {
        for size in [16, 20, 24, 32, 48] {
            let pixels = alpha(size);
            assert_eq!(pixels.len(), (size * size) as usize);
            let at = |x: f64, y: f64| {
                let index = |v: f64| {
                    (0..size)
                        .take_while(|p| f64::from(*p) <= f64::midpoint(v, 1.0) * f64::from(size))
                        .last()
                        .unwrap_or(0)
                };
                pixels[(index(y) * size + index(x)) as usize]
            };
            assert_eq!(at(-1.0, -1.0), 0, "corner at {size}");
            assert!(at(-0.77, 0.0) > 128, "rim at {size}");
            assert!(at(0.0, 0.0) > 128, "centre at {size}");
            assert!(at(0.01, -0.35) > 64, "minute hand at {size}");
            assert_eq!(at(-0.35, 0.35), 0, "empty face at {size}");
        }
    }
}
