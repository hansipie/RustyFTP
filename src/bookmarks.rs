use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Ftp,
    Ftps,
    Sftp,
}

impl std::fmt::Display for Protocol {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Protocol::Ftp => write!(f, "ftp"),
            Protocol::Ftps => write!(f, "ftps"),
            Protocol::Sftp => write!(f, "sftp"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Connection {
    pub protocol: Protocol,
    pub host: String,
    pub port: u16,
    pub user: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct ConnectionsConfig {
    #[serde(default)]
    pub connections: HashMap<String, Connection>,
}

impl ConnectionsConfig {
    /// Get the path to the connections config file
    pub fn config_path() -> PathBuf {
        let mut path = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
        path.push(".rustyftp");
        fs::create_dir_all(&path).ok();
        path.push("connections.toml");
        path
    }

    /// Load connections from config file
    pub fn load() -> Result<Self> {
        let path = Self::config_path();

        if !path.exists() {
            // Create empty config if it doesn't exist
            let config = Self::default();
            config.save()?;
            return Ok(config);
        }

        let contents = fs::read_to_string(&path)
            .context("Failed to read connections config file")?;

        let config: ConnectionsConfig = toml::from_str(&contents)
            .context("Failed to parse connections config file")?;

        Ok(config)
    }

    /// Save connections to config file
    pub fn save(&self) -> Result<()> {
        let path = Self::config_path();
        let contents = toml::to_string_pretty(self)
            .context("Failed to serialize connections config")?;

        fs::write(&path, contents)
            .context("Failed to write connections config file")?;

        Ok(())
    }

    /// Add or update a connection
    pub fn add_connection(&mut self, name: String, connection: Connection) {
        self.connections.insert(name, connection);
    }

    /// Get a connection by name
    pub fn get_connection(&self, name: &str) -> Option<&Connection> {
        self.connections.get(name)
    }

    /// Remove a connection
    pub fn remove_connection(&mut self, name: &str) -> bool {
        self.connections.remove(name).is_some()
    }

    /// List all connection names
    pub fn list_names(&self) -> Vec<&String> {
        let mut names: Vec<&String> = self.connections.keys().collect();
        names.sort();
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_connection_serialization() {
        let conn = Connection {
            protocol: Protocol::Sftp,
            host: "example.com".to_string(),
            port: 22,
            user: "testuser".to_string(),
            description: Some("Test server".to_string()),
        };

        let toml_str = toml::to_string(&conn).unwrap();
        let deserialized: Connection = toml::from_str(&toml_str).unwrap();

        assert_eq!(conn.host, deserialized.host);
        assert_eq!(conn.protocol, deserialized.protocol);
    }

    #[test]
    fn test_config_operations() {
        let mut config = ConnectionsConfig::default();

        let conn = Connection {
            protocol: Protocol::Ftp,
            host: "ftp.example.com".to_string(),
            port: 21,
            user: "anonymous".to_string(),
            description: None,
        };

        config.add_connection("test".to_string(), conn.clone());

        assert!(config.get_connection("test").is_some());
        assert_eq!(config.get_connection("test").unwrap().host, "ftp.example.com");

        assert!(config.remove_connection("test"));
        assert!(config.get_connection("test").is_none());
    }
}
