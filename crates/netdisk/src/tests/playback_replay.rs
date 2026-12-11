//! 从正式播放入口验证清理后重新转存；仅模拟网盘响应，不访问真实账号或媒体。
use crate::{quark, uc};
use serde_json::{Value, json};
use std::{
    cell::RefCell,
    collections::{BTreeMap, VecDeque},
    sync::Mutex,
};

pub(crate) static CACHE_LOCK: Mutex<()> = Mutex::new(());
type Expected = (String, Option<Value>, Value);
tokio::task_local! { static RESPONSES: RefCell<VecDeque<Expected>>; }

pub(crate) fn request(path: &str, body: &Option<Value>) -> Option<Result<Value, String>> {
    RESPONSES
        .try_with(|responses| {
            let (expected, payload, response) = responses
                .borrow_mut()
                .pop_front()
                .expect("unexpected netdisk request");
            assert!(
                path.starts_with(&expected),
                "expected {expected}, got {path}"
            );
            assert_eq!(body, &payload, "request payload for {path}");
            Ok(response)
        })
        .ok()
}

struct Store(Mutex<BTreeMap<String, String>>);
macro_rules! store_for {
    ($provider:ident) => {
        impl $provider::CredentialStore for Store {
            fn load(&self) -> Result<$provider::Account, String> {
                Ok($provider::Account {
                    id: "replay-account".into(),
                    cookie: "__puus=fixture".into(),
                    saved: self.0.lock().unwrap().clone(),
                })
            }
            fn save(&self, account: &$provider::Account) -> Result<(), String> {
                *self.0.lock().unwrap() = account.saved.clone();
                Ok(())
            }
            fn install_login(&self, _: &str, _: &str, _: &str) -> Result<(), String> {
                panic!("replay must not replace authorization")
            }
        }
    };
}
store_for!(quark);
store_for!(uc);

#[test]
fn replay_after_cleanup_transfers_original_share_and_requests_new_saved_file() {
    let _serial = CACHE_LOCK.lock().unwrap();
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
        for is_uc in [false, true] {
            let pr = if is_uc { "UCBrowser" } else { "ucpro" };
            let share = if is_uc { "https://drive.uc.cn/s/ReplayFixture" } else { "https://pan.quark.cn/s/ReplayFixture" };
            let key = "replay-account:ReplayFixture:original-file";
            let store = Store(Mutex::new(BTreeMap::from([(key.into(), "deleted-file".into())])));
            let queue = VecDeque::from([
                (format!("file/delete?pr={pr}"), Some(json!({"action_type":2,"filelist":["deleted-file"],"exclude_fids":[]})), json!({"data":{"finish":true}})),
                (format!("share/sharepage/token?pr={pr}"), Some(json!({"pwd_id":"ReplayFixture","passcode":""})), json!({"data":{"stoken":"fixture-token"}})),
                (format!("share/sharepage/detail?pr={pr}"), None, json!({"data":{"list":[{"fid":"original-file","dir":false,"share_fid_token":"file-token"}]}})),
                (format!("file/sort?pr={pr}"), None, json!({"data":{"list":[{"file_name":"MQTV","dir":true,"fid":"playback-folder"}]}})),
                (format!("share/sharepage/save?pr={pr}"), Some(json!({"fid_list":["original-file"],"fid_token_list":["file-token"],"to_pdir_fid":"playback-folder","pwd_id":"ReplayFixture","stoken":"fixture-token","pdir_fid":"0","scene":"link"})), json!({"data":{"task_id":"new-transfer"}})),
                (format!("task?pr={pr}"), None, json!({"data":{"status":2,"save_as_top_fids":["new-saved-file"]}})),
                (if is_uc { "file/download".into() } else { "file/v2/play".into() }, Some(if is_uc { json!({"fids":["new-saved-file"]}) } else { json!({"fid":"new-saved-file","resolutions":"normal,low,high,super,2k,4k","supports":"fmp4"}) }), json!({"data":{}})),
            ]);
            RESPONSES.scope(RefCell::new(queue), async {
                if is_uc { uc::playback::cleanup_saved(&store, None).await.unwrap(); }
                else { quark::playback::cleanup_saved(&store, None).await.unwrap(); }
                assert!(store.0.lock().unwrap().is_empty(), "successful deletion must remove old mapping");
                let result = if is_uc { uc::playback::uc_play(&store, share.into(), "0".into(), None, "original-file".into(), Some(1)).await }
                else { quark::playback::quark_play(&store, share.into(), "0".into(), None, "original-file".into(), Some(1)).await };
                // 在媒体地址响应边界结束测试，不放宽正式代理的 HTTPS 要求、不探测真实媒体。
                assert!(result.unwrap_err().contains(if is_uc { "未返回下载地址" } else { "未返回视频地址" }));
                assert_eq!(store.0.lock().unwrap().get(key).unwrap(), "new-saved-file");
                RESPONSES.with(|responses| assert!(responses.borrow().is_empty(), "fresh playback must consume all transfer requests"));
            }).await;
        }
    });
}
