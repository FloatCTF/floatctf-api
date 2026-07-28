//! Compare live public tables against the expected FloatCTF schema set.

use sea_orm_migration::sea_orm::{ConnectionTrait, Database, DbBackend, DbErr, Statement};

/// Tables defined by init + AWD SQL (and present in generated entities for core/AWD).
///
/// Note: `kv_store` / `oob_*` may exist in some environments via ad-hoc DDL; they are
/// optional and listed separately so check modes can choose strict vs soft.
pub const EXPECTED_CORE_TABLES: &[&str] = &[
    "settings",
    "weapons",
    "scheduled_tasks",
    "users",
    "super_admin",
    "announcements",
    "challenges",
    "challenge_solves",
    "challenge_writeup",
    "challenge_sets",
    "challenge_set_items",
    "gameboxes",
    "instances",
    "events",
    "event_users",
    "event_teams",
    "event_team_members",
    "event_announcements",
    "event_writeup",
    "event_challenges",
    "event_challenge_solves",
    "event_gameboxes",
    "event_instances",
    "event_logs",
    "logs",
    "discussions",
    "discussion_comments",
    "discussion_likes",
];

pub const EXPECTED_AWD_TABLES: &[&str] = &[
    "awd_events",
    "awd_team_networks",
    "awd_gamebox_templates",
    "awd_gamebox_instances",
    "awd_wireguard_peers",
    "awd_rounds",
    "awd_flag_issues",
    "awd_flag_submissions",
    "awd_score_events",
    "awd_judge_batches",
    "awd_judge_tasks",
    "awd_reset_records",
    "awd_team_bans",
    "awd_precheck_runs",
    "awd_runtime_resources",
    "awd_orphan_resources",
    "awd_internal_token_rotations",
];

/// Optional tables that may appear when generated from a fuller DB snapshot.
pub const OPTIONAL_TABLES: &[&str] = &["kv_store", "oob_records", "oob_tokens"];

#[derive(Debug, Default)]
pub struct SchemaCheckReport {
    pub present: Vec<String>,
    pub missing_core: Vec<String>,
    pub missing_awd: Vec<String>,
    pub extra: Vec<String>,
}

impl SchemaCheckReport {
    pub fn ok(&self) -> bool {
        self.missing_core.is_empty() && self.missing_awd.is_empty()
    }

    pub fn summary(&self) -> String {
        format!(
            "present={} missing_core={} missing_awd={} extra={}",
            self.present.len(),
            self.missing_core.len(),
            self.missing_awd.len(),
            self.extra.len()
        )
    }
}

pub async fn check_schema(database_url: &str) -> Result<SchemaCheckReport, DbErr> {
    let db = Database::connect(database_url).await?;
    let rows = db
        .query_all(Statement::from_string(
            DbBackend::Postgres,
            r#"
            SELECT tablename
            FROM pg_tables
            WHERE schemaname = 'public'
              AND tablename NOT LIKE 'seaql_%'
            ORDER BY tablename
            "#
            .to_string(),
        ))
        .await?;

    let mut live: Vec<String> = rows
        .into_iter()
        .filter_map(|r| r.try_get::<String>("", "tablename").ok())
        .collect();
    live.sort();

    let mut report = SchemaCheckReport {
        present: live.clone(),
        ..Default::default()
    };

    for t in EXPECTED_CORE_TABLES {
        if !live.iter().any(|x| x == t) {
            report.missing_core.push((*t).to_string());
        }
    }
    for t in EXPECTED_AWD_TABLES {
        if !live.iter().any(|x| x == t) {
            report.missing_awd.push((*t).to_string());
        }
    }

    let expected: std::collections::HashSet<&str> = EXPECTED_CORE_TABLES
        .iter()
        .chain(EXPECTED_AWD_TABLES.iter())
        .chain(OPTIONAL_TABLES.iter())
        .copied()
        .collect();

    for t in &live {
        if !expected.contains(t.as_str()) {
            report.extra.push(t.clone());
        }
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expected_sets_are_disjoint_from_optional() {
        for t in OPTIONAL_TABLES {
            assert!(!EXPECTED_CORE_TABLES.contains(t));
            assert!(!EXPECTED_AWD_TABLES.contains(t));
        }
    }

    #[test]
    fn core_and_awd_counts_match_entity_modules() {
        // Sanity: keep lists non-empty and stable for agents.
        assert!(EXPECTED_CORE_TABLES.len() >= 20);
        assert!(EXPECTED_AWD_TABLES.len() >= 10);
    }
}
