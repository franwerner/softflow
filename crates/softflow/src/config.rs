//! Carga y validación de `softflow.toml` (ver `softflow.example.toml`).

use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use serde::Deserialize;
use softflow_core::placement::PlacementPolicy;

use crate::adapters::docker::DockerTarget;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub placement: PlacementPolicy,
    #[serde(default)]
    pub hosts: Vec<HostConfig>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HostConfig {
    pub name: String,
    /// La máquina donde corre este `sf`.
    #[serde(default)]
    pub local: bool,
    /// Destino SSH (alias de `~/.ssh/config`). Por defecto, `name`.
    pub ssh: Option<String>,
    /// Ruta de `sf` en el host remoto. Por defecto, donde lo deja `just install`: las sesiones
    /// SSH no interactivas no cargan el PATH del usuario, así que `sf` a secas no se encuentra.
    #[serde(default = "default_sf_path")]
    pub sf_path: String,
    /// Docker context used to reach this host's engine. Defaults to `name` for remote hosts.
    pub docker_context: Option<String>,
}

fn default_sf_path() -> String {
    "~/.cargo/bin/sf".to_owned()
}

impl HostConfig {
    pub fn ssh_target(&self) -> &str {
        self.ssh.as_deref().unwrap_or(&self.name)
    }

    /// Docker engine of this host: the local one, or its Docker context.
    pub fn docker_target(&self) -> DockerTarget {
        if self.local {
            DockerTarget::local()
        } else {
            DockerTarget::context(self.docker_context.as_deref().unwrap_or(&self.name))
        }
    }
}

impl Config {
    /// Carga la config de `explicit` (obligatoria si se pasó) o de la ruta por defecto
    /// (`$XDG_CONFIG_HOME/softflow/softflow.toml`). Sin archivo: solo el host local.
    pub fn load(explicit: Option<&Path>) -> anyhow::Result<Self> {
        let (path, required) = match explicit {
            Some(path) => (path.to_path_buf(), true),
            None => (default_path(), false),
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                Self::parse(&text).with_context(|| format!("config inválida en {}", path.display()))
            }
            Err(err) if !required && err.kind() == ErrorKind::NotFound => {
                tracing::debug!(path = %path.display(), "sin config: uso solo el host local");
                Ok(Self::local_only())
            }
            Err(err) => Err(err).with_context(|| format!("no se pudo leer {}", path.display())),
        }
    }

    /// The host marked `local = true` (validation guarantees exactly one).
    pub fn local_host(&self) -> &HostConfig {
        self.hosts
            .iter()
            .find(|host| host.local)
            .unwrap_or(&self.hosts[0])
    }

    /// Host by name, with the list of known hosts in the error.
    pub fn host(&self, name: &str) -> anyhow::Result<&HostConfig> {
        self.hosts
            .iter()
            .find(|host| host.name == name)
            .ok_or_else(|| {
                let known: Vec<&str> = self.hosts.iter().map(|host| host.name.as_str()).collect();
                anyhow::anyhow!(
                    "no hay un host llamado `{name}` en la config (hosts: {})",
                    known.join(", ")
                )
            })
    }

    pub fn parse(text: &str) -> anyhow::Result<Self> {
        let mut config: Self = toml::from_str(text)?;
        if config.hosts.is_empty() {
            config.hosts = Self::local_only().hosts;
        }
        config.validate()?;
        Ok(config)
    }

    fn validate(&self) -> anyhow::Result<()> {
        let locals = self.hosts.iter().filter(|host| host.local).count();
        if locals != 1 {
            bail!("tiene que haber exactamente un host con `local = true` (hay {locals})");
        }
        let mut names = HashSet::new();
        for host in &self.hosts {
            if !names.insert(host.name.as_str()) {
                bail!("el host `{}` está repetido", host.name);
            }
        }
        Ok(())
    }

    fn local_only() -> Self {
        Self {
            placement: PlacementPolicy::default(),
            hosts: vec![HostConfig {
                name: "local".to_owned(),
                local: true,
                ssh: None,
                sf_path: default_sf_path(),
                docker_context: None,
            }],
        }
    }
}

fn default_path() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("softflow")
        .join("softflow.toml")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_example_config() {
        let config = Config::parse(include_str!("../../../softflow.example.toml")).unwrap();
        assert_eq!(config.hosts.len(), 2);
        assert!(config.hosts[0].local);
        assert_eq!(config.hosts[1].ssh_target(), "beta");
        assert_eq!(
            config.hosts[1].docker_target(),
            DockerTarget::context("beta")
        );
        assert_eq!(config.placement.min_free_mem_mb, 2048);
    }

    #[test]
    fn empty_config_means_local_only() {
        let config = Config::parse("").unwrap();
        assert_eq!(config.hosts.len(), 1);
        assert!(config.hosts[0].local);
    }

    #[test]
    fn ssh_target_defaults_to_name() {
        let config = Config::parse(
            "[[hosts]]\nname = \"alpha\"\nlocal = true\n[[hosts]]\nname = \"beta\"\n",
        )
        .unwrap();
        assert_eq!(config.hosts[1].ssh_target(), "beta");
        assert_eq!(config.hosts[1].sf_path, "~/.cargo/bin/sf");
    }

    #[test]
    fn docker_target_is_local_or_context() {
        let config = Config::parse(
            "[[hosts]]\nname = \"a\"\nlocal = true\n[[hosts]]\nname = \"b\"\n[[hosts]]\nname = \"c\"\ndocker_context = \"ctx\"\n",
        )
        .unwrap();
        assert_eq!(config.hosts[0].docker_target(), DockerTarget::local());
        assert_eq!(config.hosts[1].docker_target(), DockerTarget::context("b"));
        assert_eq!(
            config.hosts[2].docker_target(),
            DockerTarget::context("ctx")
        );
    }

    #[test]
    fn rejects_zero_or_two_local_hosts() {
        assert!(Config::parse("[[hosts]]\nname = \"a\"\n").is_err());
        assert!(
            Config::parse(
                "[[hosts]]\nname = \"a\"\nlocal = true\n[[hosts]]\nname = \"b\"\nlocal = true\n"
            )
            .is_err()
        );
    }

    #[test]
    fn rejects_duplicate_names_and_unknown_fields() {
        assert!(
            Config::parse("[[hosts]]\nname = \"a\"\nlocal = true\n[[hosts]]\nname = \"a\"\n")
                .is_err()
        );
        assert!(Config::parse("[[hosts]]\nname = \"a\"\nlocal = true\nport = 22\n").is_err());
    }
}
