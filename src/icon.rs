//! App/tray icon drawn in code (no image files): a rounded square in the
//! accent colour with a dark "activity pulse" mark.

/// RGBA pixels of a `size`×`size` icon.
pub fn icon_rgba(size: u32, accent: [u8; 3]) -> Vec<u8> {
    let s = size as f32;
    let radius = s * 0.22;
    let mut px = vec![0u8; (size * size * 4) as usize];
    let dark = [11u8, 15, 20];

    for y in 0..size {
        for x in 0..size {
            let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
            // Rounded-rectangle coverage (1px anti-aliasing).
            let dx = (radius - fx).max(fx - (s - radius)).max(0.0);
            let dy = (radius - fy).max(fy - (s - radius)).max(0.0);
            let dist = (dx * dx + dy * dy).sqrt() - radius;
            let alpha = (0.5 - dist).clamp(0.0, 1.0);
            if alpha <= 0.0 {
                continue;
            }
            let mut rgb = accent;
            if on_pulse(fx / s, fy / s, 1.6 / s) {
                rgb = dark;
            }
            let i = ((y * size + x) * 4) as usize;
            px[i..i + 3].copy_from_slice(&rgb);
            px[i + 3] = (alpha * 255.0) as u8;
        }
    }
    px
}

/// Is the normalised point on the pulse polyline (with half-width `w` + base)?
fn on_pulse(x: f32, y: f32, w: f32) -> bool {
    const PTS: [(f32, f32); 6] = [
        (0.18, 0.55),
        (0.36, 0.55),
        (0.45, 0.30),
        (0.57, 0.74),
        (0.66, 0.50),
        (0.82, 0.50),
    ];
    let half = 0.055 + w * 0.5;
    PTS.windows(2).any(|seg| {
        let ((x1, y1), (x2, y2)) = (seg[0], seg[1]);
        let (vx, vy) = (x2 - x1, y2 - y1);
        let t = (((x - x1) * vx + (y - y1) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
        let (px, py) = (x1 + t * vx - x, y1 + t * vy - y);
        (px * px + py * py).sqrt() <= half
    })
}
