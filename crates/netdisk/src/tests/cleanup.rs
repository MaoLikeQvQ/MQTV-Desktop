use super::*;
use std::{cell::RefCell, collections::VecDeque};

fn run(future: impl Future<Output = ()>) {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future);
}

#[test]
fn only_owned_account_files_are_deleted_and_current_aliases_are_kept() {
    run(async {
        let saved = BTreeMap::from([
            ("a:share:old".into(), "old-fid".into()),
            ("a:share:duplicate".into(), "old-fid".into()),
            ("a:share:current".into(), "current-fid".into()),
            ("a:other:alias".into(), "current-fid".into()),
            ("ab:share:other-account".into(), "other-fid".into()),
            ("a:share:root".into(), "0".into()),
            ("a:share:empty".into(), "".into()),
            ("unrecognized-key".into(), "unrecognized-fid".into()),
        ]);
        let remaining = RefCell::new(saved.clone());
        let requests = RefCell::new(Vec::new());
        delete_saved(
            "a",
            &saved,
            Some("a:share:current"),
            "pr=ucpro&fr=pc&uc_param_str=",
            |path, body| {
                requests.borrow_mut().push((path, body));
                std::future::ready(Ok(json!({"data":{"finish":true}})))
            },
            |removed| {
                remaining
                    .borrow_mut()
                    .retain(|key, fid| removed.get(key) != Some(fid));
                Ok(())
            },
        )
        .await
        .unwrap();
        assert_eq!(
            *requests.borrow(),
            vec![(
                "file/delete?pr=ucpro&fr=pc&uc_param_str=".into(),
                Some(json!({"action_type":2,"filelist":["old-fid"],"exclude_fids":[]}))
            )]
        );
        assert_eq!(remaining.borrow().len(), saved.len() - 2);
        assert_eq!(
            remaining.borrow().get("a:share:current").unwrap(),
            "current-fid"
        );
        assert_eq!(
            remaining.borrow().get("ab:share:other-account").unwrap(),
            "other-fid"
        );
    });
}

#[test]
fn delete_task_must_complete_before_records_are_removed() {
    run(async {
        let saved = BTreeMap::from([("a:share:file".into(), "fid".into())]);
        let responses = RefCell::new(VecDeque::from([
            json!({"data":{"task_id":"task with & symbols"}}),
            json!({"data":{"status":1}}),
            json!({"data":{"status":2}}),
        ]));
        let committed = RefCell::new(false);
        delete_saved(
            "a",
            &saved,
            None,
            "pr=UCBrowser&fr=pc&uc_param_str=",
            |path, body| {
                assert!(!*committed.borrow());
                if body.is_none() {
                    assert!(path.starts_with("task?pr=UCBrowser&fr=pc&uc_param_str=&"));
                    let url =
                        reqwest::Url::parse(&format!("https://fixture.invalid/{path}")).unwrap();
                    assert_eq!(
                        url.query_pairs()
                            .find(|(key, _)| key == "task_id")
                            .unwrap()
                            .1,
                        "task with & symbols"
                    );
                }
                std::future::ready(Ok(responses.borrow_mut().pop_front().unwrap()))
            },
            |removed| {
                assert!(responses.borrow().is_empty());
                assert_eq!(removed, &saved);
                *committed.borrow_mut() = true;
                Ok(())
            },
        )
        .await
        .unwrap();
        assert!(*committed.borrow());
    });
}

#[test]
fn failed_unknown_or_unconfirmed_deletes_keep_the_records() {
    run(async {
        let saved = BTreeMap::from([("a:s:f".into(), "fid".into())]);
        for response in [
            Err("AUTH_INVALID".into()),
            Ok(json!({})),
            Ok(json!({"data":{"task_id":"job"}})),
        ] {
            let result = delete_saved(
                "a",
                &saved,
                None,
                "pr=ucpro",
                |_, body| {
                    std::future::ready(if body.is_some() {
                        response.clone()
                    } else {
                        Ok(json!({"data":{"status":3}}))
                    })
                },
                |_| panic!("failed delete must not remove local records"),
            )
            .await;
            assert!(result.is_err());
        }
    });
}

#[test]
fn successful_batches_are_committed_even_when_a_later_batch_fails() {
    run(async {
        let saved: BTreeMap<String, String> = (0..101)
            .map(|index| (format!("a:s:{index:03}"), format!("fid-{index:03}")))
            .collect();
        let remaining = RefCell::new(saved.clone());
        let count = RefCell::new(0);
        let result = delete_saved(
            "a",
            &saved,
            None,
            "pr=ucpro",
            |_, body| {
                *count.borrow_mut() += 1;
                let ids = body.unwrap()["filelist"].as_array().unwrap().len();
                std::future::ready(if *count.borrow() == 1 {
                    assert_eq!(ids, 100);
                    Ok(json!({"data":{"finish":true}}))
                } else {
                    assert_eq!(ids, 1);
                    Err("network failure".into())
                })
            },
            |removed| {
                remaining
                    .borrow_mut()
                    .retain(|key, fid| removed.get(key) != Some(fid));
                Ok(())
            },
        )
        .await;
        assert!(result.is_err());
        assert_eq!(remaining.borrow().len(), 1);
    });
}

#[test]
fn cancelling_a_delete_keeps_unconfirmed_records() {
    run(async {
        let saved = BTreeMap::from([("a:s:f".into(), "fid".into())]);
        let result = tokio::time::timeout(
            std::time::Duration::from_millis(10),
            delete_saved(
                "a",
                &saved,
                None,
                "pr=ucpro",
                |_, _| std::future::pending::<Result<Value, String>>(),
                |_| panic!("cancelled delete must not remove records"),
            ),
        )
        .await;
        assert!(result.is_err());
    });
}
