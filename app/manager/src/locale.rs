use std::{cell::Cell, collections::HashMap, sync::LazyLock};

// Column zero doubles as the lookup key and Korean translation.
const LANGS: [&str; 5] = ["ko", "en", "ja", "zh-Hans", "zh-Hant"];
const CATALOG: &str = include_str!("../locales/ui.tsv");
static TEXT: LazyLock<HashMap<&str, [&str; LANGS.len()]>> = LazyLock::new(|| {
    CATALOG
        .lines()
        .map(|row| {
            let mut fields = row.split('\t');
            let translations = std::array::from_fn(|_| fields.next().expect("missing translation"));
            (translations[0], translations)
        })
        .collect()
});

thread_local! { static COLUMN: Cell<usize> = const { Cell::new(0) }; }

fn language(tag: &str) -> Option<&'static str> {
    let tag = tag.to_ascii_lowercase();
    let mut parts = tag.split(['-', '_']);
    match parts.next()? {
        "ko" => Some("ko"),
        "en" => Some("en"),
        "ja" => Some("ja"),
        "zh" => match parts.next() {
            Some("hant" | "tw" | "hk" | "mo") => Some("zh-Hant"),
            _ => Some("zh-Hans"),
        },
        _ => None,
    }
}

pub fn set(code: &str, preferred: &[String]) {
    let selected = if code == "system" {
        preferred.iter().find_map(|tag| language(tag))
    } else {
        language(code)
    }
    .unwrap_or("en");
    COLUMN.set(LANGS.iter().position(|&lang| lang == selected).unwrap());
}

pub fn current() -> &'static str {
    LANGS[COLUMN.get()]
}

pub fn tr(key: &str) -> String {
    TEXT.get(key)
        .map_or(key, |row| row[COLUMN.get()])
        .to_owned()
}

pub fn error(msg: &str) -> String {
    if current() == "ko" {
        return msg.to_owned();
    }
    if TEXT.contains_key(msg) {
        return tr(msg);
    }
    if let Some((prefix, cause)) = msg.split_once(": ")
        && TEXT.contains_key(prefix)
    {
        if matches!(
            prefix,
            "심볼릭 링크 확인 필요" | "직접 수정한 파일 확인 필요"
        ) {
            return format!("{}: {cause}", tr(prefix));
        }
        return format!("{}: {}", tr(prefix), error(cause));
    }
    if let Some(event) = msg.strip_suffix(" 설정 형식 오류") {
        return format!("{}: {event}", tr("설정 형식 오류"));
    }
    if let Some(rest) = msg.strip_prefix("시스템 오디오를 열지 못했습니다 (")
        && let Some((code, hint)) = rest.split_once("). ")
    {
        return format!(
            "{} ({code}). {}",
            tr("시스템 오디오를 열지 못했습니다"),
            tr(hint)
        );
    }
    msg.to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_selection() {
        assert_eq!(current(), "ko");
        for (tag, expected) in [
            ("ko-KR", "ko"),
            ("ja_JP", "ja"),
            ("en-GB", "en"),
            ("zh-Hans-TW", "zh-Hans"),
            ("zh-Hant-CN", "zh-Hant"),
            ("zh-TW", "zh-Hant"),
            ("zh_HK", "zh-Hant"),
            ("zh-CN", "zh-Hans"),
        ] {
            set("system", &["fr".into(), tag.into(), "en".into()]);
            assert_eq!(current(), expected);
        }
        set("system", &["de".into()]);
        assert_eq!(current(), "en");
        set("ja", &["ko".into()]);
        assert_eq!(tr("밝기"), "明るさ");
        assert_eq!(std::thread::spawn(current).join().unwrap(), "ko");
        assert_eq!(tr("unknown"), "unknown");
    }

    #[test]
    fn errors_keep_details() {
        set("en", &[]);
        assert_eq!(
            error("목록 읽기 실패: 기기 목록 형식 오류"),
            "Could not read device list: Invalid device list format"
        );
        assert_eq!(
            error("심볼릭 링크 확인 필요: /tmp/한글: file"),
            "Check symbolic link: /tmp/한글: file"
        );
        assert_eq!(
            error("Stop 설정 형식 오류"),
            "Invalid settings format: Stop"
        );
        assert_eq!(error("OSStatus: -1"), "OSStatus: -1");
        let audio = error(
            "시스템 오디오를 열지 못했습니다 (-50). 시스템 설정 → 개인정보 보호 및 보안 → 화면 및 시스템 오디오 녹음에서 DeskCat을 허용하세요.",
        );
        assert!(audio.starts_with("Could not access system audio (-50). Allow DeskCat"));
    }

    #[test]
    fn catalog_is_complete() {
        let mut keys = std::collections::HashSet::new();
        for row in CATALOG.lines() {
            let fields: Vec<_> = row.split('\t').collect();
            assert_eq!(fields.len(), LANGS.len(), "{row}");
            assert!(keys.insert(fields[0]), "duplicate: {row}");
            for (lang, field) in LANGS.iter().zip(fields) {
                set(lang, &[]);
                assert!(!field.is_empty() && field.trim() == field, "{row}");
                assert_eq!(tr(row.split_once('\t').unwrap().0), field);
            }
        }
    }
}
