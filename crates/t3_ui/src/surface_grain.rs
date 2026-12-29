//! 复刻 t3code `apps/web/src/index.css:2034` 的 `--surface-grain`：
//! `feTurbulence type='fractalNoise' baseFrequency='0.9' numOctaves='4' stitchTiles='stitch'`
//! 的 256×256 平铺噪点，`rect opacity='0.035'` 叠在 `body` 与 `bg-sidebar surface-grain` 表面。
//!
//! Rune 的 SVG 渲染器不支持 `feTurbulence`，因此用同引擎 Electron 把上游那段
//! SVG data URL 离线渲染成 256×256 灰度纹理（`surface_grain_data.bin`）后直接嵌入，
//! 避免手写噪声近似与强度猜测。上游 `body` + `bg-sidebar surface-grain` 叠两层，
//! 本模块据此提供 `pixels()` 与 `LAYERS`。详见 docs/t3code/browser-inspection.md。
//!
//! 已知未解决问题：两层上游纹理在 Rune 下均值约 6.24，低于桌面端 Electron 实测
//! 的 `(9~14)`（均值约 11）；不再用估算系数补差，见
//! `docs/issues/surface-grain-brightness.md`。

use rune::Pixels;

pub const TILE: f32 = 256.0;
const SIZE: u32 = 256;

/// 上游 `body` 与 `bg-sidebar surface-grain` 各叠一层，共两层。
pub const LAYERS: usize = 2;

/// 上游 SVG 的真实 `feTurbulence` 渲染结果（Electron 离线烘焙，256×256 灰度）。
const GRAIN_GRAY: &[u8; (SIZE * SIZE) as usize] = include_bytes!("surface_grain_data.bin");

/// 256×256 平铺噪点纹理：白色 RGB + 上游亮度作 alpha，叠在深色底上即
/// `feTurbulence` 的细微提亮。缓存为一次生成的静态纹理，避免每帧重建。
pub fn pixels() -> Pixels {
    static GRAIN: std::sync::OnceLock<Pixels> = std::sync::OnceLock::new();
    GRAIN
        .get_or_init(|| {
            let mut rgba = Vec::with_capacity((SIZE * SIZE * 4) as usize);
            for &g in GRAIN_GRAY {
                rgba.extend_from_slice(&[255, 255, 255, g]);
            }
            Pixels::from_rgba(SIZE, SIZE, rgba)
        })
        .clone()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grain_tile_matches_upstream_svg_bake() {
        let px = pixels();
        let bytes = px.rgba();
        assert_eq!(bytes.len(), (SIZE * SIZE * 4) as usize);
        let mut min = 255u8;
        let mut max = 0u8;
        let mut sum = 0u64;
        for (chunk, &expected) in bytes.as_chunks::<4>().0.iter().zip(GRAIN_GRAY.iter()) {
            let &[r, g, b, a] = chunk;
            assert_eq!((r, g, b), (255, 255, 255));
            assert_eq!(a, expected);
            min = min.min(a);
            max = max.max(a);
            sum += a as u64;
        }
        let mean = sum as f64 / (SIZE * SIZE) as f64;
        assert!((mean - 3.15).abs() < 0.3, "unexpected mean alpha {mean}");
        assert!(max > min, "grain must vary across pixels");
    }
}
