//! 网盘清理不属于可取消的播放器请求；关窗后仍完成删除并保留失败记录。
use super::{quark, uc};

/// 清理各网盘记录；正常退出会等待完成，每个提供商最多等待三十秒。
pub(crate) async fn cleanup(closed_revision: Option<u64>) {
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(30),
        quark::playback::cleanup_saved(closed_revision),
    )
    .await;
    report("夸克", result);
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(30),
        uc::playback::cleanup_saved(closed_revision),
    )
    .await;
    report("UC", result);
}

/// 清理失败仅写原生日志，不通知界面；日志不包含账号、Cookie 或远端响应正文。
fn report(provider: &str, result: Result<Result<(), String>, tokio::time::error::Elapsed>) {
    if !matches!(result, Ok(Ok(()))) {
        let message =
            format!("{provider}转存文件清理未完成，记录已保留，下次播放或关闭播放器时将再次尝试。");
        eprintln!("{message}");
    }
}
