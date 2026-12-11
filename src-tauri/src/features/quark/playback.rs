use super::{
    authorization::{lease, refresh_invalid},
    credentials::{LOCK, Store, load},
};
use serde_json::Value;
/// 准备应用授权并调用网盘包；失效后只刷新账号，不自动重复转存。
pub async fn quark_play(
    share: String,
    parent: String,
    passcode: Option<String>,
    fid: String,
    page: Option<u32>,
) -> Result<Value, String> {
    // 切换网盘来源时先停止并清理另一网盘，避免跨提供商的旧转存一直保留。
    mqtv_netdisk::uc::shutdown();
    if crate::features::uc::playback::cleanup_saved(None)
        .await
        .is_err()
    {
        eprintln!("UC转存文件清理未完成，记录已保留，继续准备播放");
    }
    let _guard = LOCK.lock().await;
    let mut s = load()?;
    lease(&mut s, &[]).await?;
    match mqtv_netdisk::quark::playback::quark_play(&Store, share, parent, passcode, fid, page)
        .await
    {
        Err(e) if e == "AUTH_INVALID" => {
            s = load()?;
            refresh_invalid(&mut s).await?;
            Err("原授权已失效，已获取新的账号授权，请重新点击选集播放".into())
        }
        result => result,
    }
}

/// 只返回当前媒体会话的累计下载字节，不读取账号或发起网络请求。
#[tauri::command]
pub fn quark_downloaded_bytes(url: String) -> Option<u64> {
    mqtv_netdisk::quark::downloaded_bytes(&url)
}

/// 在共享授权锁内清理已记录转存；迟到的关窗任务不能删除新窗口的播放文件。
/// 只使用当前缓存凭证，不领取后台账号或刷新授权。
pub(crate) async fn cleanup_saved(closed_revision: Option<u64>) -> Result<(), String> {
    let _guard = LOCK.lock().await;
    if closed_revision.is_some_and(|revision| !crate::request_scope::closed(revision)) {
        return Ok(());
    }
    if load()?.lease.is_none() {
        return Ok(());
    }
    mqtv_netdisk::quark::playback::cleanup_saved(&Store, None).await
}
