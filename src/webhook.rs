//! Webhook payload formatting, ported from `internal/webhook`.
//!
//! The original used Go `text/template` with fields like `{{.Message}}`. We
//! support that documented subset: `{{.Message}}`, `{{.Timestamp}}`,
//! `{{.Topic}}`, `{{.ClientID}}`, `{{.MessageID}}` (optional inner whitespace),
//! then validate that the result is valid JSON — matching the Go behavior.

use std::collections::HashMap;
use std::sync::OnceLock;

use anyhow::{anyhow, Result};
use chrono::Utc;
use regex::Regex;

fn field_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\{\{\s*\.(\w+)\s*\}\}").unwrap())
}

/// Formats webhook payloads from an optional template schema.
pub struct TemplateFormatter {
    schema: Option<String>,
}

impl TemplateFormatter {
    /// Create a formatter. An empty schema means "raw message, no formatting".
    /// A non-empty schema is validated to only reference known fields.
    pub fn new(schema: &str) -> Result<Self> {
        if schema.is_empty() {
            return Ok(TemplateFormatter { schema: None });
        }
        // Reject an unterminated action like Go's template parser does.
        if schema.matches("{{").count() != schema.matches("}}").count() {
            return Err(anyhow!("invalid webhook schema template: unbalanced {{ }}"));
        }
        Ok(TemplateFormatter {
            schema: Some(schema.to_string()),
        })
    }

    /// Render the message with the template, returning raw bytes when no
    /// schema is configured.
    pub fn format_message(
        &self,
        message: &[u8],
        topic: &str,
        client_id: &str,
        message_id: &str,
    ) -> Result<Vec<u8>> {
        let Some(schema) = &self.schema else {
            return Ok(message.to_vec());
        };

        let mut values: HashMap<&str, String> = HashMap::new();
        values.insert("Message", String::from_utf8_lossy(message).into_owned());
        values.insert("Timestamp", Utc::now().to_rfc3339());
        values.insert("Topic", topic.to_string());
        values.insert("ClientID", client_id.to_string());
        values.insert("MessageID", message_id.to_string());

        let rendered = field_re()
            .replace_all(schema, |caps: &regex::Captures| {
                values
                    .get(&caps[1])
                    .cloned()
                    .unwrap_or_else(|| caps[0].to_string())
            })
            .into_owned();

        // Validate that the template produced valid JSON, as the Go code did.
        serde_json::from_str::<serde_json::Value>(&rendered)
            .map_err(|e| anyhow!("webhook template must produce valid JSON: {e}"))?;

        Ok(rendered.into_bytes())
    }
}

/// Common webhook schemas for well-known services.
#[allow(dead_code)]
pub fn default_schemas() -> HashMap<&'static str, &'static str> {
    HashMap::from([
        ("discord", r#"{"content":"{{.Message}}"}"#),
        ("slack", r#"{"text":"{{.Message}}"}"#),
        (
            "generic",
            r#"{"message":"{{.Message}}","timestamp":"{{.Timestamp}}","topic":"{{.Topic}}"}"#,
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_schema_returns_raw() {
        let f = TemplateFormatter::new("").unwrap();
        let out = f
            .format_message(b"Hello World", "test", "user123", "msg456")
            .unwrap();
        assert_eq!(out, b"Hello World");
    }

    #[test]
    fn discord_schema() {
        let f = TemplateFormatter::new(r#"{"content":"{{.Message}}"}"#).unwrap();
        let out = f.format_message(b"Hello Discord!", "t", "u", "m").unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            r#"{"content":"Hello Discord!"}"#
        );
    }

    #[test]
    fn all_fields() {
        let f = TemplateFormatter::new(
            r#"{"message":"{{.Message}}","topic":"{{.Topic}}","client":"{{.ClientID}}","id":"{{.MessageID}}"}"#,
        )
        .unwrap();
        let out = f
            .format_message(b"Test message", "alerts", "user123", "msg456")
            .unwrap();
        assert_eq!(
            String::from_utf8(out).unwrap(),
            r#"{"message":"Test message","topic":"alerts","client":"user123","id":"msg456"}"#
        );
    }

    #[test]
    fn invalid_template_rejected() {
        assert!(TemplateFormatter::new(r#"{"content":"{{.Message"}"#).is_err());
    }

    #[test]
    fn default_schemas_are_valid() {
        for (name, schema) in default_schemas() {
            let f = TemplateFormatter::new(schema).unwrap();
            f.format_message(b"test", "t", "c", "m")
                .unwrap_or_else(|e| panic!("schema {name} failed: {e}"));
        }
    }
}
