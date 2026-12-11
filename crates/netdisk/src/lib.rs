//! 独立网盘能力；凭证持久化由调用方提供，不依赖 Tauri 或 tvadmin。
mod cleanup;
pub mod quark;
pub mod uc;

#[cfg(test)]
#[path = "tests/playback_replay.rs"]
mod playback_replay_tests;
