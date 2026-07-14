/// Stable marker used in logs in place of secret material.
pub const REDACTED: &str = "[REDACTED]";

/// Removes known secret forms from text before it is handed to a log sink.
///
/// This type deliberately accepts only an already formatted log message. Callers
/// must log request metadata rather than request or response bodies.
#[derive(Clone, Copy, Debug, Default)]
pub struct SecretRedactor;

impl SecretRedactor {
    pub const fn new() -> Self {
        Self
    }

    pub fn redact(&self, message: &str) -> String {
        let mut redacted = message.to_owned();

        // These fields contain URLs whose path can itself be a credential, so
        // replacing only their query string is insufficient.
        for name in [
            "subscription_url",
            "subscription-url",
            "subscriptionUrl",
            "subscribe_url",
            "subscribe-url",
            "subscribeUrl",
        ] {
            redacted = redact_named_value(&redacted, name, ValueEnd::Url);
        }

        // Header values can contain whitespace and are safest to replace as a
        // whole. Quoted structured values still retain their closing quote.
        for name in [
            "authorization",
            "proxy-authorization",
            "cookie",
            "set-cookie",
        ] {
            redacted = redact_named_value(&redacted, name, ValueEnd::Line);
        }

        for name in [
            "api_key",
            "api-key",
            "apiKey",
            "access_token",
            "access-token",
            "accessToken",
            "refresh_token",
            "refresh-token",
            "refreshToken",
            "id_token",
            "id-token",
            "idToken",
            "token",
            "auth",
            "key",
            "secret",
            "password",
            "passwd",
            "uuid",
        ] {
            redacted = redact_named_value(&redacted, name, ValueEnd::Field);
        }

        redacted = redact_bearer_tokens(&redacted);
        redact_url_userinfo(&redacted)
    }
}

#[derive(Clone, Copy)]
enum ValueEnd {
    Field,
    Line,
    Url,
}

fn redact_named_value(input: &str, name: &str, mode: ValueEnd) -> String {
    let bytes = input.as_bytes();
    let mut output = String::with_capacity(input.len());
    let mut cursor = 0;
    let mut search = 0;

    while let Some(relative) = find_ascii_case_insensitive(&bytes[search..], name.as_bytes()) {
        let start = search + relative;
        let name_end = start + name.len();

        if !is_name_boundary(bytes, start, name_end) {
            search = name_end;
            continue;
        }

        let mut separator = name_end;
        if bytes
            .get(separator)
            .is_some_and(|byte| *byte == b'\'' || *byte == b'"')
        {
            separator += 1;
        }
        while bytes.get(separator).is_some_and(u8::is_ascii_whitespace) {
            separator += 1;
        }
        if !bytes
            .get(separator)
            .is_some_and(|byte| *byte == b':' || *byte == b'=')
        {
            search = name_end;
            continue;
        }

        let raw_value_start = separator + 1;
        let mut value_start = raw_value_start;
        while bytes.get(value_start).is_some_and(u8::is_ascii_whitespace) {
            value_start += 1;
        }
        if value_start > raw_value_start {
            let next_field_end = bytes[value_start..]
                .iter()
                .position(u8::is_ascii_whitespace)
                .map_or(bytes.len(), |offset| value_start + offset);
            if bytes[value_start..next_field_end].contains(&b'=') {
                search = value_start;
                continue;
            }
        }

        let quote = bytes
            .get(value_start)
            .copied()
            .filter(|byte| *byte == b'\'' || *byte == b'"');
        if quote.is_some() {
            value_start += 1;
        }

        let value_end = find_value_end(bytes, value_start, quote, mode);
        if value_start == value_end {
            search = value_end.max(name_end);
            continue;
        }

        output.push_str(&input[cursor..value_start]);
        output.push_str(REDACTED);
        cursor = value_end;
        search = value_end;
    }

    output.push_str(&input[cursor..]);
    output
}

fn find_value_end(bytes: &[u8], start: usize, quote: Option<u8>, mode: ValueEnd) -> usize {
    if let Some(quote) = quote {
        return bytes[start..]
            .iter()
            .position(|byte| *byte == quote)
            .map_or(bytes.len(), |offset| start + offset);
    }

    bytes[start..]
        .iter()
        .position(|byte| match mode {
            ValueEnd::Field => {
                byte.is_ascii_whitespace()
                    || matches!(
                        *byte,
                        b'&' | b',' | b';' | b'}' | b']' | b'\'' | b'"' | b'#'
                    )
            }
            ValueEnd::Line => matches!(*byte, b'\r' | b'\n'),
            ValueEnd::Url => {
                byte.is_ascii_whitespace()
                    || matches!(*byte, b',' | b';' | b'}' | b']' | b'\'' | b'"')
            }
        })
        .map_or(bytes.len(), |offset| start + offset)
}

fn redact_bearer_tokens(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut output = String::with_capacity(input.len());
    let mut cursor = 0;
    let mut search = 0;
    const BEARER: &[u8] = b"bearer";

    while let Some(relative) = find_ascii_case_insensitive(&bytes[search..], BEARER) {
        let start = search + relative;
        let word_end = start + BEARER.len();
        let valid_start = start == 0 || !is_name_byte(bytes[start - 1]);
        let Some(next) = bytes.get(word_end) else {
            break;
        };
        if !valid_start || !next.is_ascii_whitespace() {
            search = word_end;
            continue;
        }

        let mut value_start = word_end;
        while bytes.get(value_start).is_some_and(u8::is_ascii_whitespace) {
            value_start += 1;
        }
        let value_end = bytes[value_start..]
            .iter()
            .position(|byte| {
                byte.is_ascii_whitespace()
                    || matches!(*byte, b',' | b';' | b'}' | b']' | b'\'' | b'"')
            })
            .map_or(bytes.len(), |offset| value_start + offset);

        if value_start == value_end {
            search = word_end;
            continue;
        }

        output.push_str(&input[cursor..value_start]);
        output.push_str(REDACTED);
        cursor = value_end;
        search = value_end;
    }

    output.push_str(&input[cursor..]);
    output
}

fn redact_url_userinfo(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut output = String::with_capacity(input.len());
    let mut cursor = 0;
    let mut search = 0;

    while let Some(relative) = bytes[search..].windows(3).position(|part| part == b"://") {
        let authority_start = search + relative + 3;
        let authority_end = bytes[authority_start..]
            .iter()
            .position(|byte| byte.is_ascii_whitespace() || matches!(*byte, b'/' | b'?' | b'#'))
            .map_or(bytes.len(), |offset| authority_start + offset);

        let Some(at_offset) = bytes[authority_start..authority_end]
            .iter()
            .rposition(|byte| *byte == b'@')
        else {
            search = authority_end.max(authority_start + 1);
            continue;
        };
        let at = authority_start + at_offset;

        output.push_str(&input[cursor..authority_start]);
        output.push_str(REDACTED);
        cursor = at;
        search = authority_end;
    }

    output.push_str(&input[cursor..]);
    output
}

fn find_ascii_case_insensitive(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window.eq_ignore_ascii_case(needle))
}

fn is_name_boundary(bytes: &[u8], start: usize, end: usize) -> bool {
    let valid_start = start == 0 || !is_name_byte(bytes[start - 1]);
    let valid_end = end == bytes.len() || !is_name_byte(bytes[end]);
    valid_start && valid_end
}

fn is_name_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')
}

#[cfg(test)]
mod tests {
    use super::{SecretRedactor, REDACTED};

    fn redact(input: &str) -> String {
        SecretRedactor::new().redact(input)
    }

    #[test]
    fn redacts_authorization_and_cookie_headers_case_insensitively() {
        let input = "Authorization: Bearer top-secret\nCOOKIE=session=abc; csrf=def\nstatus=200";

        assert_eq!(
            redact(input),
            format!("Authorization: {REDACTED}\nCOOKIE={REDACTED}\nstatus=200")
        );
    }

    #[test]
    fn redacts_bearer_tokens_outside_headers() {
        assert_eq!(
            redact("upstream rejected Bearer eyJhbGciOiJIUzI1NiJ9.abc signature"),
            format!("upstream rejected Bearer {REDACTED} signature")
        );
        assert_eq!(redact("bearerish value"), "bearerish value");
    }

    #[test]
    fn redacts_structured_secret_fields_without_hiding_safe_fields() {
        let input = r#"{"api_key":"sk-live","accessToken":"access","refresh_token":"refresh","id-token":"id","provider":"openai"}"#;
        let expected = format!(
            r#"{{"api_key":"{0}","accessToken":"{0}","refresh_token":"{0}","id-token":"{0}","provider":"openai"}}"#,
            REDACTED
        );

        assert_eq!(redact(input), expected);
    }

    #[test]
    fn redacts_form_and_subscription_query_parameters() {
        let input = "https://example.com/subscribe?token=secret&api_key=another&name=home";

        assert_eq!(
            redact(input),
            format!(
                "https://example.com/subscribe?token={0}&api_key={0}&name=home",
                REDACTED
            )
        );
    }

    #[test]
    fn redacts_entire_labeled_subscription_url_including_sensitive_path() {
        let input =
            "subscription_url=https://example.com/link/private-uuid?client=mihomo status=ready";

        assert_eq!(
            redact(input),
            format!("subscription_url={REDACTED} status=ready")
        );
    }

    #[test]
    fn redacts_url_userinfo_and_preserves_the_destination() {
        assert_eq!(
            redact("proxy=https://alice:password@example.com:8443/path?q=safe"),
            format!("proxy=https://{REDACTED}@example.com:8443/path?q=safe")
        );
    }

    #[test]
    fn does_not_change_safe_text_or_empty_values() {
        let input = "request method=GET url=https://example.com/health api_key= status=200";

        assert_eq!(redact(input), input);
    }

    #[test]
    fn handles_non_ascii_context_without_corrupting_utf8() {
        assert_eq!(
            redact("订阅 token=机密 内容"),
            format!("订阅 token={REDACTED} 内容")
        );
    }
}
