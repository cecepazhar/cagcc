//! Project & Task domain — local-first CRUD + monitoring + GCC sync config.
//!
//! Follows the `notes.rs` vertical-slice conventions: SQLCipher storage,
//! UUIDv7 primary keys, integer `rev` counters, and a `change_log` entry in
//! the same transaction so records are sync-ready. Data is local; `gcc_*`
//! fields carry the optional cloud linkage used by the sync layer.

use crate::db;
use crate::error::{CafError, DbError};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ---------------------------------------------------------------------------
// Records
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectRecord {
    pub id: String,
    pub name: String,
    pub client: String,
    pub status: String,
    pub priority: String,
    pub progress: i32,
    pub team: String,
    pub contract: String,
    pub description: String,
    pub due_date: Option<String>,
    pub gcc_project_id: Option<String>,
    pub rev: i64,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub origin_device_id: String,
    pub owner_profile_id: String,
    pub visibility: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectInput {
    pub id: Option<String>,
    pub name: String,
    pub client: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub progress: Option<i32>,
    pub team: Option<String>,
    pub contract: Option<String>,
    pub description: Option<String>,
    pub due_date: Option<String>,
    pub owner_profile_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskRecord {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub description: String,
    pub status: String,
    pub priority: String,
    pub due_date: Option<String>,
    pub assignee: String,
    pub tags: Vec<String>,
    pub gcc_task_id: Option<String>,
    pub rev: i64,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
    pub origin_device_id: String,
    pub owner_profile_id: String,
    pub visibility: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaskInput {
    pub id: Option<String>,
    pub project_id: String,
    pub title: String,
    pub description: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub due_date: Option<String>,
    pub assignee: Option<String>,
    pub tags: Vec<String>,
    pub owner_profile_id: String,
}

/// Aggregated counts used by the dashboard monitor.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct TaskMonitor {
    pub total_projects: i64,
    pub active_projects: i64,
    pub total_tasks: i64,
    pub todo: i64,
    pub in_progress: i64,
    pub in_review: i64,
    pub done: i64,
    pub blocked: i64,
    pub overdue: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncConfig {
    pub profile_id: String,
    pub gcc_base_url: String,
    pub auto_sync: bool,
    pub sync_interval_min: i32,
    pub last_sync_at: Option<String>,
    pub last_sync_status: String,
    /// Never serialized with the plaintext key; presence only.
    pub has_api_key: bool,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn now_rfc() -> String {
    Utc::now().to_rfc3339()
}

fn device_id() -> String {
    crate::paths::device_id().unwrap_or_else(|_| "device-local".into())
}

fn map_err(e: impl std::fmt::Display) -> CafError {
    CafError::Db(DbError::Generic(e.to_string()))
}

fn append_change_log(
    conn: &rusqlite::Connection,
    entity: &str,
    entity_id: &str,
    rev: i64,
    action: &str,
    payload: &str,
    device_id: &str,
    profile: &str,
    visibility: &str,
) -> Result<(), CafError> {
    let ts = now_rfc();
    conn.execute(
        "INSERT INTO change_log (entity_type, entity_id, rev, action, payload, origin_device_id, owner_profile_id, visibility, timestamp)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        rusqlite::params![
            entity,
            entity_id,
            rev,
            action,
            payload,
            device_id,
            profile,
            visibility,
            ts
        ],
    )
    .map_err(map_err)?;
    Ok(())
}

// ---------------------------------------------------------------------------
// Projects
// ---------------------------------------------------------------------------

pub fn list_projects(caller_profile_id: &str, is_super: bool) -> Result<Vec<ProjectRecord>, CafError> {
    let conn = db::open()?;
    let scope = crate::visibility::sql_scope(is_super);
    let sql = format!(
        "SELECT id, name, client, status, priority, progress, team, contract, description, due_date, gcc_project_id, rev, created_at, updated_at, deleted_at, origin_device_id, owner_profile_id, visibility
         FROM projects WHERE {scope} AND deleted_at IS NULL ORDER BY updated_at DESC"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_err)?;
    let rows: rusqlite::Result<Vec<ProjectRecord>> = if is_super {
        stmt.query_map([], map_project_row).and_then(collect_rows)
    } else {
        stmt.query_map([caller_profile_id], map_project_row).and_then(collect_rows)
    };
    let out = rows.map_err(|e| map_err(e))?;
    Ok(out)
}

fn map_project_row(row: &rusqlite::Row) -> rusqlite::Result<ProjectRecord> {
    Ok(ProjectRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        client: row.get(2)?,
        status: row.get(3)?,
        priority: row.get(4)?,
        progress: row.get(5)?,
        team: row.get(6)?,
        contract: row.get(7)?,
        description: row.get(8)?,
        due_date: row.get(9)?,
        gcc_project_id: row.get(10)?,
        rev: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
        deleted_at: row.get(14)?,
        origin_device_id: row.get(15)?,
        owner_profile_id: row.get(16)?,
        visibility: row.get(17)?,
    })
}

fn collect_rows<T>(rows: rusqlite::Rows) -> rusqlite::Result<Vec<T>> {
    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

pub fn save_project(input: ProjectInput, caller_profile_id: &str) -> Result<ProjectRecord, CafError> {
    let mut conn = db::open()?;
    let tx = conn.transaction().map_err(map_err)?;
    let now = now_rfc();
    let device = device_id();

    let status = input.status.unwrap_or_else(|| "active".into());
    let priority = input.priority.unwrap_or_else(|| "medium".into());
    let progress = input.progress.unwrap_or(0);

    let record: ProjectRecord = if let Some(existing_id) = input.id.clone() {
        let existing: (i64, String, String) = tx
            .query_row(
                "SELECT rev, created_at, owner_profile_id FROM projects WHERE id = ?1 AND deleted_at IS NULL",
                [&existing_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(|e| map_err(format!("project not found: {e}")))?;
        let new_rev = existing.0 + 1;
        tx.execute(
            "UPDATE projects SET name=?1, client=?2, status=?3, priority=?4, progress=?5, team=?6, contract=?7, description=?8, due_date=?9, updated_at=?10 WHERE id=?11",
            rusqlite::params![
                input.name,
                input.client.unwrap_or_default(),
                status,
                priority,
                progress,
                input.team.unwrap_or_default(),
                input.contract.unwrap_or_default(),
                input.description.unwrap_or_default(),
                input.due_date.clone(),
                now,
                existing_id
            ],
        )
        .map_err(map_err)?;
        append_change_log(
            &tx,
            "project",
            &existing_id,
            new_rev,
            "update",
            &serde_json::json!({ "name": input.name }).to_string(),
            &device,
            caller_profile_id,
            "shared",
        )?;
        ProjectRecord {
            id: existing_id,
            name: input.name,
            client: input.client.unwrap_or_default(),
            status,
            priority,
            progress,
            team: input.team.unwrap_or_default(),
            contract: input.contract.unwrap_or_default(),
            description: input.description.unwrap_or_default(),
            due_date: input.due_date,
            gcc_project_id: None,
            rev: new_rev,
            created_at: existing.1,
            updated_at: now,
            deleted_at: None,
            origin_device_id: device,
            owner_profile_id: existing.2,
            visibility: "shared".into(),
        }
    } else {
        let new_id = Uuid::now_v7().to_string();
        tx.execute(
            "INSERT INTO projects (id, name, client, status, priority, progress, team, contract, description, due_date, rev, created_at, updated_at, origin_device_id, owner_profile_id, visibility)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,1,?11,?12,?13,?14,'shared')",
            rusqlite::params![
                new_id,
                input.name,
                input.client.unwrap_or_default(),
                status,
                priority,
                progress,
                input.team.unwrap_or_default(),
                input.contract.unwrap_or_default(),
                input.description.unwrap_or_default(),
                input.due_date.clone(),
                now,
                now,
                device,
                caller_profile_id
            ],
        )
        .map_err(map_err)?;
        append_change_log(
            &tx,
            "project",
            &new_id,
            1,
            "create",
            &serde_json::json!({ "name": input.name }).to_string(),
            &device,
            caller_profile_id,
            "shared",
        )?;
        ProjectRecord {
            id: new_id,
            name: input.name,
            client: input.client.unwrap_or_default(),
            status,
            priority,
            progress,
            team: input.team.unwrap_or_default(),
            contract: input.contract.unwrap_or_default(),
            description: input.description.unwrap_or_default(),
            due_date: input.due_date,
            gcc_project_id: None,
            rev: 1,
            created_at: now.clone(),
            updated_at: now,
            deleted_at: None,
            origin_device_id: device,
            owner_profile_id: caller_profile_id.to_string(),
            visibility: "shared".into(),
        }
    };

    tx.commit().map_err(map_err)?;
    Ok(record)
}

pub fn delete_project(id: &str, caller_profile_id: &str) -> Result<(), CafError> {
    let mut conn = db::open()?;
    let tx = conn.transaction().map_err(map_err)?;
    let now = now_rfc();
    let device = device_id();
    let (rev, visibility, owner): (i64, String, String) = tx
        .query_row(
            "SELECT rev, visibility, owner_profile_id FROM projects WHERE id=?1 AND deleted_at IS NULL",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|e| map_err(format!("project not found: {e}")))?;
    let new_rev = rev + 1;
    tx.execute(
        "UPDATE projects SET deleted_at=?1, rev=?2, updated_at=?3 WHERE id=?4",
        rusqlite::params![now, new_rev, now, id],
    )
    .map_err(map_err)?;
    // Cascade delete tasks (FK ON DELETE CASCADE) — explicit for clarity.
    tx.execute(
        "UPDATE project_tasks SET deleted_at=?1 WHERE project_id=?2",
        rusqlite::params![now, id],
    )
    .map_err(map_err)?;
    append_change_log(&tx, "project", id, new_rev, "delete", "{}", &device, caller_profile_id, &visibility)?;
    tx.commit().map_err(map_err)?;
    let _ = owner;
    Ok(())
}

// ---------------------------------------------------------------------------
// Tasks
// ---------------------------------------------------------------------------

pub fn list_tasks(caller_profile_id: &str, is_super: bool) -> Result<Vec<TaskRecord>, CafError> {
    let conn = db::open()?;
    let scope = crate::visibility::sql_scope(is_super);
    let sql = format!(
        "SELECT id, project_id, title, description, status, priority, due_date, assignee, tags, gcc_task_id, rev, created_at, updated_at, deleted_at, origin_device_id, owner_profile_id, visibility
         FROM project_tasks WHERE {scope} AND deleted_at IS NULL ORDER BY updated_at DESC"
    );
    let mut stmt = conn.prepare(&sql).map_err(map_err)?;
    let rows: rusqlite::Result<Vec<TaskRecord>> = if is_super {
        stmt.query_map([], map_task_row).and_then(collect_rows)
    } else {
        stmt.query_map([caller_profile_id], map_task_row).and_then(collect_rows)
    };
    Ok(rows.map_err(|e| map_err(e))?)
}

fn map_task_row(row: &rusqlite::Row) -> rusqlite::Result<TaskRecord> {
    let tags_str: String = row.get(8)?;
    let tags: Vec<String> = serde_json::from_str(&tags_str).unwrap_or_default();
    Ok(TaskRecord {
        id: row.get(0)?,
        project_id: row.get(1)?,
        title: row.get(2)?,
        description: row.get(3)?,
        status: row.get(4)?,
        priority: row.get(5)?,
        due_date: row.get(6)?,
        assignee: row.get(7)?,
        tags,
        gcc_task_id: row.get(9)?,
        rev: row.get(10)?,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
        deleted_at: row.get(13)?,
        origin_device_id: row.get(14)?,
        owner_profile_id: row.get(15)?,
        visibility: row.get(16)?,
    })
}

pub fn save_task(input: TaskInput, caller_profile_id: &str) -> Result<TaskRecord, CafError> {
    let mut conn = db::open()?;
    let tx = conn.transaction().map_err(map_err)?;
    let now = now_rfc();
    let device = device_id();
    let status = input.status.unwrap_or_else(|| "todo".into());
    let priority = input.priority.unwrap_or_else(|| "medium".into());
    let tags_json = serde_json::to_string(&input.tags).unwrap_or_else(|_| "[]".into());

    let record: TaskRecord = if let Some(existing_id) = input.id.clone() {
        let existing: (i64, String, String) = tx
            .query_row(
                "SELECT rev, created_at, owner_profile_id FROM project_tasks WHERE id=?1 AND deleted_at IS NULL",
                [&existing_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(|e| map_err(format!("task not found: {e}")))?;
        let new_rev = existing.0 + 1;
        tx.execute(
            "UPDATE project_tasks SET title=?1, description=?2, status=?3, priority=?4, due_date=?5, assignee=?6, tags=?7, updated_at=?8 WHERE id=?9",
            rusqlite::params![
                input.title,
                input.description.unwrap_or_default(),
                status,
                priority,
                input.due_date.clone(),
                input.assignee.unwrap_or_default(),
                tags_json,
                now,
                existing_id
            ],
        )
        .map_err(map_err)?;
        append_change_log(
            &tx,
            "task",
            &existing_id,
            new_rev,
            "update",
            &serde_json::json!({ "title": input.title, "status" }).to_string(),
            &device,
            caller_profile_id,
            "shared",
        )?;
        TaskRecord {
            id: existing_id,
            project_id: input.project_id,
            title: input.title,
            description: input.description.unwrap_or_default(),
            status,
            priority,
            due_date: input.due_date,
            assignee: input.assignee.unwrap_or_default(),
            tags: input.tags.clone(),
            gcc_task_id: None,
            rev: new_rev,
            created_at: existing.1,
            updated_at: now,
            deleted_at: None,
            origin_device_id: device,
            owner_profile_id: existing.2,
            visibility: "shared".into(),
        }
    } else {
        let new_id = Uuid::now_v7().to_string();
        tx.execute(
            "INSERT INTO project_tasks (id, project_id, title, description, status, priority, due_date, assignee, tags, rev, created_at, updated_at, origin_device_id, owner_profile_id, visibility)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,1,?10,?11,?12,?13,'shared')",
            rusqlite::params![
                new_id,
                input.project_id,
                input.title,
                input.description.unwrap_or_default(),
                status,
                priority,
                input.due_date.clone(),
                input.assignee.unwrap_or_default(),
                tags_json,
                now,
                now,
                device,
                caller_profile_id
            ],
        )
        .map_err(map_err)?;
        append_change_log(
            &tx,
            "task",
            &new_id,
            1,
            "create",
            &serde_json::json!({ "title": input.title, "project_id": input.project_id }).to_string(),
            &device,
            caller_profile_id,
            "shared",
        )?;
        TaskRecord {
            id: new_id,
            project_id: input.project_id,
            title: input.title,
            description: input.description.unwrap_or_default(),
            status,
            priority,
            due_date: input.due_date,
            assignee: input.assignee.unwrap_or_default(),
            tags: input.tags.clone(),
            gcc_task_id: None,
            rev: 1,
            created_at: now.clone(),
            updated_at: now,
            deleted_at: None,
            origin_device_id: device,
            owner_profile_id: caller_profile_id.to_string(),
            visibility: "shared".into(),
        }
    };

    tx.commit().map_err(map_err)?;
    Ok(record)
}

pub fn delete_task(id: &str, caller_profile_id: &str) -> Result<(), CafError> {
    let mut conn = db::open()?;
    let tx = conn.transaction().map_err(map_err)?;
    let now = now_rfc();
    let device = device_id();
    let (rev, visibility, owner): (i64, String, String) = tx
        .query_row(
            "SELECT rev, visibility, owner_profile_id FROM project_tasks WHERE id=?1 AND deleted_at IS NULL",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|e| map_err(format!("task not found: {e}")))?;
    let new_rev = rev + 1;
    tx.execute(
        "UPDATE project_tasks SET deleted_at=?1, rev=?2, updated_at=?3 WHERE id=?4",
        rusqlite::params![now, new_rev, now, id],
    )
    .map_err(map_err)?;
    append_change_log(&tx, "task", id, new_rev, "delete", "{}", &device, caller_profile_id, &visibility)?;
    tx.commit().map_err(map_err)?;
    let _ = owner;
    Ok(())
}

/// Dashboard monitor: aggregate task counts by status + overdue.
pub fn task_monitor(caller_profile_id: &str, is_super: bool) -> Result<TaskMonitor, CafError> {
    let conn = db::open()?;
    let scope = crate::visibility::sql_scope(is_super);
    let m = TaskMonitor::default();

    let project_total: i64 = if is_super {
        conn.query_row(
            &format!("SELECT count(*) FROM projects WHERE {scope} AND deleted_at IS NULL"),
            [],
            |r| r.get(0),
        )
    } else {
        conn.query_row(
            &format!("SELECT count(*) FROM projects WHERE {scope} AND deleted_at IS NULL"),
            [caller_profile_id],
            |r| r.get(0),
        )
    }
    .map_err(|e| map_err(e))?;

    let active: i64 = if is_super {
        conn.query_row(
            &format!("SELECT count(*) FROM projects WHERE {scope} AND deleted_at IS NULL AND status IN ('active','development','testing')"),
            [],
            |r| r.get(0),
        )
    } else {
        conn.query_row(
            &format!("SELECT count(*) FROM projects WHERE {scope} AND deleted_at IS NULL AND status IN ('active','development','testing')"),
            [caller_profile_id],
            |r| r.get(0),
        )
    }
    .map_err(|e| map_err(e))?;

    m.total_projects = project_total;
    m.active_projects = active;

    // Task status counts.
    let count_by = |status: &str| -> Result<i64, CafError> {
        let sql = format!(
            "SELECT count(*) FROM project_tasks WHERE {scope} AND deleted_at IS NULL AND status=?1",
            scope
        );
        if is_super {
            conn.query_row(&sql, [status], |r| r.get(0)).map_err(|e| map_err(e))
        } else {
            conn.query_row(&sql, [caller_profile_id, status], |r| r.get(0))
                .map_err(|e| map_err(e))
        }
    };
    // NOTE: visibility scope binds owner_profile_id; for super the extra bind
    // must be absent. The closure above binds [status] for super — but the
    // super query has no owner placeholder, so only status is bound. Good.

    m.todo = count_by("todo")?;
    m.in_progress = count_by("in_progress")?;
    m.in_review = count_by("in_review")?;
    m.done = count_by("done")?;
    m.blocked = count_by("blocked")?;
    m.total_tasks = m.todo + m.in_progress + m.in_review + m.done + m.blocked;

    // Overdue: due_date before today and not done.
    let today = Utc::now().format("%Y-%m-%d").to_string();
    let overdue_sql = format!(
        "SELECT count(*) FROM project_tasks WHERE {scope} AND deleted_at IS NULL AND status != 'done' AND due_date IS NOT NULL AND due_date < ?1",
        scope
    );
    m.overdue = if is_super {
        // No owner placeholder; bind only the date. But scope has no ? for super.
        conn.query_row(&overdue_sql, [today.as_str()], |r| r.get(0)).map_err(|e| map_err(e))
    } else {
        // For owner scope, the scope clause binds caller_profile_id first, then date.
        conn.query_row(&overdue_sql, [caller_profile_id, today.as_str()], |r| r.get(0))
            .map_err(|e| map_err(e))
    }?;

    Ok(m)
}

// ---------------------------------------------------------------------------
// Sync config
// ---------------------------------------------------------------------------

pub fn get_sync_config(profile_id: &str) -> Result<SyncConfig, CafError> {
    let conn = db::open()?;
    let row: Result<(String, String, i64, i64, Option<String>, String, Option<String>), _> = conn
        .query_row(
            "SELECT profile_id, gcc_base_url, auto_sync, sync_interval_min, last_sync_at, last_sync_status, gcc_api_key_enc FROM project_sync_config WHERE profile_id=?1",
            [profile_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
        );
    match row {
        Ok(r) => Ok(SyncConfig {
            profile_id: r.0,
            gcc_base_url: r.1,
            auto_sync: r.2 != 0,
            sync_interval_min: r.3,
            last_sync_at: r.4,
            last_sync_status: r.5,
            has_api_key: r.6.is_some(),
        }),
        Err(_) => Ok(SyncConfig {
            profile_id: profile_id.to_string(),
            gcc_base_url: "https://gcc.fathforce.com".into(),
            auto_sync: false,
            sync_interval_min: 15,
            last_sync_at: None,
            last_sync_status: String::new(),
            has_api_key: false,
        }),
    }
}

pub fn save_sync_config(
    profile_id: &str,
    base_url: &str,
    auto_sync: bool,
    interval_min: i32,
) -> Result<SyncConfig, CafError> {
    let mut conn = db::open()?;
    let now = now_rfc();
    let device = device_id();
    conn.execute(
        "INSERT INTO project_sync_config (profile_id, gcc_base_url, auto_sync, sync_interval_min, updated_at)
         VALUES (?1,?2,?3,?4,?5)
         ON CONFLICT(profile_id) DO UPDATE SET gcc_base_url=?2, auto_sync=?3, sync_interval_min=?4, updated_at=?5",
        rusqlite::params![profile_id, base_url, auto_sync as i64, interval_min as i64, now],
    )
    .map_err(map_err)?;
    let device2 = device.clone();
    let _ = device2;
    append_change_log(
        &conn,
        "project_sync_config",
        profile_id,
        1,
        "update",
        &serde_json::json!({ "gcc_base_url": base_url, "auto_sync" }).to_string(),
        &device,
        profile_id,
        "shared",
    )?;
    let cfg = get_sync_config(profile_id)?;
    Ok(cfg)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_task_lifecycle() {
        let _guard = crate::test_support::isolated_data_dir("project_task_test");
        let _key = crate::vault::ensure_unlocked_key().expect("vault key");

        let owner = "user-1";

        // Create a project
        let proj = save_project(
            ProjectInput {
                id: None,
                name: "FathStore Native".into(),
                client: Some("Fathforce Solo".into()),
                status: Some("testing".into()),
                priority: Some("high".into()),
                progress: Some(95),
                team: Some("Rust Squad".into()),
                contract: Some("Commercial".into()),
                description: None,
                due_date: Some("2026-12-31".into()),
                owner_profile_id: owner.into(),
            },
            owner,
        )
        .expect("save project");
        assert_eq!(proj.rev, 1);

        let listed = list_projects(owner, false).expect("list projects");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "FathStore Native");

        // Create a task on that project
        let task = save_task(
            TaskInput {
                id: None,
                project_id: proj.id.clone(),
                title: "Deploy to Coolify".into(),
                description: Some("Rebuild + restart service".into()),
                status: Some("in_progress".into()),
                priority: Some("high".into()),
                due_date: Some("2026-11-20".into()),
                assignee: Some("qa-agent".into()),
                tags: vec!["deploy".into()],
                owner_profile_id: owner.into(),
            },
            owner,
        )
        .expect("save task");
        assert_eq!(task.rev, 1);
        assert_eq!(task.project_id, proj.id);

        let tasks = list_tasks(owner, false).expect("list tasks");
        assert_eq!(tasks.len(), 1);
        assert_eq!(tasks[0].status, "in_progress");

        // Monitor aggregates
        let m = task_monitor(owner, false).expect("monitor");
        assert_eq!(m.total_projects, 1);
        assert_eq!(m.active_projects, 1);
        assert_eq!(m.total_tasks, 1);
        assert_eq!(m.in_progress, 1);

        // Sync config
        let cfg = save_sync_config(owner, "https://gcc.fathforce.com", true, 10).expect("sync cfg");
        assert_eq!(cfg.gcc_base_url, "https://gcc.fathforce.com");
        assert!(cfg.auto_sync);
        assert_eq!(cfg.sync_interval_min, 10);
        let got = get_sync_config(owner).expect("get cfg");
        assert!(got.auto_sync);

        // Delete project cascades to task
        delete_project(&proj.id, owner).expect("delete project");
        let after = list_projects(owner, false).expect("list after delete");
        assert!(after.is_empty());
    }

    #[test]
    fn sync_config_defaults_when_absent() {
        let _guard = crate::test_support::isolated_data_dir("sync_cfg_default_test");
        let _key = crate::vault::ensure_unlocked_key().expect("vault key");
        let cfg = get_sync_config("user-x").expect("get cfg");
        assert!(!cfg.auto_sync);
        assert_eq!(cfg.gcc_base_url, "https://gcc.fathforce.com");
        assert!(!cfg.has_api_key);
    }
}
