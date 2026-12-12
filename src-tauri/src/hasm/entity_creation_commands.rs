//! SEQ-08 commands for workspace scaffolding and entity creation.

use crate::hasm::definitions::{Experience, Fact, Link, Person};
use crate::hasm::types::{
    CreateExperienceRequest, CreateFactRequest, CreateLinkRequest, CreatePersonRequest,
    EntityCreationPayload, WorkspacePathPayload,
};
use log::{info, warn};
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use uuid::Uuid;

const WORKSPACE_TIMEOUT: Duration = Duration::from_millis(3000);
const ENTITY_TIMEOUT: Duration = Duration::from_millis(5000);
const LOCK_DIRECTORY: &str = ".hasm";
const LOCK_FILENAME: &str = "lock";

/// [REQ-08-002][REQ-08-100][REQ-01-RULE-008][REQ-02-FUNC-107] Scaffolds a new `.hasm` workspace: entity
/// directories, SQLite schema with the `link` JSON-array column, and the
/// `.hasm/lock` file recording the current PID, rolling back artifacts on
/// scaffolding failure. The REQ-08-100 3,000 ms SLA is monitored as a logged
/// warning; the hard IPC timeout is enforced by the frontend (REQ-01-RULE-005),
/// so a slow but fully scaffolded workspace is kept instead of rolled back.
#[tauri::command]
pub fn create_hasm_workspace(target_directory_path: String) -> Result<WorkspacePathPayload, String> {
    create_hasm_workspace_from(target_directory_path, Instant::now())
}

// [REQ-08-100] Scaffolding body with an injectable SLA clock so tests can prove
// an exhausted budget degrades to a warning instead of destroying the completed
// workspace (SEQ-MD-08 creation and SEQ-MD-06 folder repair both rely on this).
fn create_hasm_workspace_from(target_directory_path: String, started: Instant) -> Result<WorkspacePathPayload, String> {
    let root = PathBuf::from(target_directory_path.trim());
    let mut created_root = false;

    if target_directory_path.trim().is_empty() {
        return Err("ERR_WORKSPACE_CREATION_FAILED: Empty target path".to_string());
    }

    let result = (|| -> Result<(), String> {
        if root.exists() {
            if !root.is_dir() {
                return Err("ERR_WORKSPACE_CREATION_FAILED: Target path exists and is not a directory".to_string());
            }
            let is_empty = fs::read_dir(&root)
                .map_err(|error| format!("ERR_WORKSPACE_CREATION_FAILED: {error}"))?
                .next()
                .is_none();
            if !is_empty {
                return Err("ERR_WORKSPACE_CREATION_FAILED: Target directory is not empty".to_string());
            }
        } else {
            fs::create_dir_all(&root)
                .map_err(|error| format!("ERR_WORKSPACE_CREATION_FAILED: {error}"))?;
            created_root = true;
        }

        for entity_type in ["PERSON", "EXPERIENCE", "FACT", "LINK"] {
            fs::create_dir_all(root.join(entity_type))
                .map_err(|error| format!("ERR_WORKSPACE_CREATION_FAILED: {error}"))?;
        }

        let lock_dir = root.join(LOCK_DIRECTORY);
        fs::create_dir_all(&lock_dir).map_err(|error| format!("ERR_WORKSPACE_CREATION_FAILED: {error}"))?;
        fs::write(lock_dir.join(LOCK_FILENAME), std::process::id().to_string())
            .map_err(|error| format!("ERR_WORKSPACE_CREATION_FAILED: {error}"))?;

        let db_path = root.join("hasm.db");
        let connection = Connection::open(&db_path)
            .map_err(|error| format!("ERR_WORKSPACE_CREATION_FAILED: {error}"))?;
        ensure_schema(&connection)?;

        // Close the schema connection before copying the SQLite snapshot on Windows.
        drop(connection);
        fs::copy(&db_path, root.join("main.db"))
            .map_err(|error| format!("ERR_WORKSPACE_CREATION_FAILED: {error}"))?;
        Ok(())
    })();

    if let Err(error) = result {
        if created_root {
            let _ = fs::remove_dir_all(&root);
        } else {
            cleanup_workspace_artifacts(&root);
        }
        warn!("[SEQ-MD-08][WORKSPACE] failed to scaffold workspace: {error}");
        return Err(error);
    }

    // [REQ-08-100] An SLA breach on a slow disk is observability-only: every
    // artifact is already durably written, so rolling back here would turn
    // filesystem latency into data loss (seen as flaky CI timeouts).
    if started.elapsed() > WORKSPACE_TIMEOUT {
        warn!(
            "[SEQ-MD-08][WORKSPACE] scaffolding exceeded the {} ms SLA (took {} ms)",
            WORKSPACE_TIMEOUT.as_millis(),
            started.elapsed().as_millis()
        );
    }

    info!("[SEQ-MD-08][WORKSPACE] workspace scaffolded successfully");
    Ok(WorkspacePathPayload {
        path: root.to_string_lossy().to_string(),
    })
}

fn cleanup_workspace_artifacts(root: &Path) {
    for artifact in ["PERSON", "EXPERIENCE", "FACT", "LINK", ".hasm", "hasm.db", "main.db"] {
        let path = root.join(artifact);
        if path.is_dir() {
            let _ = fs::remove_dir_all(path);
        } else {
            let _ = fs::remove_file(path);
        }
    }
}

/// [REQ-08-010][REQ-08-015][REQ-08-016][REQ-08-020][REQ-08-101] Creates a PERSON entity
/// (optionally with its Life EXPERIENCE and birth-date FACT) after domain
/// validation of the name, security level, and external URL array.
#[tauri::command]
pub fn create_person(path: String, payload: CreatePersonRequest) -> Result<EntityCreationPayload, String> {
    let started = Instant::now();
    let root = workspace_root(&path)?;
    let person_id = Uuid::new_v4();
    let result = create_person_with_id(&root, payload, person_id, started);
    match &result {
        Ok(_) => info!("[SEQ-MD-08][PERSON] person and requested life entities created"),
        Err(error) => warn!("[SEQ-MD-08][PERSON] creation failed: {error}"),
    }
    result
}

/// [REQ-08-011][REQ-08-016][REQ-08-020][REQ-08-101] Creates an EXPERIENCE
/// [REQ-08-023] Entity with optional parent and existing FACT bindings; domain validation (non-empty name,
/// valid external URLs) must pass before the SQLite insert and file scaffold.
#[tauri::command]
pub fn create_experience(path: String, payload: CreateExperienceRequest) -> Result<EntityCreationPayload, String> {
    let started = Instant::now();
    let root = workspace_root(&path)?;
    let experience_id = Uuid::new_v4();

    let mut experience = Experience {
        link: payload.link.clone(),
        experience_id,
        person_id: Uuid::nil(),
        experience_name: payload.experience_name.clone(),
        experience_description_path: Experience::default_markdown_path(&experience_id),
        parent_experience_ids: payload.parent_experience_ids.clone(),
        link_ids: Vec::new(),
        markdown: String::new(),
        markdown_path: String::new(),
    };
    experience.verify(payload.security_level)?;

    let mut connection = open_workspace_connection(&root)?;
    let transaction = connection.transaction().map_err(|error| format!("ERR_ENTITY_CREATE_FAILED: {error}"))?;
    experience.markdown = markdown_template(
        "EXPERIENCE",
        &payload.experience_name,
        &payload.experience_description,
        &[
            (
                "Parent EXPERIENCES",
                markdown_entity_names(&transaction, "EXPERIENCE", &payload.parent_experience_ids)?,
            ),
            (
                "Belonging FACTs",
                markdown_entity_names(&transaction, "FACT", &payload.fact_ids)?,
            ),
            ("Security level", payload.security_level.to_string()),
            ("External URLs", markdown_list(&payload.link)),
        ],
    );
    let mut created_dirs = Vec::new();

    if let Err(error) = (|| -> Result<(), String> {
        let mut memberships = Vec::new();
        for fact_id in &payload.fact_ids {
            let stored = transaction.query_row(
                "SELECT experience_ids FROM fact WHERE fact_id = ?1",
                [fact_id.to_string()], |row| row.get::<_, String>(0),
            ).optional().map_err(|error| format!("ERR_ENTITY_CREATE_FAILED: {error}"))?
                .ok_or_else(|| format!("ERR_ENTITY_CREATE_FAILED: FACT {fact_id} no longer exists"))?;
            let mut ids: Vec<Uuid> = serde_json::from_str(&stored)
                .map_err(|error| format!("ERR_ENTITY_CREATE_FAILED: Invalid FACT experience_ids: {error}"))?;
            if !ids.contains(&experience_id) {
                ids.push(experience_id);
            }
            memberships.push((*fact_id, ids));
        }
        insert_experience(&transaction, &experience)?;
        for (fact_id, ids) in memberships {
            transaction.execute(
                "UPDATE fact SET experience_ids = ?1 WHERE fact_id = ?2",
                params![serde_json::to_string(&ids).map_err(|error| format!("ERR_ENTITY_CREATE_FAILED: {error}"))?,
                    fact_id.to_string()],
            ).map_err(|error| format!("ERR_ENTITY_CREATE_FAILED: {error}"))?;
        }
        created_dirs.push(root.join("EXPERIENCE").join(experience_id.to_string()));
        scaffold_entity_files(&root, "EXPERIENCE", &experience_id, &experience.markdown)?;
        ensure_within(started, ENTITY_TIMEOUT, "ERR_ENTITY_CREATE_TIMEOUT")?;
        Ok(())
    })() {
        rollback_and_cleanup(transaction, &created_dirs);
        warn!("[SEQ-MD-08][EXPERIENCE] creation or FACT binding failed: {error}");
        return Err(error);
    }

    if let Err(error) = transaction.commit() {
        cleanup_entity_directories(&created_dirs);
        warn!("[SEQ-MD-08][EXPERIENCE] creation transaction commit failed: {error}");
        return Err(format!("ERR_ENTITY_CREATE_FAILED: {error}"));
    }
    info!("[SEQ-MD-08][EXPERIENCE] created with requested parent and FACT bindings");
    Ok(EntityCreationPayload {
        entity_type: "EXPERIENCE".to_string(),
        entity_id: experience_id,
        target_dir_path: root.join("EXPERIENCE").join(experience_id.to_string()).to_string_lossy().to_string(),
        created_at_ms: now_ms(),
    })
}

/// [REQ-08-012][REQ-08-016][REQ-08-020][REQ-08-101] Creates
/// a FACT entity with optional EXPERIENCE bindings; validation enforces a
/// non-empty name, chronological start/end times, and valid external URLs.
#[tauri::command]
pub fn create_fact(path: String, payload: CreateFactRequest) -> Result<EntityCreationPayload, String> {
    let started = Instant::now();
    let root = workspace_root(&path)?;
    create_fact_with_id(&root, payload, Uuid::new_v4(), started)
}

/// [REQ-08-013][REQ-08-016][REQ-08-020][REQ-08-101][REQ-08-102] Creates a LINK entity
/// after rejecting self-loop endpoints, verifying both endpoint entities exist
/// in storage, and validating the relationship type and external URL array.
#[tauri::command]
pub fn create_link(path: String, payload: CreateLinkRequest) -> Result<EntityCreationPayload, String> {
    let started = Instant::now();
    let root = workspace_root(&path)?;
    let link_id = Uuid::new_v4();

    let mut link = Link {
        link: payload.link.clone(),
        link_id,
        link_name: payload.link_type.clone(),
        link_type: payload.link_type.clone(),
        link_description_path: Link::default_markdown_path(&link_id),
        related_ids: vec![payload.origin_entity_id, payload.target_entity_id],
        markdown: String::new(),
        markdown_path: String::new(),
    };
    link.verify()?;
    if !(0..=5).contains(&payload.security_level) {
        return Err("EntityValidationError::InvalidSecurityLevel".to_string());
    }

    let mut connection = open_workspace_connection(&root)?;
    let transaction = connection.transaction().map_err(|error| format!("ERR_ENTITY_CREATE_FAILED: {error}"))?;

    if !entity_exists(&transaction, &payload.origin_entity_type, payload.origin_entity_id)?
        || !entity_exists(&transaction, &payload.target_entity_type, payload.target_entity_id)?
    {
        return Err("OrphanLinkError".to_string());
    }
    let origin_name = markdown_entity_name(
        &transaction,
        &payload.origin_entity_type,
        &payload.origin_entity_id,
    )?;
    let target_name = markdown_entity_name(
        &transaction,
        &payload.target_entity_type,
        &payload.target_entity_id,
    )?;
    link.markdown = markdown_template(
        "LINK",
        &payload.link_type,
        &payload.link_description,
        &[
            ("Relationship type", payload.link_type.clone()),
            ("Origin", format!("{}: {origin_name}", payload.origin_entity_type)),
            ("Target", format!("{}: {target_name}", payload.target_entity_type)),
            ("Security level", payload.security_level.to_string()),
            ("External URLs", markdown_list(&payload.link)),
        ],
    );

    let mut created_dirs = Vec::new();
    if let Err(error) = (|| -> Result<(), String> {
        insert_link(&transaction, &link)?;
        scaffold_entity_files(&root, "LINK", &link_id, &link.markdown)?;
        created_dirs.push(root.join("LINK").join(link_id.to_string()));
        ensure_within(started, ENTITY_TIMEOUT, "ERR_ENTITY_CREATE_TIMEOUT")?;
        Ok(())
    })() {
        rollback_and_cleanup(transaction, &created_dirs);
        return Err(error);
    }

    transaction
        .commit()
        .map_err(|error| format!("ERR_ENTITY_CREATE_FAILED: {error}"))?;

    Ok(EntityCreationPayload {
        entity_type: "LINK".to_string(),
        entity_id: link_id,
        target_dir_path: root.join("LINK").join(link_id.to_string()).to_string_lossy().to_string(),
        created_at_ms: now_ms(),
    })
}

fn create_person_with_id(
    root: &Path,
    payload: CreatePersonRequest,
    person_id: Uuid,
    started: Instant,
) -> Result<EntityCreationPayload, String> {
    if let Some(date) = payload.birth_date.as_deref() {
        validate_birth_date(date)?;
        if !payload.create_life_experience {
            return Err("ERR_ENTITY_CREATE_FAILED: Birth date requires a Life EXPERIENCE".to_string());
        }
    }
    let person = Person {
        link: payload.link.clone(),
        person_id,
        person_name: payload.person_name.clone(),
        person_description_path: Person::default_markdown_path(&person_id),
        birthday: payload.birth_date.clone().unwrap_or_default(),
        die: String::new(),
        link_ids: Vec::new(),
        markdown: markdown_template(
            "PERSON",
            &payload.person_name,
            &payload.person_description,
            &[
                (
                    "Birth date",
                    payload
                        .birth_date
                        .clone()
                        .unwrap_or_else(|| "Not set".to_string()),
                ),
                (
                    "Life EXPERIENCE",
                    if payload.create_life_experience {
                        "Created"
                    } else {
                        "Not created"
                    }
                    .to_string(),
                ),
                ("Security level", payload.security_level.to_string()),
                ("External URLs", markdown_list(&payload.link)),
            ],
        ),
        markdown_path: String::new(),
    };
    person.verify(payload.security_level)?;

    let mut connection = open_workspace_connection(root)?;
    let transaction = connection
        .transaction()
        .map_err(|error| format!("ERR_ENTITY_CREATE_FAILED: {error}"))?;

    let mut created_dirs = Vec::new();
    if let Err(error) = (|| -> Result<(), String> {
        insert_person(&transaction, &person)?;
        created_dirs.push(root.join("PERSON").join(person_id.to_string()));
        scaffold_entity_files(root, "PERSON", &person_id, &person.markdown)?;

        if payload.create_life_experience {
            let root_experience_id = Uuid::new_v4();
            let experience_name = if payload.birth_date.is_some() {
                format!("{} Life", payload.person_name.trim())
            } else {
                format!("{} Root Experience", payload.person_name.trim())
            };
            let root_experience = Experience {
                link: Vec::new(),
                experience_id: root_experience_id,
                person_id,
                experience_name: experience_name.clone(),
                experience_description_path: Experience::default_markdown_path(&root_experience_id),
                parent_experience_ids: Vec::new(),
                link_ids: Vec::new(),
                markdown: markdown_template(
                    "EXPERIENCE",
                    &experience_name,
                    "Auto-generated root stream.",
                    &[
                        ("Owner PERSON", format!("PERSON: {}", payload.person_name.trim())),
                        ("Parent EXPERIENCES", "None".to_string()),
                        ("Security level", payload.security_level.to_string()),
                        ("External URLs", "None".to_string()),
                    ],
                ),
                markdown_path: String::new(),
            };
            insert_experience(&transaction, &root_experience)?;
            created_dirs.push(root.join("EXPERIENCE").join(root_experience_id.to_string()));
            scaffold_entity_files(root, "EXPERIENCE", &root_experience_id, &root_experience.markdown)?;

            // SEQ-MD-08: bootstrap the birth event in the same transaction as its owner and life stream.
            if let Some(date) = payload.birth_date.as_deref() {
                let fact_id = Uuid::new_v4();
                let fact_name = format!("{} Birth date", payload.person_name.trim());
                let fact = Fact {
                    link: Vec::new(),
                    fact_id,
                    fact_name: fact_name.clone(),
                    occurred_at: date.to_string(),
                    end_time: date.to_string(),
                    fact_description_path: Fact::default_markdown_path(&fact_id),
                    experience_ids: vec![root_experience_id],
                    person_ids: vec![person_id],
                    link_ids: Vec::new(),
                    markdown: markdown_template(
                        "FACT",
                        &fact_name,
                        date,
                        &[
                            ("Start time", date.to_string()),
                            ("End time", date.to_string()),
                            (
                                "Belonging EXPERIENCES",
                                format!("EXPERIENCE: {experience_name}"),
                            ),
                            ("PERSONs", format!("PERSON: {}", payload.person_name.trim())),
                            ("Security level", payload.security_level.to_string()),
                            ("External URLs", "None".to_string()),
                        ],
                    ),
                    markdown_path: String::new(),
                };
                fact.verify(Some(date), None, payload.security_level)?;
                insert_fact(&transaction, &fact)?;
                created_dirs.push(root.join("FACT").join(fact_id.to_string()));
                scaffold_entity_files(root, "FACT", &fact_id, &fact.markdown)?;
            }
        }

        ensure_within(started, ENTITY_TIMEOUT, "ERR_ENTITY_CREATE_TIMEOUT")?;
        Ok(())
    })() {
        rollback_and_cleanup(transaction, &created_dirs);
        return Err(error);
    }

    if let Err(error) = transaction.commit() {
        cleanup_entity_directories(&created_dirs);
        return Err(format!("ERR_ENTITY_CREATE_FAILED: {error}"));
    }

    Ok(EntityCreationPayload {
        entity_type: "PERSON".to_string(),
        entity_id: person_id,
        target_dir_path: root
            .join("PERSON")
            .join(person_id.to_string())
            .to_string_lossy()
            .to_string(),
        created_at_ms: now_ms(),
    })
}

/// [REQ-08-015][REQ-04-RULE-030] Shared validation for bootstrap and converted FACT calendar dates.
pub(super) fn validate_birth_date(date: &str) -> Result<(), String> {
    let invalid = || "ERR_INVALID_BIRTH_DATE: Enter a valid birth date (YYYY-MM-DD)".to_string();
    let bytes = date.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-'
        || !bytes.iter().enumerate().all(|(index, value)| index == 4 || index == 7 || value.is_ascii_digit())
    {
        return Err(invalid());
    }
    let year: u32 = date[..4].parse().map_err(|_| invalid())?;
    let month: u32 = date[5..7].parse().map_err(|_| invalid())?;
    let day: u32 = date[8..].parse().map_err(|_| invalid())?;
    let days = match month {
        4 | 6 | 9 | 11 => 30,
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        _ => return Err(invalid()),
    };
    if year == 0 || day == 0 || day > days {
        return Err(invalid());
    }
    Ok(())
}

fn create_fact_with_id(
    root: &Path,
    payload: CreateFactRequest,
    fact_id: Uuid,
    started: Instant,
) -> Result<EntityCreationPayload, String> {
    let occurred_at = payload.start_time.clone().unwrap_or_default();
    let mut fact = Fact {
        link: payload.link.clone(),
        fact_id,
        fact_name: payload.fact_name.clone(),
        occurred_at,
        end_time: payload.end_time.clone().or(payload.start_time.clone()).unwrap_or_default(),
        fact_description_path: Fact::default_markdown_path(&fact_id),
        experience_ids: payload.experience_ids.clone(),
        person_ids: Vec::new(),
        link_ids: Vec::new(),
        markdown: String::new(),
        markdown_path: String::new(),
    };
    fact.verify(
        payload.start_time.as_deref(),
        payload.end_time.as_deref(),
        payload.security_level,
    )?;
    fact.verify_interval()?;

    let mut connection = open_workspace_connection(root)?;
    let transaction = connection
        .transaction()
        .map_err(|error| format!("ERR_ENTITY_CREATE_FAILED: {error}"))?;
    fact.markdown = markdown_template(
        "FACT",
        &payload.fact_name,
        &payload.fact_description,
        &[
            (
                "Start time",
                payload
                    .start_time
                    .as_deref()
                    .unwrap_or("Not set")
                    .to_string(),
            ),
            (
                "End time",
                payload.end_time.as_deref().or(payload.start_time.as_deref()).unwrap_or("Not set").to_string(),
            ),
            (
                "Belonging EXPERIENCES",
                markdown_entity_names(&transaction, "EXPERIENCE", &payload.experience_ids)?,
            ),
            ("Security level", payload.security_level.to_string()),
            ("External URLs", markdown_list(&payload.link)),
        ],
    );

    let mut created_dirs = Vec::new();
    if let Err(error) = (|| -> Result<(), String> {
        insert_fact(&transaction, &fact)?;
        scaffold_entity_files(root, "FACT", &fact_id, &fact.markdown)?;
        created_dirs.push(root.join("FACT").join(fact_id.to_string()));
        ensure_within(started, ENTITY_TIMEOUT, "ERR_ENTITY_CREATE_TIMEOUT")?;
        Ok(())
    })() {
        rollback_and_cleanup(transaction, &created_dirs);
        return Err(error);
    }

    transaction
        .commit()
        .map_err(|error| format!("ERR_ENTITY_CREATE_FAILED: {error}"))?;

    Ok(EntityCreationPayload {
        entity_type: "FACT".to_string(),
        entity_id: fact_id,
        target_dir_path: root.join("FACT").join(fact_id.to_string()).to_string_lossy().to_string(),
        created_at_ms: now_ms(),
    })
}

fn workspace_root(path: &str) -> Result<PathBuf, String> {
    let root = PathBuf::from(path);
    if !root.is_dir() {
        return Err(format!("Workspace directory does not exist: {path}"));
    }
    for entity_type in ["PERSON", "EXPERIENCE", "FACT", "LINK"] {
        if !root.join(entity_type).is_dir() {
            return Err(format!("Workspace missing entity folder: {entity_type}"));
        }
    }
    Ok(root)
}

fn open_workspace_connection(root: &Path) -> Result<Connection, String> {
    let db_path = if root.join("main.db").is_file() {
        root.join("main.db")
    } else {
        root.join("hasm.db")
    };
    let connection = Connection::open(db_path).map_err(|error| error.to_string())?;
    ensure_schema(&connection)?;
    Ok(connection)
}

fn ensure_schema(connection: &Connection) -> Result<(), String> {
    connection.execute_batch("PRAGMA foreign_keys = ON;").map_err(|error| error.to_string())?;
    crate::hasm::service::ensure_schema(connection)
}

fn rollback_and_cleanup(transaction: Transaction<'_>, created_dirs: &[PathBuf]) {
    if let Err(error) = transaction.rollback() {
        warn!("[SEQ-MD-08][ROLLBACK] database rollback failed: {error}");
    }
    cleanup_entity_directories(created_dirs);
}

fn cleanup_entity_directories(created_dirs: &[PathBuf]) {
    for path in created_dirs.iter().rev() {
        if let Err(error) = fs::remove_dir_all(path) {
            if error.kind() != std::io::ErrorKind::NotFound {
                warn!("[SEQ-MD-08][ROLLBACK] entity directory cleanup failed: {error}");
            }
        }
    }
}

fn insert_person(transaction: &Transaction<'_>, person: &Person) -> Result<(), String> {
    crate::hasm::definitions::validate_external_links(&person.link)?;
    transaction
        .execute(
            "INSERT INTO person (person_id, person_name, person_description_path, birthday, die, link_ids, link)
             VALUES (?1, ?2, ?3, ?4, '', '[]', ?5)",
            params![
                person.person_id.to_string(),
                person.person_name,
                person.person_description_path,
                person.birthday,
                serde_json::to_string(&person.link).map_err(|error| error.to_string())?,
            ],
        )
        .map_err(|error| format!("ERR_ENTITY_CREATE_FAILED: {error}"))?;
    Ok(())
}

fn insert_experience(transaction: &Transaction<'_>, experience: &Experience) -> Result<(), String> {
    crate::hasm::definitions::validate_external_links(&experience.link)?;
    transaction
        .execute(
            "INSERT INTO experience (experience_id, person_id, experience_name, experience_description_path, parent_experience_ids, link_ids, link)
             VALUES (?1, ?2, ?3, ?4, ?5, '[]', ?6)",
            params![
                experience.experience_id.to_string(),
                experience.person_id.to_string(),
                experience.experience_name,
                experience.experience_description_path,
                serde_json::to_string(&experience.parent_experience_ids).map_err(|error| error.to_string())?,
                serde_json::to_string(&experience.link).map_err(|error| error.to_string())?,
            ],
        )
        .map_err(|error| format!("ERR_ENTITY_CREATE_FAILED: {error}"))?;
    Ok(())
}

fn insert_fact(transaction: &Transaction<'_>, fact: &Fact) -> Result<(), String> {
    crate::hasm::definitions::validate_external_links(&fact.link)?;
    transaction
        .execute(
            "INSERT INTO fact (fact_id, fact_name, occurred_at, fact_description_path, experience_ids, person_ids, link_ids, link, end_time)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, '[]', ?7, ?8)",
            params![
                fact.fact_id.to_string(),
                fact.fact_name,
                fact.occurred_at,
                fact.fact_description_path,
                serde_json::to_string(&fact.experience_ids).map_err(|error| error.to_string())?,
                serde_json::to_string(&fact.person_ids).map_err(|error| error.to_string())?,
                serde_json::to_string(&fact.link).map_err(|error| error.to_string())?,
                fact.end_time,
            ],
        )
        .map_err(|error| format!("ERR_ENTITY_CREATE_FAILED: {error}"))?;
    Ok(())
}

fn insert_link(transaction: &Transaction<'_>, link: &Link) -> Result<(), String> {
    crate::hasm::definitions::validate_external_links(&link.link)?;
    transaction
        .execute(
            "INSERT INTO link (link_id, link_name, link_type, link_description_path, related_ids, link)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                link.link_id.to_string(),
                link.link_name,
                link.link_type,
                link.link_description_path,
                serde_json::to_string(&link.related_ids).map_err(|error| error.to_string())?,
                serde_json::to_string(&link.link).map_err(|error| error.to_string())?,
            ],
        )
        .map_err(|error| format!("ERR_ENTITY_CREATE_FAILED: {error}"))?;
    Ok(())
}

fn entity_exists(transaction: &Transaction<'_>, entity_type: &str, entity_id: Uuid) -> Result<bool, String> {
    let (table, id_column) = match entity_type {
        "PERSON" => ("person", "person_id"),
        "EXPERIENCE" => ("experience", "experience_id"),
        "FACT" => ("fact", "fact_id"),
        _ => return Ok(false),
    };

    let sql = format!("SELECT 1 FROM {table} WHERE {id_column} = ?1 LIMIT 1");
    let value = transaction
        .query_row(&sql, [entity_id.to_string()], |row| row.get::<_, i64>(0))
        .optional()
        .map_err(|error| format!("ERR_ENTITY_CREATE_FAILED: {error}"))?;

    Ok(value.is_some())
}

fn scaffold_entity_files(root: &Path, entity_type: &str, entity_id: &Uuid, markdown: &str) -> Result<(), String> {
    let entity_dir = root.join(entity_type).join(entity_id.to_string());
    fs::create_dir_all(entity_dir.join("assets")).map_err(|error| format!("ERR_ENTITY_CREATE_FAILED: {error}"))?;
    fs::write(entity_dir.join("main.md"), markdown).map_err(|error| format!("ERR_ENTITY_CREATE_FAILED: {error}"))?;
    Ok(())
}

fn markdown_template(
    entity_type: &str,
    name: &str,
    description: &str,
    fields: &[(&str, String)],
) -> String {
    let title = if name.trim().is_empty() {
        "Untitled"
    } else {
        name.trim()
    };
    let markdown_title = markdown_table_cell(title);
    let rows = fields
        .iter()
        .map(|(label, value)| {
            format!(
                "| {} | {} |",
                markdown_table_cell(label),
                markdown_table_cell(value)
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!(
        "---\nentity_type: {entity_type}\nname: {title}\n---\n\n# {markdown_title}\n\n| Field | Value |\n| --- | --- |\n{rows}\n\n## Notes\n\n{description}\n",
        description = if description.trim().is_empty() {
            "Write notes here."
        } else {
            description.trim()
        }
    )
}

fn markdown_entity_names(
    connection: &Connection,
    entity_type: &str,
    ids: &[Uuid],
) -> Result<String, String> {
    if ids.is_empty() {
        return Ok("None".to_string());
    }
    ids.iter()
        .map(|id| {
            markdown_entity_name(connection, entity_type, id)
                .map(|name| format!("{entity_type}: {name}"))
        })
        .collect::<Result<Vec<_>, _>>()
        .map(|names| names.join(", "))
}

fn markdown_entity_name(
    connection: &Connection,
    entity_type: &str,
    entity_id: &Uuid,
) -> Result<String, String> {
    let (table, id_column, name_column) = match entity_type {
        "PERSON" => ("person", "person_id", "person_name"),
        "EXPERIENCE" => ("experience", "experience_id", "experience_name"),
        "FACT" => ("fact", "fact_id", "fact_name"),
        _ => {
            return Err(format!(
                "ERR_ENTITY_CREATE_FAILED: Unsupported reference type {entity_type}"
            ))
        }
    };
    let query = format!("SELECT {name_column} FROM {table} WHERE {id_column} = ?1");
    let name = connection
        .query_row(&query, [entity_id.to_string()], |row| row.get::<_, String>(0))
        .optional()
        .map_err(|error| {
            format!("ERR_ENTITY_CREATE_FAILED: Could not read {entity_type} name: {error}")
        })?
        .ok_or_else(|| {
            format!("ERR_ENTITY_CREATE_FAILED: {entity_type} {entity_id} no longer exists")
        })?;
    if name.trim().is_empty() {
        Ok(format!("Untitled {entity_type}"))
    } else {
        Ok(name)
    }
}

fn markdown_list(values: &[String]) -> String {
    if values.is_empty() {
        return "None".to_string();
    }
    values.join(", ")
}

fn markdown_table_cell(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '\r' => {}
            '\n' => escaped.push(' '),
            '\\' | '`' | '*' | '_' | '{' | '}' | '[' | ']' | '<' | '>' | '#' | '|' => {
                escaped.push('\\');
                escaped.push(character);
            }
            _ => escaped.push(character),
        }
    }
    escaped
}

fn ensure_within(started: Instant, limit: Duration, timeout_error: &str) -> Result<(), String> {
    if started.elapsed() > limit {
        return Err(timeout_error.to_string());
    }
    Ok(())
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hasm::service;

    fn temp_workspace_path(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "hasm-seq-08-{label}-{}",
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ))
    }

    #[test]
    fn scaffolds_workspace_and_entity_directories() {
        let root = temp_workspace_path("workspace");
        let payload = create_hasm_workspace(root.to_string_lossy().to_string()).unwrap();

        assert!(PathBuf::from(&payload.path).join("PERSON").is_dir());
        assert!(PathBuf::from(&payload.path).join("EXPERIENCE").is_dir());
        assert!(PathBuf::from(&payload.path).join("FACT").is_dir());
        assert!(PathBuf::from(&payload.path).join("LINK").is_dir());
        assert!(PathBuf::from(&payload.path).join("hasm.db").is_file());
        assert!(PathBuf::from(&payload.path).join("main.db").is_file());
        assert!(PathBuf::from(&payload.path).join(LOCK_DIRECTORY).join(LOCK_FILENAME).is_file());
        for filename in ["hasm.db", "main.db"] {
            let connection = Connection::open(root.join(filename)).unwrap();
            for table in ["person", "experience", "fact", "link"] {
                let default: String = connection.query_row(
                    &format!("SELECT dflt_value FROM pragma_table_info('{table}') WHERE name = 'link'"), [], |row| row.get(0),
                ).unwrap();
                assert_eq!(default, "'[]'");
            }
        }

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn workspace_sla_breach_keeps_completed_scaffold() {
        // [REQ-08-100] An already-exhausted SLA budget must downgrade to a logged
        // warning: the completed workspace is returned intact, never rolled back
        // (regression guard for slow-CI "ERR_WORKSPACE_CREATION_FAILED: Timeout").
        let root = temp_workspace_path("workspace-sla-breach");
        let exhausted = Instant::now()
            .checked_sub(WORKSPACE_TIMEOUT * 2)
            .unwrap_or_else(Instant::now);

        let payload = create_hasm_workspace_from(root.to_string_lossy().to_string(), exhausted).unwrap();

        assert_eq!(PathBuf::from(&payload.path), root);
        for entity_type in ["PERSON", "EXPERIENCE", "FACT", "LINK"] {
            assert!(root.join(entity_type).is_dir(), "missing {entity_type} directory");
        }
        assert!(root.join("hasm.db").is_file());
        assert!(root.join(LOCK_DIRECTORY).join(LOCK_FILENAME).is_file());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rolls_back_workspace_on_creation_failure() {
        let root = temp_workspace_path("workspace-error");
        fs::write(&root, "occupied").unwrap();

        // [REQ-08-100] Failure plus rollback must stay within the 3,000 ms scaffolding SLA.
        let started = Instant::now();
        let error = create_hasm_workspace(root.to_string_lossy().to_string()).unwrap_err();
        assert!(
            started.elapsed() < WORKSPACE_TIMEOUT,
            "workspace rollback exceeded the 3,000 ms scaffolding SLA"
        );
        assert!(error.contains("ERR_WORKSPACE_CREATION_FAILED"));
        assert!(root.is_file());

        fs::remove_file(root).unwrap();
    }

    #[test]
    fn link_graph_invariant_checks_complete_within_sla() {
        // [REQ-08-102][REQ-08-013] In-memory link invariant checks (self-loop guard)
        // must complete within the 5 ms SLA for valid and self-loop candidates.
        let origin = Uuid::new_v4();
        let valid = Link {
            link: Vec::new(),
            link_id: Uuid::new_v4(),
            link_name: "references".to_string(),
            link_type: "references".to_string(),
            link_description_path: String::new(),
            related_ids: vec![origin, Uuid::new_v4()],
            markdown: String::new(),
            markdown_path: String::new(),
        };
        let self_loop = Link {
            related_ids: vec![origin, origin],
            ..valid.clone()
        };

        let started = Instant::now();
        assert!(valid.verify().is_ok());
        assert_eq!(
            self_loop.verify().unwrap_err(),
            "EntityValidationError::SelfLoopLink"
        );
        assert!(
            started.elapsed() < Duration::from_millis(5),
            "in-memory link invariant checks exceeded the 5 ms SLA"
        );
    }

    #[test]
    fn verifies_domain_invariants_for_all_entity_types() {
        let person = Person { link: Vec::new(),
            person_id: Uuid::new_v4(),
            person_name: "Ada".to_string(),
            person_description_path: String::new(),
            birthday: String::new(),
            die: String::new(),
            link_ids: Vec::new(),
            markdown: String::new(),
            markdown_path: String::new(),
        };
        assert!(person.verify(1).is_ok());
        assert!(person.verify(9).is_err());

        let experience = Experience { link: Vec::new(),
            experience_id: Uuid::new_v4(),
            person_id: Uuid::nil(),
            experience_name: "Root".to_string(),
            experience_description_path: String::new(),
            parent_experience_ids: Vec::new(),
            link_ids: Vec::new(),
            markdown: String::new(),
            markdown_path: String::new(),
        };
        assert!(experience.verify(2).is_ok());

        let fact = Fact { link: Vec::new(),
            fact_id: Uuid::new_v4(),
            fact_name: "Launch".to_string(),
            occurred_at: "2026-01-01".to_string(),
            end_time: String::new(),
            fact_description_path: String::new(),
            experience_ids: Vec::new(),
            person_ids: Vec::new(),
            link_ids: Vec::new(),
            markdown: String::new(),
            markdown_path: String::new(),
        };
        assert!(fact.verify(Some("2026-01-01"), Some("2026-02-01"), 3).is_ok());
        assert!(fact.verify(Some("2026-02-01"), Some("2026-01-01"), 3).is_err());

        let link = Link { link: Vec::new(),
            link_id: Uuid::new_v4(),
            link_name: "references".to_string(),
            link_type: "references".to_string(),
            link_description_path: String::new(),
            related_ids: vec![Uuid::new_v4(), Uuid::new_v4()],
            markdown: String::new(),
            markdown_path: String::new(),
        };
        assert!(link.verify().is_ok());
    }

    #[test]
    fn creates_person_experience_fact_and_link_in_real_workspace() {
        let root = temp_workspace_path("all-entities");
        create_hasm_workspace(root.to_string_lossy().to_string()).unwrap();
        let urls = vec!["https://x.com/test/status/1".to_string(), "https://example.org/source".to_string()];

        // [REQ-08-101] Each entity creation transaction must complete within 5,000 ms.
        let sla_person = Instant::now();
        let person = create_person(
            root.to_string_lossy().to_string(),
            CreatePersonRequest { link: urls.clone(),
                birth_date: None,
                person_name: "John Doe".to_string(),
                person_description: "Person description".to_string(),
                security_level: 1,
                create_life_experience: true,
            },
        )
        .unwrap();
        assert!(sla_person.elapsed() < ENTITY_TIMEOUT);

        let mut model = service::read_model_database(&root.to_string_lossy()).unwrap();
        assert_eq!(model.people.len(), 1);
        assert_eq!(model.experiences.len(), 1);
        let root_experience_id = model.experiences[0].experience_id;

        let sla_experience = Instant::now();
        let experience = create_experience(
            root.to_string_lossy().to_string(),
            CreateExperienceRequest { link: urls.clone(),
                experience_name: "Research".to_string(),
                experience_description: "Experience description".to_string(),
                security_level: 2,
                parent_experience_ids: vec![root_experience_id],
                fact_ids: Vec::new(),
            },
        )
        .unwrap();
        assert!(sla_experience.elapsed() < ENTITY_TIMEOUT);

        let sla_fact = Instant::now();
        let fact = create_fact(
            root.to_string_lossy().to_string(),
            CreateFactRequest { link: urls.clone(),
                fact_name: "First Commit".to_string(),
                fact_description: "Fact description".to_string(),
                start_time: Some("2026-08-12".to_string()),
                end_time: Some("2026-08-12".to_string()),
                security_level: 1,
                experience_ids: vec![experience.entity_id],
            },
        )
        .unwrap();
        assert!(sla_fact.elapsed() < ENTITY_TIMEOUT);

        let sla_link = Instant::now();
        let link = create_link(
            root.to_string_lossy().to_string(),
            CreateLinkRequest { link: urls.clone(),
                link_type: "references".to_string(),
                link_description: "Link description".to_string(),
                origin_entity_type: "FACT".to_string(),
                origin_entity_id: fact.entity_id,
                target_entity_type: "EXPERIENCE".to_string(),
                target_entity_id: experience.entity_id,
                security_level: 1,
            },
        )
        .unwrap();
        assert!(sla_link.elapsed() < ENTITY_TIMEOUT);

        model = service::read_model_database(&root.to_string_lossy()).unwrap();
        assert_eq!(model.people.len(), 1);
        assert_eq!(model.experiences.len(), 2);
        assert_eq!(model.facts.len(), 1);
        assert_eq!(model.links.len(), 1);
        assert_eq!(model.people[0].link, urls);
        assert_eq!(model.experiences.iter().find(|item| item.experience_id == experience.entity_id).unwrap().link, urls);
        assert!(model.experiences.iter().find(|item| item.experience_id == root_experience_id).unwrap().link.is_empty());
        assert_eq!(model.facts[0].link, urls);
        assert_eq!(model.links[0].link, urls);

        assert!(root.join("PERSON").join(person.entity_id.to_string()).join("main.md").is_file());
        assert!(root.join("EXPERIENCE").join(experience.entity_id.to_string()).join("main.md").is_file());
        assert!(root.join("FACT").join(fact.entity_id.to_string()).join("main.md").is_file());
        assert!(root.join("LINK").join(link.entity_id.to_string()).join("main.md").is_file());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_invalid_inputs_and_rolls_back_fact_creation() {
        let root = temp_workspace_path("negative");
        create_hasm_workspace(root.to_string_lossy().to_string()).unwrap();

        let empty_name_error = create_person(
            root.to_string_lossy().to_string(),
            CreatePersonRequest { link: Vec::new(),
                birth_date: None,
                person_name: "   ".to_string(),
                person_description: String::new(),
                security_level: 1,
                create_life_experience: false,
            },
        )
        .unwrap_err();
        assert!(empty_name_error.contains("EmptyName"));

        let time_error = create_fact(
            root.to_string_lossy().to_string(),
            CreateFactRequest { link: Vec::new(),
                fact_name: "Backdated".to_string(),
                fact_description: String::new(),
                start_time: Some("2026-08-12".to_string()),
                end_time: Some("2020-01-01".to_string()),
                security_level: 1,
                experience_ids: Vec::new(),
            },
        )
        .unwrap_err();
        assert!(time_error.contains("TimeInversion"));

        let person = create_person(
            root.to_string_lossy().to_string(),
            CreatePersonRequest { link: Vec::new(),
                birth_date: None,
                person_name: "Owner".to_string(),
                person_description: String::new(),
                security_level: 1,
                create_life_experience: false,
            },
        )
        .unwrap();
        let self_loop_error = create_link(
            root.to_string_lossy().to_string(),
            CreateLinkRequest { link: Vec::new(),
                link_type: "references".to_string(),
                link_description: String::new(),
                origin_entity_type: "PERSON".to_string(),
                origin_entity_id: person.entity_id,
                target_entity_type: "PERSON".to_string(),
                target_entity_id: person.entity_id,
                security_level: 1,
            },
        )
        .unwrap_err();
        assert!(self_loop_error.contains("SelfLoopLink"));

        let orphan_error = create_link(
            root.to_string_lossy().to_string(),
            CreateLinkRequest { link: Vec::new(),
                link_type: "references".to_string(),
                link_description: String::new(),
                origin_entity_type: "PERSON".to_string(),
                origin_entity_id: person.entity_id,
                target_entity_type: "FACT".to_string(),
                target_entity_id: Uuid::new_v4(),
                security_level: 1,
            },
        )
        .unwrap_err();
        assert!(orphan_error.contains("OrphanLinkError"));

        let fixed_fact_id = Uuid::parse_str("33333333-3333-3333-3333-333333333333").unwrap();
        let conflicting_path = root.join("FACT").join(fixed_fact_id.to_string());
        fs::write(&conflicting_path, "not a directory").unwrap();

        let failed = create_fact_with_id(
            &root,
            CreateFactRequest { link: Vec::new(),
                fact_name: "Conflicting".to_string(),
                fact_description: String::new(),
                start_time: Some("2026-08-12".to_string()),
                end_time: Some("2026-08-12".to_string()),
                security_level: 1,
                experience_ids: Vec::new(),
            },
            fixed_fact_id,
            Instant::now(),
        )
        .unwrap_err();
        assert!(failed.contains("ERR_ENTITY_CREATE_FAILED"));

        let model = service::read_model_database(&root.to_string_lossy()).unwrap();
        assert!(model.facts.is_empty());

        fs::remove_file(conflicting_path).unwrap();
        fs::remove_dir_all(root).unwrap();
    }
}
