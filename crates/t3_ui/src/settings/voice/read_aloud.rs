//! Settings → Voice → Read aloud（对齐上游 `ReadAloudSettingsSection.tsx`）。
//!
//! 显式占位：本客户端尚未启用 `rune/speech`（TTS）feature，因此不渲染
//! 不可用的 provider / model / voice / speed 控件；待 TTS 接线后替换为真实设置行。

use rune::El;

use crate::settings::{SettingsSection, setting_row};
use crate::theme::{self, Palette};

pub(super) fn section(p: Palette) -> El {
    SettingsSection::new("read-aloud-section", "Read aloud")
        .rows(vec![setting_row(
            "Read aloud",
            "Text-to-speech playback is not enabled in this client yet.",
            "Unavailable",
            p,
        )])
        .build(&theme::kit(&p))
}
