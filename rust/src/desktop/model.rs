//! Desktop imports are untrusted. Never follow a random QR code or pasted URL.
use crate::common::{BASE_SURVEY_URL, rcn_search_regex};
use crate::qr::decode_qr_from_bytes;
use crate::solver::SurveyResult;
use std::{fs, path::Path};
use url::Url;

pub const INVALID: &str = "请输入滨寿司问卷链接或以 RCN 开头的小票编号。";

pub fn survey_url(raw: &str) -> Option<String> {
    let raw = raw.trim();
    // A scanner may put a label before its URL. Validate the actual parsed
    // host even when the source also contains a receipt number.
    let raw = crate::common::survey_url_regex()
        .find(raw)
        .map_or(raw, |m| m.as_str());
    if let Ok(mut url) = Url::parse(raw) {
        if matches!(url.scheme(), "https" | "http")
            && url.host_str() == Some("cn-hamasushi.csfeedback.net")
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url.path().starts_with("/sv/")
            && url.path().len() > 4
        {
            url.set_scheme("https").ok()?;
            url.set_fragment(None);
            return Some(url.into());
        }
        return None;
    }
    let code = rcn_search_regex().find(raw)?.as_str();
    (code == raw && code.is_ascii())
        .then(|| format!("{BASE_SURVEY_URL}/{}", code.to_ascii_uppercase()))
}

pub fn photo(path: &Path) -> Result<String, String> {
    let meta = fs::metadata(path).map_err(|_| "无法打开照片，请检查文件路径和读取权限。")?;
    if !meta.is_file() || meta.len() > 50 * 1024 * 1024 {
        return Err("请选择一张不超过 50 MB 的小票照片。".into());
    }
    decode(&fs::read(path).map_err(|_| "读取图片失败，请重新选择照片。")?)
}

pub fn decode(bytes: &[u8]) -> Result<String, String> {
    let candidates =
        decode_qr_from_bytes(bytes).map_err(|_| "无法读取图片，请尝试 JPG、PNG 或 WebP 格式。")?;
    candidates
        .iter()
        .find_map(|s| survey_url(s))
        .ok_or_else(|| {
            if candidates.is_empty() {
                "没找到二维码，请拍清小票底部的完整二维码。"
            } else {
                "二维码与滨寿司问卷不匹配，请检查小票。"
            }
            .into()
        })
}

pub fn result_message(result: &SurveyResult) -> &'static str {
    match result.status.as_str() {
        "already_used_or_invalid" => "这张小票已使用、已过期或编号无效。",
        "captcha_blocked" => "问卷需要人机验证，请用手机扫码手动完成。",
        "completed" => "问卷已结束，但页面中没有找到验证码。",
        "validation_stuck" => "问卷未通过校验，请用手机扫码检查答题内容。",
        "max_pages_exceeded" => "问卷页数超出预期，已停止自动填答。",
        _ => "问卷未返回验证码，请用手机扫码检查问卷状态。",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: &str = "RCN0512142801118888654321";

    #[test]
    fn accepts_receipts_and_official_survey_links_only() {
        let url = format!("{BASE_SURVEY_URL}/{ID}");
        assert_eq!(
            survey_url(&format!("  {}\n", ID.to_lowercase())),
            Some(url.clone())
        );
        assert_eq!(survey_url(&url.replace("https:", "http:")), Some(url));
        let link = format!("{BASE_SURVEY_URL}/{ID}?src=qr");
        assert_eq!(survey_url(&format!("扫码结果：{link} 请打开")), Some(link));
        for invalid in [
            "RCN123",
            "invalid",
            "https://example.com/RCN0512142801118888654321",
            "https://cn-hamasushi.csfeedback.net.example.org/sv/zh/123",
            "https://cn-hamasushi.csfeedback.net/admin",
            "file:///receipt.jpg",
        ] {
            assert_eq!(survey_url(invalid), None);
        }
    }

    #[test]
    fn decodes_a_synthetic_receipt_without_network() {
        let qr = qrcode::QrCode::new(ID)
            .unwrap()
            .render::<image::Luma<u8>>()
            .build();
        let mut bytes = std::io::Cursor::new(Vec::new());
        qr.write_to(&mut bytes, image::ImageFormat::Png).unwrap();
        assert_eq!(
            decode(bytes.get_ref()).unwrap(),
            format!("{BASE_SURVEY_URL}/{ID}")
        );
        assert!(decode(b"invalid image").is_err());
    }
}
