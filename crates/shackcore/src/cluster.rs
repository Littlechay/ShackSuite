//! DX cluster connection: settings, status and the commands clients can send.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::validate;

/// Most login commands (such as `set/name`) kept.
pub const MAX_LOGIN_COMMANDS: usize = 10;
/// Longest single cluster command.
pub const MAX_COMMAND_CHARS: usize = 200;

/// How to reach a cluster node. One set of settings per server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema)]
pub struct ClusterSettings {
    /// Node host name or address. Empty until the user chooses a node.
    pub host: String,
    /// Node TCP port (commonly 7300, 7373 or 23).
    pub port: u16,
    /// Callsign to log in with, for instance one with an SSID. When absent the station
    /// callsign is used.
    #[serde(default)]
    pub login_callsign: Option<String>,
    /// Connect when the server starts.
    #[serde(default)]
    pub auto_connect: bool,
    /// Commands sent after logging in, such as `set/name Chris`.
    #[serde(default)]
    pub login_commands: Vec<String>,
    /// How long spots are kept, in hours (1 to 168).
    pub retention_hours: u32,
}

impl Default for ClusterSettings {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: 7300,
            login_callsign: None,
            auto_connect: false,
            login_commands: Vec::new(),
            retention_hours: 24,
        }
    }
}

/// A cluster command (a line of text) with control characters refused.
pub fn command(s: &str) -> Result<String, String> {
    let s = s.trim();
    if s.is_empty() {
        return Err("must not be empty".into());
    }
    if s.chars().count() > MAX_COMMAND_CHARS {
        return Err(format!("must be at most {MAX_COMMAND_CHARS} characters"));
    }
    if s.chars().any(char::is_control) {
        return Err("must be a single line without control characters".into());
    }
    Ok(s.to_owned())
}

impl ClusterSettings {
    /// Checks and normalises settings, returning every problem found.
    pub fn validated(self) -> Result<Self, Vec<String>> {
        let mut problems = Vec::new();

        let host = self.host.trim().to_owned();
        if host.len() > 253
            || !host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '_'))
        {
            problems.push("host: must be a host name or address".to_owned());
        }
        if self.port == 0 {
            problems.push("port: must be between 1 and 65535".to_owned());
        }
        let login_callsign = match self.login_callsign.as_deref().map(str::trim) {
            None | Some("") => None,
            Some(c) => {
                // Logins may carry an SSID such as `-2`, which a log callsign cannot.
                let (base, ssid) = c.split_once('-').map_or((c, None), |(b, s)| (b, Some(s)));
                match validate::callsign(base) {
                    Ok(base)
                        if ssid.is_none_or(|s| {
                            s.len() <= 3 && s.bytes().all(|b| b.is_ascii_digit())
                        }) =>
                    {
                        Some(ssid.map_or(base.clone(), |s| format!("{base}-{s}")))
                    }
                    _ => {
                        problems.push("login_callsign: must be a callsign, optionally with an SSID such as -2".to_owned());
                        None
                    }
                }
            }
        };
        if self.login_commands.len() > MAX_LOGIN_COMMANDS {
            problems.push(format!(
                "login_commands: at most {MAX_LOGIN_COMMANDS} commands"
            ));
        }
        let mut login_commands = Vec::new();
        for (i, c) in self.login_commands.iter().enumerate() {
            if c.trim().is_empty() {
                continue;
            }
            match command(c) {
                Ok(c) => login_commands.push(c),
                Err(e) => problems.push(format!("login_commands[{i}]: {e}")),
            }
        }
        if !(1..=168).contains(&self.retention_hours) {
            problems.push("retention_hours: must be between 1 and 168".to_owned());
        }
        if self.auto_connect && host.is_empty() {
            problems.push("auto_connect: needs a host".to_owned());
        }

        if problems.is_empty() {
            Ok(Self {
                host,
                login_callsign,
                login_commands,
                ..self
            })
        } else {
            Err(problems)
        }
    }
}

/// Where the connection to the node has got to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub enum ClusterState {
    #[default]
    Disconnected,
    Connecting,
    Connected,
    /// The connection dropped and the server is waiting to try again.
    Reconnecting,
}

/// The state of the cluster connection.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ClusterStatus {
    pub state: ClusterState,
    /// The node being used, once a connection has been requested.
    pub host: Option<String>,
    pub port: Option<u16>,
    /// The callsign logged in with.
    pub callsign: Option<String>,
    /// Why the last connection ended or failed, when it did.
    pub message: Option<String>,
}

/// Body of a request to send a command to the node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ClusterCommand {
    /// For instance `sh/dx 20` or `set/name Chris`.
    pub command: String,
}

/// A line the node sent, passed to clients for the raw feed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
pub struct ClusterLine {
    pub text: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok() -> ClusterSettings {
        ClusterSettings {
            host: " dxc.example.net ".into(),
            login_callsign: Some("zl1osc-2".into()),
            login_commands: vec!["set/name Chris".into(), "  ".into()],
            ..ClusterSettings::default()
        }
    }

    #[test]
    fn good_settings_are_tidied() {
        let s = ok().validated().unwrap();
        assert_eq!(s.host, "dxc.example.net");
        assert_eq!(s.login_callsign.as_deref(), Some("ZL1OSC-2"));
        assert_eq!(s.login_commands, vec!["set/name Chris"]);
    }

    #[test]
    fn bad_settings_report_every_problem() {
        let bad = ClusterSettings {
            host: "bad host!".into(),
            port: 0,
            login_callsign: Some("NO PE".into()),
            login_commands: vec!["a\nb".into()],
            retention_hours: 0,
            auto_connect: true,
        };
        let problems = bad.validated().unwrap_err();
        assert_eq!(problems.len(), 5, "{problems:?}");
    }

    #[test]
    fn auto_connect_needs_a_host() {
        let s = ClusterSettings {
            auto_connect: true,
            ..ClusterSettings::default()
        };
        assert!(s.validated().is_err());
    }

    #[test]
    fn commands_are_single_lines() {
        assert_eq!(command("  sh/dx 5 ").unwrap(), "sh/dx 5");
        assert!(command("").is_err());
        assert!(command("a\r\nbye").is_err());
        assert!(command(&"x".repeat(201)).is_err());
    }

    #[test]
    fn state_names_are_lower_case() {
        assert_eq!(
            serde_json::to_string(&ClusterState::Reconnecting).unwrap(),
            "\"reconnecting\""
        );
    }
}
