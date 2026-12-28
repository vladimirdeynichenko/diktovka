//! Рисунок иконки приложения: скруглённый квадрат с градиентом, микрофон.
//! Используется и в рантайме (иконка окна), и в build.rs (иконка exe).

/// RGBA-пиксели иконки размера `n`×`n` (со сглаживанием 4×4).
pub fn render(n: usize) -> Vec<u8> {
    const SS: usize = 4;
    let mut rgba = vec![0u8; n * n * 4];
    let unit = 64.0 / n as f32;
    for y in 0..n {
        for x in 0..n {
            let mut acc = [0.0f32; 4];
            for sy in 0..SS {
                for sx in 0..SS {
                    let fx = (x as f32 + (sx as f32 + 0.5) / SS as f32) * unit;
                    let fy = (y as f32 + (sy as f32 + 0.5) / SS as f32) * unit;
                    if let Some(c) = sample(fx, fy) {
                        for k in 0..3 {
                            acc[k] += c[k];
                        }
                        acc[3] += 1.0;
                    }
                }
            }
            if acc[3] > 0.0 {
                let i = (y * n + x) * 4;
                for k in 0..3 {
                    rgba[i + k] = (acc[k] / acc[3]).round() as u8;
                }
                rgba[i + 3] = (acc[3] / (SS * SS) as f32 * 255.0).round() as u8;
            }
        }
    }
    rgba
}

/// Цвет в точке (координаты в сетке 64×64) или `None` за пределами иконки.
fn sample(fx: f32, fy: f32) -> Option<[f32; 3]> {
    let (cx, cy, half, r) = (32.0f32, 32.0f32, 29.0f32, 13.0f32);
    let qx = (fx - cx).abs() - (half - r);
    let qy = (fy - cy).abs() - (half - r);
    let d = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt() + qx.max(qy).min(0.0) - r;
    if d > 0.0 {
        return None;
    }
    let t = (fx + fy) / 128.0;
    let mut c = [22.0 + 10.0 * t, 178.0 - 52.0 * t, 152.0 + 40.0 * t];
    // Капсула микрофона, дуга держателя, ножка и подставка.
    let seg = |ax: f32, ay: f32, bx: f32, by: f32| {
        let (dx, dy) = (bx - ax, by - ay);
        let k = (((fx - ax) * dx + (fy - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        ((fx - ax - dx * k).powi(2) + (fy - ay - dy * k).powi(2)).sqrt()
    };
    let ring = ((fx - 32.0).powi(2) + (fy - 30.0).powi(2)).sqrt();
    let white = seg(32.0, 20.0, 32.0, 30.0) < 7.5
        || (fy >= 30.0 && (ring - 14.0).abs() < 2.2)
        || seg(18.0, 28.5, 18.0, 30.0) < 2.2
        || seg(46.0, 28.5, 46.0, 30.0) < 2.2
        || seg(32.0, 44.0, 32.0, 50.0) < 2.2
        || seg(25.5, 51.0, 38.5, 51.0) < 2.2;
    if white {
        for ch in &mut c {
            *ch += (255.0 - *ch) * 0.96;
        }
    }
    Some(c)
}
