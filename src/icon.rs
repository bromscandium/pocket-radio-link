pub fn rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let mut px = vec![0u8; (size * size * 4) as usize];
    let panel = [38u8, 37, 33, 255];
    let edge = [70u8, 66, 58, 255];
    let orange = [219u8, 135, 41, 255];
    let lcd = [224u8, 217, 199, 255];
    let dark = [24u8, 23, 21, 255];

    let inside_round = |x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32| {
        let cx = x.clamp(x0 + r, x1 - r);
        let cy = y.clamp(y0 + r, y1 - r);
        x >= x0 && x <= x1 && y >= y0 && y <= y1 && (x - cx).powi(2) + (y - cy).powi(2) <= r * r
    };

    for py in 0..size {
        for pxi in 0..size {
            let x = (pxi as f32 + 0.5) / s;
            let y = (py as f32 + 0.5) / s;
            let mut c: Option<[u8; 4]> = None;

            let ax = 0.70 - (y - 0.06) * 0.35;
            if y > 0.04 && y < 0.32 && (x - ax).abs() < 0.035 {
                c = Some(edge);
            }
            if (x - 0.71).powi(2) + (y - 0.05).powi(2) < 0.045f32.powi(2) {
                c = Some(orange);
            }
            if inside_round(x, y, 0.08, 0.28, 0.92, 0.96, 0.10) {
                c = Some(edge);
            }
            if inside_round(x, y, 0.12, 0.32, 0.88, 0.92, 0.07) {
                c = Some(panel);
            }
            if inside_round(x, y, 0.20, 0.40, 0.80, 0.56, 0.03) {
                c = Some(dark);
                if y > 0.46 && y < 0.50 && x > 0.26 && x < 0.74 {
                    c = Some(lcd);
                }
                if (x - 0.55).abs() < 0.02 && y > 0.42 && y < 0.54 {
                    c = Some(orange);
                }
            }
            let gx = (x - 0.36) / 0.115;
            let gy = (y - 0.75) / 0.115;
            if gx * gx + gy * gy < 1.0 {
                let ring = ((gx * gx + gy * gy).sqrt() * 3.0).fract();
                c = Some(if ring < 0.5 { dark } else { edge });
            }
            if (x - 0.68).powi(2) + (y - 0.75).powi(2) < 0.085f32.powi(2) {
                c = Some(orange);
            }
            if (x - 0.68).powi(2) + (y - 0.75).powi(2) < 0.035f32.powi(2) {
                c = Some(dark);
            }

            if let Some(c) = c {
                let i = ((py * size + pxi) * 4) as usize;
                px[i..i + 4].copy_from_slice(&c);
            }
        }
    }
    px
}
