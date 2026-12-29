//! 复刻 t3code `index.css:2033` 的 `--surface-grain`：
//! `feTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='4' stitchTiles='stitch'`
//! 的 256×256 平铺噪点，`rect opacity='0.035'` 叠在 `bg-sidebar` / `bg-background` 表面。
//!
//! 上游注释称其为 "subtle brightening"：桌面端 Electron 实测侧边栏空白区为
//! `(9~14)` 的噪点分布、主画布为 `(0,0,0)`（主区域 grain 被不透明 `bg-background`
//! 子层盖住）。headless Chromium 预览对该 SVG data URL 的滤镜渲染几乎不提亮，
//! 因此不能按浏览器预览判断侧边栏与画布是否同色。详见 docs/t3code/browser-inspection.md。

use rune::Pixels;

pub const TILE: f32 = 256.0;
const SIZE: u32 = 256;
/// 上游 SVG `<rect opacity='0.035'>`。
pub const OPACITY: f32 = 0.035;

fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + t * (b - a)
}

/// SVG `feTurbulence` 的 8 个 Perlin 梯度。
fn grad(hash: u32, x: f32, y: f32) -> f32 {
    const GX: [f32; 8] = [1.0, -1.0, 1.0, -1.0, 1.0, -1.0, 0.0, 0.0];
    const GY: [f32; 8] = [1.0, 1.0, -1.0, -1.0, 0.0, 0.0, 1.0, -1.0];
    let h = (hash & 7) as usize;
    GX[h] * x + GY[h] * y
}

fn hash(x: u32, y: u32, seed: u32) -> u32 {
    let mut v = x
        .wrapping_mul(3_747_613_933)
        .wrapping_add(y.wrapping_mul(668_265_263))
        .wrapping_add(seed.wrapping_mul(1_442_695_041));
    v = (v ^ (v >> 13)).wrapping_mul(1_274_126_177);
    v ^ (v >> 16)
}

/// `stitchTiles='stitch'`：每 octave 的晶格数取整，使 256px 边界无缝平铺。
fn perlin(x: f32, y: f32, period: u32, seed: u32) -> f32 {
    let xi = x.floor();
    let yi = y.floor();
    let xf = x - xi;
    let yf = y - yi;
    let (x0, y0) = ((xi as u32) % period, (yi as u32) % period);
    let (x1, y1) = ((x0 + 1) % period, (y0 + 1) % period);
    let u = fade(xf);
    lerp(
        lerp(
            grad(hash(x0, y0, seed), xf, yf),
            grad(hash(x1, y0, seed), xf - 1.0, yf),
            u,
        ),
        lerp(
            grad(hash(x0, y1, seed), xf, yf - 1.0),
            grad(hash(x1, y1, seed), xf - 1.0, yf - 1.0),
            u,
        ),
        fade(yf),
    )
}

/// `fractalNoise` 的 4 个 octave 叠加，归一化到约 `[0, 1]`。
fn fractal_noise(x: f32, y: f32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 1.0;
    let mut freq = 0.9_f32;
    for octave in 0..4 {
        let period = (SIZE as f32 * freq).round().max(1.0) as u32;
        sum += perlin(x * freq, y * freq, period, octave) * amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    (0.5 + sum * 0.5).clamp(0.0, 1.0)
}

/// 256×256 平铺噪点纹理：白色 RGB + 噪声驱动的低 alpha，叠在深色底上即
/// `feTurbulence` 的细微提亮。缓存为一次生成的静态纹理，避免每帧重建。
pub fn pixels() -> Pixels {
    static GRAIN: std::sync::OnceLock<Pixels> = std::sync::OnceLock::new();
    GRAIN
        .get_or_init(|| {
            let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
            for y in 0..SIZE {
                for x in 0..SIZE {
                    let n = fractal_noise(x as f32, y as f32);
                    let alpha = (n * OPACITY * 255.0).round() as u8;
                    rgba.extend_from_slice(&[255, 255, 255, alpha]);
                }
            }
            Pixels::from_rgba(SIZE, SIZE, rgba)
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grain_tile_has_subtle_nonzero_brightening() {
        let px = pixels();
        let bytes = px.rgba();
        assert_eq!(bytes.len(), (SIZE * SIZE * 4) as usize);
        let mut min = 255u8;
        let mut max = 0u8;
        let mut sum = 0u64;
        for [r, g, b, a] in bytes.as_chunks::<4>().0 {
            assert_eq!((*r, *g, *b), (255, 255, 255));
            min = min.min(*a);
            max = max.max(*a);
            sum += *a as u64;
        }
        let mean = sum as f64 / (SIZE * SIZE) as f64;
        assert!(mean > 2.0 && mean < 12.0, "unexpected mean alpha {mean}");
        assert!(max > min, "grain must vary across pixels");
    }
}
