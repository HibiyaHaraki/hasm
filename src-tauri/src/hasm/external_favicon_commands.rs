use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::{
    header::{ACCEPT, CONTENT_LENGTH, CONTENT_TYPE, LOCATION},
    redirect::Policy,
    Client, Response,
};
use std::{
    net::{IpAddr, SocketAddr},
    time::Duration,
};
use tauri::Url;

const MAX_HTML_BYTES: usize = 512 * 1024;
const MAX_ICON_BYTES: usize = 128 * 1024;
const MAX_REDIRECTS: usize = 3;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(4);
const DNS_TIMEOUT: Duration = Duration::from_secs(2);

struct DownloadedResponse {
    url: Url,
    content_type: String,
    body: Vec<u8>,
}

/// [REQ-04-RULE-012] Fetches a ticket page and its declared favicon over HTTP(S),
/// returning a bounded data URI or `None` so the frontend can show its local icon.
#[tauri::command]
pub async fn get_external_favicon(url: String) -> Result<Option<String>, String> {
    if url.chars().any(char::is_whitespace) {
        return Err("ERR_EXTERNAL_FAVICON_URL_INVALID".to_string());
    }
    let mut page_url =
        Url::parse(&url).map_err(|_| "ERR_EXTERNAL_FAVICON_URL_INVALID".to_string())?;
    validate_external_url(&page_url)?;
    page_url.set_fragment(None);
    log::debug!("[SEQ-MD-04][FAVICON] resolving external page icon");
    let result = fetch_page_favicon(&page_url).await;
    if result.as_ref().is_ok_and(Option::is_none) {
        log::debug!("[SEQ-MD-04][FAVICON] no usable external page icon; using local fallback");
    }
    result
}

async fn fetch_page_favicon(page_url: &Url) -> Result<Option<String>, String> {
    let Some(page) = fetch_limited(page_url.clone(), MAX_HTML_BYTES, true).await? else {
        return Ok(None);
    };
    let html = String::from_utf8_lossy(&page.body);
    let declared_icon = find_declared_icon(&page.url, &html);
    let default_icon = page.url.join("/favicon.ico").ok();

    for icon_url in [declared_icon, default_icon].into_iter().flatten() {
        if icon_url == page.url {
            continue;
        }
        let Some(icon) = fetch_limited(icon_url, MAX_ICON_BYTES, false).await? else {
            continue;
        };
        if icon.body.is_empty() {
            continue;
        }
        let Some(media_type) = supported_image_type(&icon.content_type) else {
            continue;
        };
        return Ok(Some(format!(
            "data:{media_type};base64,{}",
            STANDARD.encode(icon.body)
        )));
    }
    Ok(None)
}

async fn fetch_limited(
    requested_url: Url,
    max_bytes: usize,
    expect_html: bool,
) -> Result<Option<DownloadedResponse>, String> {
    let mut current_url = requested_url;
    for redirect_count in 0..=MAX_REDIRECTS {
        let client = match client_for(&current_url).await? {
            Some(client) => client,
            None => return Ok(None),
        };
        let accept = if expect_html {
            "text/html, application/xhtml+xml"
        } else {
            "image/*"
        };
        let response = match client
            .get(current_url.clone())
            .header(ACCEPT, accept)
            .send()
            .await
        {
            Ok(response) => response,
            Err(_) => return Ok(None),
        };
        if response.status().is_redirection() {
            if redirect_count == MAX_REDIRECTS {
                return Ok(None);
            }
            let Some(next_url) = redirect_target(&current_url, &response)? else {
                return Ok(None);
            };
            current_url = next_url;
            continue;
        }
        if !response.status().is_success() {
            return Ok(None);
        }
        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
            .split(';')
            .next()
            .unwrap_or_default()
            .trim()
            .to_ascii_lowercase();
        if (expect_html && !matches!(content_type.as_str(), "text/html" | "application/xhtml+xml"))
            || (!expect_html && supported_image_type(&content_type).is_none())
        {
            return Ok(None);
        }
        if response
            .headers()
            .get(CONTENT_LENGTH)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.parse::<usize>().ok())
            .is_some_and(|length| length > max_bytes)
        {
            return Ok(None);
        }
        let Some(body) = read_limited_body(response, max_bytes).await else {
            return Ok(None);
        };
        return Ok(Some(DownloadedResponse {
            url: current_url,
            content_type,
            body,
        }));
    }
    Ok(None)
}

async fn read_limited_body(mut response: Response, max_bytes: usize) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let chunk = match response.chunk().await {
            Ok(Some(chunk)) => chunk,
            Ok(None) => return Some(body),
            Err(_) => return None,
        };
        if body.len().saturating_add(chunk.len()) > max_bytes {
            return None;
        }
        body.extend_from_slice(&chunk);
    }
}

async fn client_for(url: &Url) -> Result<Option<Client>, String> {
    let host = url
        .host_str()
        .ok_or_else(|| "ERR_EXTERNAL_FAVICON_URL_INVALID".to_string())?
        .to_string();
    let port = url
        .port_or_known_default()
        .ok_or_else(|| "ERR_EXTERNAL_FAVICON_URL_INVALID".to_string())?;
    let literal_ip = host.trim_matches(['[', ']']).parse::<IpAddr>().ok();
    let addresses = if let Some(ip) = literal_ip {
        vec![SocketAddr::new(ip, port)]
    } else {
        let lookup =
            tokio::time::timeout(DNS_TIMEOUT, tokio::net::lookup_host((host.as_str(), port)))
                .await
                .map_err(|_| "ERR_EXTERNAL_FAVICON_DNS_TIMEOUT".to_string())?
                .map_err(|_| "ERR_EXTERNAL_FAVICON_DNS_FAILED".to_string())?;
        lookup.collect::<Vec<_>>()
    };
    if addresses.is_empty() {
        return Ok(None);
    }
    if addresses.iter().any(|address| !is_public_ip(address.ip())) {
        return Err("ERR_EXTERNAL_FAVICON_HOST_NOT_ALLOWED".to_string());
    }

    let mut builder = Client::builder()
        .redirect(Policy::none())
        .connect_timeout(DNS_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .no_proxy();
    if literal_ip.is_none() {
        builder = builder.resolve_to_addrs(&host, &addresses);
    }
    builder
        .build()
        .map(Some)
        .map_err(|_| "ERR_EXTERNAL_FAVICON_CLIENT_FAILED".to_string())
}

fn redirect_target(current_url: &Url, response: &Response) -> Result<Option<Url>, String> {
    let Some(location) = response
        .headers()
        .get(LOCATION)
        .and_then(|value| value.to_str().ok())
    else {
        return Ok(None);
    };
    let Ok(next_url) = current_url.join(location) else {
        return Ok(None);
    };
    if validate_external_url(&next_url).is_err() || next_url.origin() != current_url.origin() {
        return Ok(None);
    }
    Ok(Some(next_url))
}

fn validate_external_url(url: &Url) -> Result<(), String> {
    if !matches!(url.scheme(), "http" | "https")
        || url.host_str().is_none()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.as_str().chars().any(char::is_whitespace)
    {
        return Err("ERR_EXTERNAL_FAVICON_URL_INVALID".to_string());
    }
    Ok(())
}

fn is_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(address) => {
            let [first, second, third, fourth] = address.octets();
            !(address.is_private()
                || address.is_loopback()
                || address.is_link_local()
                || address.is_unspecified()
                || address.is_broadcast()
                || first == 0
                || first >= 224
                || (first == 100 && (64..=127).contains(&second))
                || (first == 192 && second == 0 && (third == 0 || third == 2))
                || (first == 192 && second == 88 && third == 99)
                || (first == 168 && second == 63 && third == 129 && fourth == 16)
                || (first == 198
                    && (second == 18 || second == 19 || (second == 51 && third == 100)))
                || (first == 203 && second == 0 && third == 113))
        }
        IpAddr::V6(address) => {
            if let Some(mapped) = address.to_ipv4_mapped() {
                return is_public_ip(IpAddr::V4(mapped));
            }
            let segments = address.segments();
            (segments[0] & 0xe000) == 0x2000
                && !(segments[0] == 0x2001 && segments[1] <= 0x01ff)
                && !(segments[0] == 0x2001 && (segments[1] == 0x0003 || segments[1] == 0x0020))
                && !(segments[0] == 0x2001 && segments[1] == 0x0db8)
                && segments[0] != 0x2002
        }
    }
}

fn find_declared_icon(page_url: &Url, html: &str) -> Option<Url> {
    let lowered = html.to_ascii_lowercase();
    let head_tag = lowered.find("<head")?;
    let head_start = head_tag + lowered[head_tag..].find('>')? + 1;
    let head_end = head_start + lowered[head_start..].find("</head>")?;
    let head = &html[head_start..head_end];
    let lowered_head = &lowered[head_start..head_end];
    let mut offset = 0;
    while let Some(relative_start) = lowered_head[offset..].find("<link") {
        let start = offset + relative_start;
        let after_name = start + "<link".len();
        if lowered_head
            .as_bytes()
            .get(after_name)
            .is_some_and(|byte| !byte.is_ascii_whitespace() && !matches!(byte, b'/' | b'>'))
        {
            offset = after_name;
            continue;
        }
        let Some(relative_end) = find_tag_end(head.as_bytes(), start) else {
            return None;
        };
        let tag_end = relative_end + 1;
        let (rel, href) = parse_link_attributes(&head[start..tag_end]);
        if rel
            .split_ascii_whitespace()
            .any(|token| token.eq_ignore_ascii_case("icon"))
        {
            let href = href
                .trim()
                .replace("&amp;", "&")
                .replace("&#38;", "&")
                .replace("&#x26;", "&");
            if let Ok(mut icon_url) = page_url.join(&href) {
                icon_url.set_fragment(None);
                if validate_external_url(&icon_url).is_ok()
                    && icon_url.origin() == page_url.origin()
                {
                    return Some(icon_url);
                }
            }
        }
        offset = tag_end;
    }
    None
}

fn find_tag_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut quote = None;
    for (index, byte) in bytes.iter().enumerate().skip(start) {
        match (quote, *byte) {
            (Some(current), value) if current == value => quote = None,
            (None, b'\'' | b'"') => quote = Some(*byte),
            (None, b'>') => return Some(index),
            _ => {}
        }
    }
    None
}

fn parse_link_attributes(tag: &str) -> (String, String) {
    let bytes = tag.as_bytes();
    let mut offset = "<link".len();
    let mut rel = String::new();
    let mut href = String::new();
    while offset < bytes.len() {
        while bytes.get(offset).is_some_and(u8::is_ascii_whitespace)
            || bytes.get(offset) == Some(&b'/')
        {
            offset += 1;
        }
        let name_start = offset;
        while bytes
            .get(offset)
            .is_some_and(|byte| !byte.is_ascii_whitespace() && !matches!(byte, b'=' | b'/' | b'>'))
        {
            offset += 1;
        }
        if name_start == offset {
            break;
        }
        let name = tag[name_start..offset].to_ascii_lowercase();
        while bytes.get(offset).is_some_and(u8::is_ascii_whitespace) {
            offset += 1;
        }
        if bytes.get(offset) != Some(&b'=') {
            continue;
        }
        offset += 1;
        while bytes.get(offset).is_some_and(u8::is_ascii_whitespace) {
            offset += 1;
        }
        let value = match bytes.get(offset) {
            Some(b'\'' | b'"') => {
                let quote = bytes[offset];
                offset += 1;
                let value_start = offset;
                while bytes.get(offset).is_some_and(|byte| *byte != quote) {
                    offset += 1;
                }
                let value = tag[value_start..offset].to_string();
                offset = offset.saturating_add(1);
                value
            }
            Some(_) => {
                let value_start = offset;
                while bytes
                    .get(offset)
                    .is_some_and(|byte| !byte.is_ascii_whitespace() && *byte != b'>')
                {
                    offset += 1;
                }
                tag[value_start..offset].to_string()
            }
            None => String::new(),
        };
        match name.as_str() {
            "rel" => rel = value,
            "href" => href = value,
            _ => {}
        }
    }
    (rel, href)
}

fn supported_image_type(content_type: &str) -> Option<&'static str> {
    match content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase()
        .as_str()
    {
        "image/png" => Some("image/png"),
        "image/jpeg" => Some("image/jpeg"),
        "image/gif" => Some("image/gif"),
        "image/webp" => Some("image/webp"),
        "image/svg+xml" => Some("image/svg+xml"),
        "image/x-icon" => Some("image/x-icon"),
        "image/vnd.microsoft.icon" => Some("image/vnd.microsoft.icon"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{find_declared_icon, is_public_ip};
    use std::net::IpAddr;
    use tauri::Url;

    // TC-04-RUST-FAVICON-001
    #[test]
    fn resolves_relative_icon_links_from_the_page_head() {
        let page = Url::parse("https://example.org/articles/story?ref=one").unwrap();
        let html = r#"<html><head><link rel="stylesheet" href="/site.css"><link href="/icons/site.png?v=2&amp;size=32" rel="shortcut icon"></head><body></body></html>"#;
        let icon = find_declared_icon(&page, html).unwrap();
        assert_eq!(
            icon.as_str(),
            "https://example.org/icons/site.png?v=2&size=32"
        );
    }

    // TC-04-RUST-FAVICON-002
    #[test]
    fn ignores_cross_origin_and_non_http_icon_links() {
        let page = Url::parse("https://example.org/article").unwrap();
        let html = r#"<head><link rel="icon" href="https://icons.example.net/icon.png"><link rel="icon" href="data:image/png;base64,abc"></head>"#;
        assert!(find_declared_icon(&page, html).is_none());
    }

    // TC-04-RUST-FAVICON-003
    #[test]
    fn blocks_non_public_address_ranges() {
        for value in [
            "127.0.0.1",
            "10.1.2.3",
            "172.20.1.1",
            "192.168.1.1",
            "169.254.1.1",
            "100.64.0.1",
            "224.0.0.1",
            "192.0.2.1",
            "198.51.100.1",
            "168.63.129.16",
            "::1",
            "2001:20::1",
            "fc00::1",
            "fe80::1",
            "2001:db8::1",
            "2002::1",
        ] {
            assert!(
                !is_public_ip(value.parse::<IpAddr>().unwrap()),
                "unexpectedly allowed {value}"
            );
        }
        for value in ["8.8.8.8", "2606:4700:4700::1111"] {
            assert!(
                is_public_ip(value.parse::<IpAddr>().unwrap()),
                "unexpectedly blocked {value}"
            );
        }
    }
}
