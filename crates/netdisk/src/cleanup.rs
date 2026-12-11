//! 只删除宿主记录的转存文件；不遍历或清空用户的网盘目录。
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    future::Future,
};

/// 同账号记录按文件去重；保留当前选集及指向同一文件的别名，拒绝根目录标识。
fn candidates(
    account: &str,
    saved: &BTreeMap<String, String>,
    keep: Option<&str>,
) -> BTreeMap<String, Vec<String>> {
    let prefix = format!("{account}:");
    let retained = keep.and_then(|key| saved.get(key));
    let mut files = BTreeMap::<String, Vec<String>>::new();
    if account.is_empty() {
        return files;
    }
    for (key, fid) in saved {
        if key.starts_with(&prefix) && !fid.is_empty() && fid != "0" && Some(fid) != retained {
            files.entry(fid.clone()).or_default().push(key.clone());
        }
    }
    files
}

/// 分批提交删除并等待远端任务完成，每批成功后才提交本地记录变更。
/// 请求失败、任务失败或超时均保留未确认的记录；调用方持有对应网盘的授权锁。
pub(crate) async fn delete_saved<F, Fut, C>(
    account: &str,
    saved: &BTreeMap<String, String>,
    keep: Option<&str>,
    query: &str,
    mut request: F,
    mut commit: C,
) -> Result<(), String>
where
    F: FnMut(String, Option<Value>) -> Fut,
    Fut: Future<Output = Result<Value, String>>,
    C: FnMut(&BTreeMap<String, String>) -> Result<(), String>,
{
    let files: Vec<_> = candidates(account, saved, keep).into_iter().collect();
    for batch in files.chunks(100) {
        let ids: BTreeSet<_> = batch.iter().map(|(fid, _)| fid.as_str()).collect();
        let result = request(
            format!("file/delete?{query}"),
            Some(json!({
                "action_type": 2, "filelist": ids, "exclude_fids": []
            })),
        )
        .await?;
        if result["data"]["finish"] != true {
            let task = result["data"]["task_id"]
                .as_str()
                .filter(|id| !id.is_empty())
                .ok_or("网盘删除任务未返回 ID")?;
            let mut complete = false;
            for retry in 0..20 {
                if retry > 0 {
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                }
                let mut url = reqwest::Url::parse("https://placeholder/").unwrap();
                url.query_pairs_mut()
                    .extend_pairs([("task_id", task), ("retry_index", &retry.to_string())]);
                let status =
                    request(format!("task?{query}&{}", url.query().unwrap()), None).await?;
                match status["data"]["status"].as_i64() {
                    Some(2) => {
                        complete = true;
                        break;
                    }
                    Some(3) => return Err("网盘删除任务失败".into()),
                    Some(0 | 1) => {}
                    _ => return Err("网盘删除任务响应无效".into()),
                }
            }
            if !complete {
                return Err("网盘删除尚未完成，转存记录已保留".into());
            }
        }
        let removed = batch
            .iter()
            .flat_map(|(fid, keys)| keys.iter().map(move |key| (key.clone(), fid.clone())))
            .collect();
        commit(&removed)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "tests/cleanup.rs"]
mod tests;
