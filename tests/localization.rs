use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};
use traffic_monitor_rs::localization::{LanguageSession, LanguageSettings, LanguageStore};

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "tm-language-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn saved_language_applies_on_next_start_without_changing_the_current_session() {
    let fixture = Fixture::new();
    let store = LanguageStore::new(&fixture.0);
    let current = LanguageSession::start(&store, "zh-CN").unwrap();
    assert_eq!(current.text("上传"), "上传");
    let selected = LanguageSettings::for_language("en-US").unwrap();
    store.save(&selected).unwrap();
    assert_eq!(current.text("上传"), "上传");
    let restarted = LanguageSession::start(&store, "zh-CN").unwrap();
    assert_eq!(restarted.text("上传"), "Upload");
    assert_eq!(store.load().unwrap(), selected);
}

#[test]
fn missing_language_or_translation_returns_chinese_text_with_an_explicit_reason() {
    use traffic_monitor_rs::localization::{Catalog, FallbackReason};
    let unknown = Catalog::new("zz-ZZ");
    let upload = unknown.lookup("上传");
    assert_eq!(upload.text, "上传");
    assert_eq!(upload.fallback, Some(FallbackReason::MissingLanguage));
    let english = Catalog::new("en-GB");
    assert_eq!(english.lookup("上传").text, "Upload");
    let missing = english.lookup("尚未提供译文的项目");
    assert_eq!(missing.text, "尚未提供译文的项目");
    assert_eq!(missing.fallback, Some(FallbackReason::MissingTranslation));
    let empty = english.lookup("");
    assert!(!empty.text.is_empty());
    assert_eq!(empty.fallback, Some(FallbackReason::MissingTranslation));
}

#[test]
fn shipped_english_keeps_host_metrics_and_process_monitor_wording_available() {
    use traffic_monitor_rs::localization::Catalog;
    let english = Catalog::new("en-US");
    assert_eq!(english.lookup("上传").text, "Upload");
    assert_eq!(english.lookup("程序类别").text, "Category");
    assert_eq!(english.lookup("协议").text, "Protocol");
    assert_eq!(english.lookup("界面语言").text, "Language");
}

#[test]
fn malformed_translation_resources_and_templates_have_explicit_nonblank_fallbacks() {
    use traffic_monitor_rs::localization::{Catalog, FallbackReason};
    assert!(Catalog::from_json("en-US", "not JSON").is_err());
    let catalog = Catalog::from_json("en-US", r#"{"version":1,"language":"en-US","entries":{"已保存 {0}":"Saved {1}","已读取 {0}":"Read {0}","状态":""}}"#).unwrap();
    let invalid = catalog.format("已保存 {0}", &["custom 用户路径"]);
    assert_eq!(invalid.text, "已保存 custom 用户路径");
    assert_eq!(invalid.fallback, Some(FallbackReason::InvalidFormat));
    assert_eq!(
        catalog.format("已读取 {0}", &["custom 用户路径"]).text,
        "Read custom 用户路径"
    );
    assert_eq!(catalog.lookup("状态").text, "状态");
    assert_eq!(
        catalog.lookup("状态").fallback,
        Some(FallbackReason::MissingTranslation)
    );
}

#[test]
fn host_language_tags_keep_legacy_aliases_and_unknown_language_choices() {
    let raw = "en-US|English|Translator";
    let english = LanguageSettings::from_legacy(raw).unwrap();
    assert_eq!(english.requested(), "en-US");
    assert_eq!(english.legacy_alias(), Some(raw));
    let unknown = LanguageSettings::from_legacy("fr-FR|Français|Auteur").unwrap();
    assert_eq!(unknown.requested(), "fr-FR");
    assert_eq!(
        LanguageSettings::from_legacy("").unwrap().requested(),
        "system"
    );
    assert_eq!(
        LanguageSettings::from_legacy("0").unwrap().requested(),
        "system"
    );
    assert!(LanguageSettings::from_legacy("en_US|broken").is_err());
    assert!(LanguageSettings::from_legacy("en-US\0|broken").is_err());
}

#[test]
fn confirmed_host_import_saves_one_language_for_the_next_start_and_keeps_original_bytes() {
    use traffic_monitor_rs::{
        host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
        user_data::UserData,
    };
    let fixture = Fixture::new();
    let source = fixture.0.join("host.ini");
    let bytes = b"[general]\nlanguage=en-US|English|Translator\n";
    fs::write(&source, bytes).unwrap();
    let data = UserData::open_at(fixture.0.join("user")).unwrap();
    let language = LanguageStore::new(data.root());
    let current = LanguageSession::start(&language, "zh-CN").unwrap();
    let host = HostSettingsStore::new(&data);
    host.commit(
        &HostSettingsImport::read(&source).unwrap(),
        ReimportPolicy::PreserveChanges,
    )
    .unwrap();
    let selected = language.load().unwrap();
    assert_eq!(selected.requested(), "en-US");
    assert_eq!(selected.legacy_alias(), Some("en-US|English|Translator"));
    assert_eq!(current.text("上传"), "上传");
    assert_eq!(
        LanguageSession::start(&language, "zh-CN")
            .unwrap()
            .text("上传"),
        "Upload"
    );
    assert!(
        host.retained().unwrap().unwrap().entries[0]
            .status
            .contains("下次启动")
    );
    assert_eq!(fs::read(source).unwrap(), bytes);
}

#[test]
fn native_language_choice_wins_until_the_user_explicitly_replaces_it_during_import() {
    use traffic_monitor_rs::{
        host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
        user_data::UserData,
    };
    let fixture = Fixture::new();
    let source = fixture.0.join("host.ini");
    fs::write(&source, b"[general]\nlanguage=en-US|English|Translator\n").unwrap();
    let data = UserData::open_at(fixture.0.join("user")).unwrap();
    let language = LanguageStore::new(data.root());
    let chosen = LanguageSettings::for_language("zh-CN").unwrap();
    language.save(&chosen).unwrap();
    let host = HostSettingsStore::new(&data);
    let import = HostSettingsImport::read(&source).unwrap();
    host.commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert_eq!(language.load().unwrap(), chosen);
    assert!(
        host.preview(&import, ReimportPolicy::PreserveChanges)
            .unwrap()
            .contains("统一语言（下次启动生效）：保留新版修改")
    );
    host.commit(&import, ReimportPolicy::ReplaceChanges)
        .unwrap();
    assert_eq!(language.load().unwrap().requested(), "en-US");
    language.save(&chosen).unwrap();
    host.commit(&import, ReimportPolicy::PreserveChanges)
        .unwrap();
    assert_eq!(language.load().unwrap(), chosen);
}

#[test]
fn retained_language_activates_without_reopening_the_source_and_preserves_native_choice() {
    use traffic_monitor_rs::{
        host_settings::{HostSettingsImport, HostSettingsStore, ReimportPolicy},
        user_data::UserData,
    };
    for native_choice in [false, true] {
        let fixture = Fixture::new();
        let source = fixture.0.join("host.ini");
        fs::write(&source, b"[general]\nlanguage=en-US|English|Translator\n").unwrap();
        let data = UserData::open_at(fixture.0.join("user")).unwrap();
        let host = HostSettingsStore::new(&data);
        host.commit(
            &HostSettingsImport::read(&source).unwrap(),
            ReimportPolicy::PreserveChanges,
        )
        .unwrap();
        let language = LanguageStore::new(data.root());
        fs::remove_file(language.path()).unwrap();
        let receipt_path = data.root().join("host-settings-import.json");
        let mut receipt: serde_json::Value =
            serde_json::from_slice(&fs::read(&receipt_path).unwrap()).unwrap();
        receipt.as_object_mut().unwrap().remove("language_baseline");
        fs::write(receipt_path, serde_json::to_vec(&receipt).unwrap()).unwrap();
        fs::remove_file(source).unwrap();
        if native_choice {
            language
                .save(&LanguageSettings::for_language("zh-CN").unwrap())
                .unwrap();
        }
        assert_eq!(host.promote_retained_language().unwrap(), !native_choice);
        assert_eq!(
            language.load().unwrap().requested(),
            if native_choice { "zh-CN" } else { "en-US" }
        );
        assert!(!host.promote_retained_language().unwrap());
    }
}

#[test]
#[allow(
    clippy::too_many_lines,
    reason = "isolated locale child verifies presentation and original data together"
)]
fn shared_monitor_content_uses_startup_language_in_isolated_processes() {
    use traffic_monitor_rs::{display_settings::DisplaySettings, localization};
    use traffic_monitor_rs::{
        process_actions::{Action, ActionOutcome, ActionRequest, ActionResult, ActionTarget},
        process_monitor::ProcessIdentity,
        process_signatures::SignatureResult,
    };
    let Ok(language) = std::env::var("TM_LANGUAGE_CONTENT_CHILD") else {
        for language in ["en-US", "zh-CN"] {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "shared_monitor_content_uses_startup_language_in_isolated_processes",
                    "--test-threads=1",
                ])
                .env("TM_LANGUAGE_CONTENT_CHILD", language)
                .output()
                .unwrap();
            assert!(
                output.status.success(),
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
        return;
    };
    let fixture = Fixture::new();
    let store = LanguageStore::new(&fixture.0);
    store
        .save(&LanguageSettings::for_language(&language).unwrap())
        .unwrap();
    localization::initialize(LanguageSession::start(&store, "zh-CN").unwrap()).unwrap();
    store
        .save(
            &LanguageSettings::for_language(if language == "en-US" {
                "zh-CN"
            } else {
                "en-US"
            })
            .unwrap(),
        )
        .unwrap();
    let content = DisplaySettings::default().content(None).text();
    // The parser knows whether a value was supplied; equal-to-default text remains user data.
    let skin_root = fixture.0.join("skin");
    fs::create_dir(&skin_root).unwrap();
    for name in ["background.bmp", "background_l.bmp"] {
        fs::copy(
            std::path::Path::new("tests/fixtures/skins/legacy03").join(name),
            skin_root.join(name),
        )
        .unwrap();
    }
    fs::write(
        skin_root.join("skin.ini"),
        "\u{feff}[skin]\ndown_string=下载: \n[layout]\n",
    )
    .unwrap();
    let skin = traffic_monitor_rs::skins::LegacySkin::read(&skin_root).unwrap();
    let expected = if language == "en-US" {
        "Upload: "
    } else {
        "上传: "
    };
    assert_eq!(skin.labels[0], expected);
    // The INI reader trims legacy values; localization must preserve that exact result.
    assert_eq!(skin.labels[1], "下载:");
    let content_model = DisplaySettings::default().content_for_items(None, &skin.monitor_items());
    let override_settings = traffic_monitor_rs::skins::SkinSettings {
        labels: Some([
            "上传: ".into(),
            "下载: ".into(),
            "CPU: ".into(),
            "内存: ".into(),
        ]),
        ..Default::default()
    };
    let text = skin.text(&content_model, &override_settings);
    assert_eq!(text[0].label, "上传: ");
    assert_eq!(
        localization::lookup("native {not-a-template}").text,
        "native {not-a-template}"
    );
    if language == "en-US" {
        assert!(content.starts_with("Upload Sampling"), "{content}");
        assert!(
            content.contains("Download Sampling") && content.contains("Memory Unavailable"),
            "{content}"
        );
        assert!(!content.contains("采样") && !content.contains("内存"));
        let signature = SignatureResult::Verified {
            publisher: "用户发布者".into(),
            microsoft: false,
            catalog: false,
        }
        .text();
        assert!(
            signature.starts_with("Third-party") && signature.contains("用户发布者"),
            "{signature}"
        );
        let outcome = ActionOutcome::Failed {
            operation: "RawOperation42".into(),
            windows_error: Some(5),
            message: "原生错误 {payload}".into(),
        };
        assert_eq!(outcome.result(), "denied");
        // Exercise the production early-return file-action path without opening Shell or a target.
        for path in [None, Some(std::path::PathBuf::from("relative.exe"))] {
            let outcome = traffic_monitor_rs::process_actions::perform(&ActionRequest {
                action: Action::Properties,
                target: ActionTarget {
                    identity: ProcessIdentity {
                        pid: 4242,
                        started_at_100ns: None,
                        name: "fixture.exe".into(),
                    },
                    path,
                    path_error: None,
                },
            });
            let ActionOutcome::PathUnavailable(reason) = outcome else {
                panic!("expected unavailable path")
            };
            assert!(
                !reason
                    .chars()
                    .any(|c| ('\u{3400}'..='\u{9fff}').contains(&c)),
                "untranslated application reason: {reason}"
            );
        }
        let result = ActionResult {
            request: ActionRequest {
                action: Action::Properties,
                target: ActionTarget {
                    identity: ProcessIdentity {
                        pid: 4242,
                        started_at_100ns: None,
                        name: "用户进程.exe".into(),
                    },
                    path: Some(std::path::PathBuf::from("C:/用户/程序.exe")),
                    path_error: None,
                },
            },
            outcome,
        }
        .text();
        assert!(
            result.contains("Properties")
                && result.contains("File:")
                && result.contains("RawOperation42")
                && result.contains("原生错误 {payload}")
                && result.contains("用户进程.exe")
                && result.contains("用户/程序.exe"),
            "{result}"
        );
        let source = fixture.0.join("display-source.ini");
        fs::write(
            &source,
            "\u{feff}[general]\nlanguage=en-US|English|翻译者\n[skin]\nup_string=上传: \n",
        )
        .unwrap();
        let imported =
            traffic_monitor_rs::host_settings::HostSettingsImport::read(&source).unwrap();
        let report = imported.report();
        assert!(
            report.starts_with("Source:") && report.contains("[skin] up_string = 上传:"),
            "{report}"
        );
        assert!(report.contains("Not applied:"), "{report}");
        assert!(fs::read_to_string(&source).unwrap().contains("翻译者"));
    } else {
        assert!(
            content.starts_with("上传 采样中") && content.contains("内存 不可用"),
            "{content}"
        );
    }
}
