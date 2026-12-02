//! Code sync with Mutagen (ADR 0006, flow `sync.md`): what gets synced for a stack and how
//! existing Mutagen sessions are reconciled with what is wanted. No I/O: the adapter runs
//! `mutagen` and feeds its JSON (`mutagen sync list --template '{{ json . }}'`) here.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::compose::BindMount;

/// Label present on every Mutagen session created by softflow.
pub const LABEL_SYNC: &str = "softflow";
/// Label with the compose project of a session.
pub const LABEL_SYNC_PROJECT: &str = "softflow.project";
/// Label with the host the session syncs to.
pub const LABEL_SYNC_HOST: &str = "softflow.host";

/// Folders never synced: each host installs its own dependencies and builds its own output.
pub const DEFAULT_IGNORES: [&str; 6] =
    ["node_modules", ".next", "dist", "target", ".turbo", ".venv"];

/// The Mutagen session a stack needs on a host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SyncSpec {
    /// Session name, `sf-<project>-<host>`.
    pub name: String,
    pub project: String,
    pub host: String,
    /// SSH destination of the host (alias in `~/.ssh/config`).
    pub remote: String,
    /// Absolute path synced, identical on both hosts.
    pub root: String,
}

/// What `sf up` must sync for a stack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncPlan {
    /// `None` when no bind mount lives under the project directory.
    pub spec: Option<SyncSpec>,
    /// Bind mounts outside the project directory: not synced, so the remote host needs
    /// them at the same path by other means.
    pub outside: Vec<BindMount>,
}

/// Decides what to sync for a stack whose compose project lives in `root`.
#[must_use]
pub fn plan_sync(
    project: &str,
    host: &str,
    remote: &str,
    root: &str,
    binds: &[BindMount],
) -> SyncPlan {
    let (inside, outside): (Vec<&BindMount>, Vec<&BindMount>) =
        binds.iter().partition(|bind| is_within(&bind.source, root));
    let spec = (!inside.is_empty()).then(|| SyncSpec {
        name: session_name(project, host),
        project: project.to_owned(),
        host: host.to_owned(),
        remote: remote.to_owned(),
        root: root.trim_end_matches('/').to_owned(),
    });
    SyncPlan {
        spec,
        outside: outside.into_iter().cloned().collect(),
    }
}

/// Mutagen session name for a project on a host: lowercase letters, digits and dashes.
#[must_use]
pub fn session_name(project: &str, host: &str) -> String {
    let clean = |text: &str| -> String {
        text.chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_lowercase()
                } else {
                    '-'
                }
            })
            .collect()
    };
    format!("sf-{}-{}", clean(project), clean(host))
}

/// Whether `path` is `root` or inside it (plain `/`-separated absolute paths).
#[must_use]
pub fn is_within(path: &str, root: &str) -> bool {
    let root = root.trim_end_matches('/');
    path == root
        || path
            .strip_prefix(root)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// A Mutagen sync session, as listed by `mutagen sync list --template '{{ json . }}'`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SyncSession {
    pub name: String,
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    #[serde(default)]
    pub paused: bool,
    #[serde(default)]
    pub status: String,
    pub alpha: Endpoint,
    pub beta: Endpoint,
    #[serde(rename = "lastError")]
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Endpoint {
    pub path: String,
    pub host: Option<String>,
}

impl SyncSession {
    #[must_use]
    pub fn project(&self) -> &str {
        self.labels
            .get(LABEL_SYNC_PROJECT)
            .map_or("", String::as_str)
    }

    #[must_use]
    pub fn host(&self) -> &str {
        self.labels.get(LABEL_SYNC_HOST).map_or("", String::as_str)
    }

    /// `paused`, `error` (Mutagen reported a problem) or Mutagen's own status
    /// (`watching`, `scanning`, `connecting-beta`...).
    #[must_use]
    pub fn state(&self) -> &str {
        if self.paused {
            "paused"
        } else if self.last_error.is_some() {
            "error"
        } else if self.status.is_empty() {
            "unknown"
        } else {
            &self.status
        }
    }

    /// Whether this session already does what `spec` asks for.
    fn matches(&self, spec: &SyncSpec) -> bool {
        self.name == spec.name
            && self.alpha.host.is_none()
            && self.alpha.path == spec.root
            && self.beta.path == spec.root
            && self.beta.host.as_deref() == Some(spec.remote.as_str())
    }
}

/// One step to bring Mutagen in line with a [`SyncSpec`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncAction {
    /// Remove a session of the same project that syncs elsewhere or differently.
    Terminate(String),
    /// Resume the matching session, paused by `sf down`.
    Resume(String),
    /// Create the session.
    Create,
}

/// Steps to reach `spec`, given the sessions already labeled with its project.
/// Terminations come first, so a stale session never syncs at the same time as the new one.
#[must_use]
pub fn plan_actions(spec: &SyncSpec, existing: &[SyncSession]) -> Vec<SyncAction> {
    let mut actions: Vec<SyncAction> = existing
        .iter()
        .filter(|session| session.project() == spec.project && !session.matches(spec))
        .map(|session| SyncAction::Terminate(session.name.clone()))
        .collect();
    match existing.iter().find(|session| session.matches(spec)) {
        Some(session) if session.paused => actions.push(SyncAction::Resume(session.name.clone())),
        Some(_) => {}
        None => actions.push(SyncAction::Create),
    }
    actions
}

/// Sessions that can be terminated: paused ones whose stack is no longer on their host.
/// `running` holds the `(project, host)` pairs of the stacks that exist.
#[must_use]
pub fn prunable<'a>(
    sessions: &'a [SyncSession],
    running: &BTreeSet<(String, String)>,
) -> Vec<&'a SyncSession> {
    sessions
        .iter()
        .filter(|session| {
            session.paused
                && !running.contains(&(session.project().to_owned(), session.host().to_owned()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOT: &str = "/home/u/proyectos/web";

    fn bind(source: &str) -> BindMount {
        BindMount {
            service: "app".into(),
            source: source.into(),
        }
    }

    fn spec() -> SyncSpec {
        plan_sync(
            "web",
            "beta",
            "beta",
            ROOT,
            &[bind("/home/u/proyectos/web/src")],
        )
        .spec
        .unwrap()
    }

    fn session(name: &str, project: &str, host: &str, remote: &str, paused: bool) -> SyncSession {
        SyncSession {
            name: name.into(),
            labels: BTreeMap::from([
                (LABEL_SYNC.into(), "true".into()),
                (LABEL_SYNC_PROJECT.into(), project.into()),
                (LABEL_SYNC_HOST.into(), host.into()),
            ]),
            paused,
            status: "watching".into(),
            alpha: Endpoint {
                path: ROOT.into(),
                host: None,
            },
            beta: Endpoint {
                path: ROOT.into(),
                host: Some(remote.into()),
            },
            last_error: None,
        }
    }

    #[test]
    fn within_requires_a_path_boundary() {
        assert!(is_within(ROOT, ROOT));
        assert!(is_within(
            "/home/u/proyectos/web/src/a",
            "/home/u/proyectos/web/"
        ));
        assert!(!is_within("/home/u/proyectos/website", ROOT));
        assert!(!is_within("/etc/hosts", ROOT));
    }

    #[test]
    fn plan_splits_binds_inside_and_outside_the_project() {
        let plan = plan_sync(
            "Web_App",
            "beta",
            "beta-ssh",
            "/home/u/proyectos/web/",
            &[bind("/home/u/proyectos/web/src"), bind("/srv/shared")],
        );
        let spec = plan.spec.unwrap();
        assert_eq!(spec.name, "sf-web-app-beta");
        assert_eq!(spec.root, ROOT);
        assert_eq!(spec.remote, "beta-ssh");
        assert_eq!(plan.outside, vec![bind("/srv/shared")]);
    }

    #[test]
    fn plan_without_binds_inside_needs_no_session() {
        assert_eq!(
            plan_sync("web", "beta", "beta", ROOT, &[bind("/srv/x")]).spec,
            None
        );
        assert_eq!(plan_sync("web", "beta", "beta", ROOT, &[]).spec, None);
    }

    #[test]
    fn creates_when_nothing_exists() {
        assert_eq!(plan_actions(&spec(), &[]), vec![SyncAction::Create]);
    }

    #[test]
    fn resumes_a_paused_matching_session_and_leaves_a_running_one() {
        let paused = session("sf-web-beta", "web", "beta", "beta", true);
        assert_eq!(
            plan_actions(&spec(), &[paused]),
            vec![SyncAction::Resume("sf-web-beta".into())]
        );
        let running = session("sf-web-beta", "web", "beta", "beta", false);
        assert_eq!(plan_actions(&spec(), &[running]), vec![]);
    }

    #[test]
    fn terminates_sessions_to_other_hosts_before_creating() {
        let other = session("sf-web-gamma", "web", "gamma", "gamma", true);
        let moved = session("sf-web-beta", "web", "beta", "old-alias", false);
        assert_eq!(
            plan_actions(&spec(), &[other, moved]),
            vec![
                SyncAction::Terminate("sf-web-gamma".into()),
                SyncAction::Terminate("sf-web-beta".into()),
                SyncAction::Create,
            ]
        );
    }

    #[test]
    fn parses_mutagen_json() {
        let json = r#"[{"identifier":"sync_x","alpha":{"protocol":"local","path":"/home/u/proyectos/web","connected":true},
            "beta":{"protocol":"ssh","host":"beta","path":"/home/u/proyectos/web"},"mode":"two-way-resolved",
            "name":"sf-web-beta","labels":{"softflow":"true","softflow.host":"beta","softflow.project":"web"},
            "paused":false,"status":"watching","successfulCycles":3}]"#;
        let sessions: Vec<SyncSession> = serde_json::from_str(json).unwrap();
        assert_eq!(sessions[0].project(), "web");
        assert_eq!(sessions[0].host(), "beta");
        assert_eq!(sessions[0].state(), "watching");
        assert_eq!(plan_actions(&spec(), &sessions), vec![]);
    }

    #[test]
    fn state_reports_pause_and_errors_first() {
        let mut s = session("sf-web-beta", "web", "beta", "beta", true);
        assert_eq!(s.state(), "paused");
        s.paused = false;
        s.last_error = Some("connection lost".into());
        assert_eq!(s.state(), "error");
    }

    #[test]
    fn prunes_only_paused_sessions_without_a_stack() {
        let sessions = [
            session("sf-web-beta", "web", "beta", "beta", true),
            session("sf-api-beta", "api", "beta", "beta", true),
            session("sf-db-beta", "db", "beta", "beta", false),
        ];
        let running = BTreeSet::from([("api".to_owned(), "beta".to_owned())]);
        let names: Vec<&str> = prunable(&sessions, &running)
            .iter()
            .map(|s| s.name.as_str())
            .collect();
        assert_eq!(names, vec!["sf-web-beta"]);
    }
}
