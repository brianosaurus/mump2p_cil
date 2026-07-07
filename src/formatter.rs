//! Output formatting (table / json / yaml), ported from `internal/formatter`.

use anyhow::Result;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    Table,
    Json,
    Yaml,
}

pub struct Formatter {
    format: OutputFormat,
}

impl Formatter {
    /// Create a formatter from a user-supplied string, defaulting to table.
    pub fn new(format: &str) -> Self {
        let format = match format.to_lowercase().as_str() {
            "json" => OutputFormat::Json,
            "yaml" | "yml" => OutputFormat::Yaml,
            _ => OutputFormat::Table,
        };
        Formatter { format }
    }

    /// Serialize `data` as JSON or YAML. Only meaningful for non-table formats;
    /// table output is assembled by the caller.
    pub fn format<T: Serialize>(&self, data: &T) -> Result<String> {
        match self.format {
            OutputFormat::Json => Ok(serde_json::to_string_pretty(data)?),
            OutputFormat::Yaml => Ok(serde_yaml::to_string(data)?),
            OutputFormat::Table => Ok(String::new()),
        }
    }

    pub fn is_table(&self) -> bool {
        self.format == OutputFormat::Table
    }
}
