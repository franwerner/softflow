//! Model of a compose project (output of `docker compose config --format json`) and what
//! Softflow needs to know about it: ports, bind mounts and host constraints.
//!
//! See flow `up.md` (placement rules).

use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

/// Compose project already resolved by `docker compose config`.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ComposeProject {
    pub name: String,
    #[serde(default)]
    pub services: BTreeMap<String, ComposeService>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct ComposeService {
    #[serde(default)]
    pub ports: Vec<ComposePort>,
    #[serde(default)]
    pub volumes: Vec<ComposeVolume>,
    pub network_mode: Option<String>,
    #[serde(default)]
    pub devices: Vec<serde::de::IgnoredAny>,
    pub gpus: Option<serde::de::IgnoredAny>,
    pub deploy: Option<Deploy>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ComposePort {
    pub target: u16,
    pub published: Option<PortNumber>,
    pub host_ip: Option<String>,
}

/// Compose returns `published` as text in newer versions and as a number in older ones.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum PortNumber {
    Number(u16),
    Text(String),
}

impl PortNumber {
    /// Published port; `None` if it is a range or not numeric.
    #[must_use]
    pub fn as_u16(&self) -> Option<u16> {
        match self {
            Self::Number(port) => Some(*port),
            Self::Text(text) => text.parse().ok(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ComposeVolume {
    #[serde(rename = "type")]
    pub kind: String,
    pub source: Option<String>,
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Deploy {
    pub resources: Option<Resources>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Resources {
    pub reservations: Option<Reservations>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Reservations {
    #[serde(default)]
    pub devices: Vec<DeviceRequest>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct DeviceRequest {
    #[serde(default)]
    pub capabilities: Vec<String>,
}

/// Reason why a service cannot run on another host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum HostConstraint {
    NetworkModeHost { service: String },
    DockerSocket { service: String },
    Devices { service: String },
    Gpu { service: String },
}

impl std::fmt::Display for HostConstraint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NetworkModeHost { service } => write!(f, "{service} usa network_mode: host"),
            Self::DockerSocket { service } => write!(f, "{service} monta el socket de Docker"),
            Self::Devices { service } => write!(f, "{service} usa dispositivos del host"),
            Self::Gpu { service } => write!(f, "{service} reserva GPU"),
        }
    }
}

/// Port published on the host by a service.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct PublishedPort {
    pub service: String,
    pub port: u16,
}

/// Bind mount of a host folder inside a service.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BindMount {
    pub service: String,
    pub source: String,
}

impl ComposeProject {
    /// Constraints that tie the project to the host where it is launched.
    #[must_use]
    pub fn host_constraints(&self) -> Vec<HostConstraint> {
        let mut constraints = Vec::new();
        for (name, service) in &self.services {
            let service_name = || name.clone();
            if service.network_mode.as_deref() == Some("host") {
                constraints.push(HostConstraint::NetworkModeHost {
                    service: service_name(),
                });
            }
            if service.volumes.iter().any(|volume| {
                volume.kind == "bind"
                    && volume
                        .source
                        .as_deref()
                        .is_some_and(|source| source.ends_with("docker.sock"))
            }) {
                constraints.push(HostConstraint::DockerSocket {
                    service: service_name(),
                });
            }
            if !service.devices.is_empty() {
                constraints.push(HostConstraint::Devices {
                    service: service_name(),
                });
            }
            if service.gpus.is_some() || service.reserves_gpu() {
                constraints.push(HostConstraint::Gpu {
                    service: service_name(),
                });
            }
        }
        constraints
    }

    /// Published ports, sorted and without duplicates.
    #[must_use]
    pub fn published_ports(&self) -> Vec<PublishedPort> {
        let mut ports: Vec<PublishedPort> = self
            .services
            .iter()
            .flat_map(|(name, service)| {
                service.ports.iter().filter_map(move |port| {
                    port.published
                        .as_ref()
                        .and_then(PortNumber::as_u16)
                        .map(|published| PublishedPort {
                            service: name.clone(),
                            port: published,
                        })
                })
            })
            .collect();
        ports.sort();
        ports.dedup();
        ports
    }

    /// Bind mounts of host folders (excludes the Docker socket).
    #[must_use]
    pub fn bind_mounts(&self) -> Vec<BindMount> {
        self.services
            .iter()
            .flat_map(|(name, service)| {
                service.volumes.iter().filter_map(move |volume| {
                    let source = volume.source.as_deref()?;
                    (volume.kind == "bind" && !source.ends_with("docker.sock")).then(|| BindMount {
                        service: name.clone(),
                        source: source.to_owned(),
                    })
                })
            })
            .collect()
    }

    /// Compose override YAML that adds `labels` to all services.
    #[must_use]
    pub fn labels_override(&self, labels: &BTreeMap<String, String>) -> String {
        let mut yaml = String::from("services:\n");
        for name in self.services.keys() {
            let _ = writeln!(yaml, "  {}:\n    labels:", yaml_string(name));
            for (key, value) in labels {
                let _ = writeln!(yaml, "      {}: {}", yaml_string(key), yaml_string(value));
            }
        }
        yaml
    }
}

impl ComposeService {
    fn reserves_gpu(&self) -> bool {
        self.deploy
            .as_ref()
            .and_then(|deploy| deploy.resources.as_ref())
            .and_then(|resources| resources.reservations.as_ref())
            .is_some_and(|reservations| {
                reservations
                    .devices
                    .iter()
                    .any(|device| device.capabilities.iter().any(|cap| cap == "gpu"))
            })
    }
}

/// Double-quoted YAML string (JSON-compatible escaping).
fn yaml_string(value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{
      "name": "freshup-crm",
      "services": {
        "dashboard": {
          "ports": [{"mode": "ingress", "target": 3000, "published": "3000", "protocol": "tcp"}],
          "volumes": [
            {"type": "bind", "source": "/home/franquillo/proyectos/freshup-crm/apps/dashboard", "target": "/repo", "bind": {}},
            {"type": "volume", "target": "/repo/node_modules", "volume": {}}
          ]
        },
        "db": {
          "ports": [{"target": 5432, "published": 55332, "host_ip": "127.0.0.1"}],
          "volumes": [{"type": "volume", "source": "db_data", "target": "/var/lib/postgresql/data"}]
        },
        "agent": {
          "network_mode": "host",
          "volumes": [{"type": "bind", "source": "/var/run/docker.sock", "target": "/var/run/docker.sock"}]
        },
        "ml": {
          "deploy": {"resources": {"reservations": {"devices": [{"capabilities": ["gpu"]}]}}}
        }
      }
    }"#;

    fn sample() -> ComposeProject {
        serde_json::from_str(SAMPLE).expect("compose JSON")
    }

    #[test]
    fn parses_name_and_services() {
        let project = sample();
        assert_eq!(project.name, "freshup-crm");
        assert_eq!(project.services.len(), 4);
    }

    #[test]
    fn published_ports_accept_text_and_numbers() {
        let ports: Vec<u16> = sample().published_ports().iter().map(|p| p.port).collect();
        assert_eq!(ports, vec![3000, 55332]);
    }

    #[test]
    fn detects_host_constraints() {
        let constraints = sample().host_constraints();
        assert_eq!(
            constraints,
            vec![
                HostConstraint::NetworkModeHost {
                    service: "agent".into()
                },
                HostConstraint::DockerSocket {
                    service: "agent".into()
                },
                HostConstraint::Gpu {
                    service: "ml".into()
                },
            ]
        );
    }

    #[test]
    fn bind_mounts_exclude_named_volumes_and_docker_socket() {
        let binds = sample().bind_mounts();
        assert_eq!(binds.len(), 1);
        assert_eq!(binds[0].service, "dashboard");
    }

    #[test]
    fn labels_override_lists_every_service_quoted() {
        let labels = BTreeMap::from([("softflow.project".to_owned(), "a\"b".to_owned())]);
        let yaml = sample().labels_override(&labels);
        assert!(yaml.starts_with("services:\n"));
        assert!(
            yaml.contains(
                "  \"dashboard\":\n    labels:\n      \"softflow.project\": \"a\\\"b\"\n"
            )
        );
        assert_eq!(yaml.matches("labels:").count(), 4);
    }
}
