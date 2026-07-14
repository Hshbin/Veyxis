use std::fmt::Write;

const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 8317;
const DEFAULT_AUTH_DIR: &str = "~/.cli-proxy-api";
const PANEL_REPOSITORY: &str = "https://github.com/router-for-me/Cli-Proxy-API-Management-Center";

/// A safe CLIProxyAPI configuration. Network-sensitive fields are private so
/// callers cannot accidentally enable remote access or a default proxy.
#[derive(Clone, PartialEq, Eq)]
pub struct CliProxyConfig {
    api_key: String,
    management_secret: String,
}

impl std::fmt::Debug for CliProxyConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CliProxyConfig")
            .field("api_key", &"<redacted>")
            .field("management_secret", &"<redacted>")
            .finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConfigError {
    EmptyApiKey,
    EmptyManagementSecret,
    LineBreakInSecret,
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::EmptyApiKey => "the local API key must not be empty",
            Self::EmptyManagementSecret => "the management secret must not be empty",
            Self::LineBreakInSecret => "secrets must not contain line breaks",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for ConfigError {}

impl CliProxyConfig {
    pub fn new(
        api_key: impl Into<String>,
        management_secret: impl Into<String>,
    ) -> Result<Self, ConfigError> {
        let api_key = api_key.into();
        let management_secret = management_secret.into();

        if api_key.is_empty() {
            return Err(ConfigError::EmptyApiKey);
        }
        if management_secret.is_empty() {
            return Err(ConfigError::EmptyManagementSecret);
        }
        if contains_line_break(&api_key) || contains_line_break(&management_secret) {
            return Err(ConfigError::LineBreakInSecret);
        }

        Ok(Self {
            api_key,
            management_secret,
        })
    }

    pub const fn host(&self) -> &'static str {
        DEFAULT_HOST
    }

    pub const fn port(&self) -> u16 {
        DEFAULT_PORT
    }

    pub fn api_key(&self) -> &str {
        &self.api_key
    }

    pub fn management_secret(&self) -> &str {
        &self.management_secret
    }

    /// Produces the complete initial configuration without a `proxy-url`.
    pub fn to_yaml(&self) -> String {
        let mut yaml = String::with_capacity(512);
        writeln!(yaml, "host: {}", yaml_string(DEFAULT_HOST)).unwrap();
        writeln!(yaml, "port: {DEFAULT_PORT}").unwrap();
        writeln!(yaml).unwrap();
        writeln!(yaml, "auth-dir: {}", yaml_string(DEFAULT_AUTH_DIR)).unwrap();
        writeln!(yaml).unwrap();
        writeln!(yaml, "api-keys:").unwrap();
        writeln!(yaml, "  - {}", yaml_string(&self.api_key)).unwrap();
        writeln!(yaml).unwrap();
        writeln!(yaml, "remote-management:").unwrap();
        writeln!(yaml, "  allow-remote: false").unwrap();
        writeln!(
            yaml,
            "  secret-key: {}",
            yaml_string(&self.management_secret)
        )
        .unwrap();
        writeln!(yaml, "  disable-control-panel: false").unwrap();
        writeln!(yaml, "  disable-auto-update-panel: true").unwrap();
        writeln!(
            yaml,
            "  panel-github-repository: {}",
            yaml_string(PANEL_REPOSITORY)
        )
        .unwrap();
        writeln!(yaml).unwrap();
        writeln!(yaml, "debug: false").unwrap();
        writeln!(yaml, "logging-to-file: true").unwrap();
        writeln!(yaml).unwrap();
        writeln!(yaml, "request-retry: 3").unwrap();
        writeln!(yaml, "max-retry-interval: 30").unwrap();
        yaml
    }
}

fn contains_line_break(value: &str) -> bool {
    value.contains('\r') || value.contains('\n')
}

fn yaml_string(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len() + 2);
    escaped.push('"');
    for character in value.chars() {
        match character {
            '"' => escaped.push_str("\\\""),
            '\\' => escaped.push_str("\\\\"),
            '\t' => escaped.push_str("\\t"),
            character if character.is_control() => {
                write!(escaped, "\\u{:04X}", character as u32).unwrap();
            }
            character => escaped.push(character),
        }
    }
    escaped.push('"');
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_documented_safe_defaults_without_proxy() {
        let config = CliProxyConfig::new("local-key", "management-secret").unwrap();
        let yaml = config.to_yaml();

        assert!(yaml.contains("host: \"127.0.0.1\""));
        assert!(yaml.contains("port: 8317"));
        assert!(yaml.contains("allow-remote: false"));
        assert!(yaml.contains("disable-auto-update-panel: true"));
        assert!(yaml.contains("debug: false"));
        assert!(yaml.contains("logging-to-file: true"));
        assert!(!yaml.contains("proxy-url"));
    }

    #[test]
    fn quotes_yaml_significant_secret_characters() {
        let config = CliProxyConfig::new("key: #1 \\", "secret: #2").unwrap();
        let yaml = config.to_yaml();

        assert!(yaml.contains("  - \"key: #1 \\\\\""));
        assert!(yaml.contains("  secret-key: \"secret: #2\""));
    }

    #[test]
    fn rejects_missing_or_multiline_secrets() {
        assert_eq!(
            CliProxyConfig::new("", "secret").err(),
            Some(ConfigError::EmptyApiKey)
        );
        assert_eq!(
            CliProxyConfig::new("key", "").err(),
            Some(ConfigError::EmptyManagementSecret)
        );
        assert_eq!(
            CliProxyConfig::new("key\nleak", "secret").err(),
            Some(ConfigError::LineBreakInSecret)
        );
    }

    #[test]
    fn debug_output_redacts_secrets() {
        let config = CliProxyConfig::new("local-key", "management-secret").unwrap();
        let output = format!("{config:?}");

        assert!(!output.contains("local-key"));
        assert!(!output.contains("management-secret"));
        assert_eq!(output.matches("<redacted>").count(), 2);
    }
}
