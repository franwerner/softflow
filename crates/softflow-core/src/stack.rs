//! Stacks manejados por Softflow: etiquetas `softflow.*` y reconstrucción del estado a
//! partir de los contenedores (ADR 0004).

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

pub const LABEL_MANAGED: &str = "softflow.managed";
pub const LABEL_PROJECT: &str = "softflow.project";
pub const LABEL_ORIGIN: &str = "softflow.origin";
pub const LABEL_PATH: &str = "softflow.path";

/// Etiquetas que se agregan a todos los servicios al hacer `sf up`.
#[must_use]
pub fn stack_labels(project: &str, origin: &str, path: &str) -> BTreeMap<String, String> {
    BTreeMap::from([
        (LABEL_MANAGED.to_owned(), "true".to_owned()),
        (LABEL_PROJECT.to_owned(), project.to_owned()),
        (LABEL_ORIGIN.to_owned(), origin.to_owned()),
        (LABEL_PATH.to_owned(), path.to_owned()),
    ])
}

/// Un contenedor con etiquetas de Softflow, tal como lo reporta un host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagedContainer {
    pub name: String,
    pub running: bool,
    pub labels: BTreeMap<String, String>,
    pub ports: BTreeSet<u16>,
}

/// Estado de un stack en un host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StackStatus {
    pub project: String,
    pub host: String,
    pub origin: Option<String>,
    pub path: Option<String>,
    pub running: usize,
    pub total: usize,
    pub ports: BTreeSet<u16>,
}

/// Agrupa por proyecto los contenedores de un host.
#[must_use]
pub fn group_stacks(host: &str, containers: &[ManagedContainer]) -> Vec<StackStatus> {
    let mut stacks: BTreeMap<String, StackStatus> = BTreeMap::new();
    for container in containers {
        let Some(project) = container.labels.get(LABEL_PROJECT) else {
            continue;
        };
        let stack = stacks
            .entry(project.clone())
            .or_insert_with(|| StackStatus {
                project: project.clone(),
                host: host.to_owned(),
                origin: container.labels.get(LABEL_ORIGIN).cloned(),
                path: container.labels.get(LABEL_PATH).cloned(),
                running: 0,
                total: 0,
                ports: BTreeSet::new(),
            });
        stack.total += 1;
        if container.running {
            stack.running += 1;
            stack.ports.extend(&container.ports);
        }
    }
    stacks.into_values().collect()
}

/// Parsea las etiquetas tal como las imprime `docker ps --format json` (`k=v,k=v`).
#[must_use]
pub fn parse_docker_labels(raw: &str) -> BTreeMap<String, String> {
    raw.split(',')
        .filter_map(|pair| pair.split_once('='))
        .map(|(key, value)| (key.trim().to_owned(), value.to_owned()))
        .collect()
}

/// Puertos publicados en el host según el campo `Ports` de `docker ps`
/// (`0.0.0.0:3000->3000/tcp, [::]:3000->3000/tcp`).
#[must_use]
pub fn parse_docker_ports(raw: &str) -> BTreeSet<u16> {
    raw.split(", ")
        .filter_map(|mapping| mapping.split_once("->"))
        .filter_map(|(host_side, _)| host_side.rsplit_once(':'))
        .filter_map(|(_, port)| port.parse().ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn container(name: &str, project: &str, running: bool, ports: &[u16]) -> ManagedContainer {
        ManagedContainer {
            name: name.into(),
            running,
            labels: stack_labels(project, "pc", "/home/franquillo/proyectos/x"),
            ports: ports.iter().copied().collect(),
        }
    }

    #[test]
    fn labels_include_all_softflow_keys() {
        let labels = stack_labels("p", "pc", "/x");
        assert_eq!(labels[LABEL_MANAGED], "true");
        assert_eq!(labels[LABEL_PROJECT], "p");
        assert_eq!(labels[LABEL_ORIGIN], "pc");
        assert_eq!(labels[LABEL_PATH], "/x");
    }

    #[test]
    fn groups_containers_by_project() {
        let stacks = group_stacks(
            "notebook",
            &[
                container("a-db-1", "a", true, &[5432]),
                container("a-web-1", "a", false, &[3000]),
                container("b-api-1", "b", true, &[8080]),
            ],
        );
        assert_eq!(stacks.len(), 2);
        assert_eq!(stacks[0].project, "a");
        assert_eq!((stacks[0].running, stacks[0].total), (1, 2));
        assert_eq!(stacks[0].ports, BTreeSet::from([5432]));
        assert_eq!(stacks[0].host, "notebook");
        assert_eq!(stacks[0].origin.as_deref(), Some("pc"));
    }

    #[test]
    fn parses_docker_ps_labels() {
        let labels = parse_docker_labels(
            "com.docker.compose.project=x,softflow.managed=true,softflow.path=/home/a=b",
        );
        assert_eq!(labels["softflow.managed"], "true");
        assert_eq!(labels["softflow.path"], "/home/a=b");
    }

    #[test]
    fn parses_docker_ps_ports() {
        let ports = parse_docker_ports(
            "0.0.0.0:3000->3000/tcp, [::]:3000->3000/tcp, 127.0.0.1:55332->5432/tcp, 8001/tcp",
        );
        assert_eq!(ports, BTreeSet::from([3000, 55332]));
    }
}
