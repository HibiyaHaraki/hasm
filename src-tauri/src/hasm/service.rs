//! # service.rs
//! Hibiya Haraki (August, 2026)
//! ## Purpose
//! Service layer for reading and writing HASM model workspace data.

use crate::hasm::definitions::{Experience, Fact, Link, Person};
use crate::hasm::types::{EntitySummary, ModelDatabase, ModelWorkspace, SaveResult};
use crate::logger::init_logger;
use log::{debug, error, info, warn};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

const ENTITY_TYPES: [&str; 4] = ["PERSON", "EXPERIENCE", "FACT", "LINK"];
const MAIN_DB_FILENAME: &str = "main.db";
const LEGACY_DB_FILENAME: &str = "hasm.db";

/// [REQ-02-RULE-009] [REQ-02-FUNC-403] [REQ-02-FUNC-405] Opens a workspace snapshot:
/// idempotently bootstraps folder-only entities into main.db, then reads the ordered
/// per-type summary sections and counts for the frontend.
pub fn open_hasm_model(model_root: &str) -> Result<ModelWorkspace, String> {
    init_logger();
    info!("open_hasm_model start: model_root={}", model_root);

    // Step 1. Validate model root and open DB connection.
    let root = validate_model_root(model_root)?;
    let connection = open_connection(&root)?;

    // Step 2. Sync folder-based entities into DB bootstrap rows.
    sync_directories_to_db(&connection, &root)?;

    // Step 3. Load each entity section list.
    let people = list_people(&connection)?;
    let experiences = list_experiences(&connection)?;
    let facts = list_facts(&connection)?;
    let links = list_links(&connection)?;

    // Step 4. Build section map for frontend workspace payload.
    let mut sections = BTreeMap::new();
    sections.insert("PERSON".to_string(), people);
    sections.insert("EXPERIENCE".to_string(), experiences);
    sections.insert("FACT".to_string(), facts);
    sections.insert("LINK".to_string(), links);

    // Step 5. Build per-entity counts from loaded sections.
    let mut counts = BTreeMap::new();
    for entity_type in ENTITY_TYPES {
        let count = sections.get(entity_type).map(|items| items.len()).unwrap_or(0);
        counts.insert(entity_type.to_string(), count);
    }

    // Step 6. Return normalized model workspace snapshot.
    info!(
        "open_hasm_model success: root={}, PERSON={}, EXPERIENCE={}, FACT={}, LINK={}",
        root.display(),
        counts.get("PERSON").copied().unwrap_or(0),
        counts.get("EXPERIENCE").copied().unwrap_or(0),
        counts.get("FACT").copied().unwrap_or(0),
        counts.get("LINK").copied().unwrap_or(0)
    );
    Ok(ModelWorkspace {
        model_root: root.to_string_lossy().to_string(),
        sections,
        counts,
    })
}

/// Callback invoked with (records_loaded_so_far, total_records, status_message) as
/// `read_model_database_with_progress` streams rows, so large HASM packages report
/// continuous progress instead of jumping only at coarse entity-type boundaries.
pub type ProgressFn<'a> = dyn FnMut(usize, usize, &str) + 'a;
pub type StageProgressFn<'a> = dyn FnMut(&str, usize, usize, &str) + 'a;

/// [REQ-02-FUNC-206] [REQ-02-FUNC-207] Full model read (including Markdown bodies)
/// used by callers that need the complete serialized package.
pub fn read_model_database(model_root: &str) -> Result<ModelDatabase, String> {
    read_model_database_with_progress(model_root, true, &mut |_, _, _| {})
}

/// [REQ-02-FUNC-206] [REQ-02-FUNC-406] [REQ-02-RULE-008] Progress-streaming model read.
/// `include_markdown = false` skips one `fs::read_to_string` per entity and keeps the
/// whole-package Markdown corpus out of the IPC payload; the SEQ-02 browse view only
/// needs metadata, and SEQ-04 re-reads the body for the single opened entity.
pub fn read_model_database_with_progress(
    model_root: &str,
    include_markdown: bool,
    on_progress: &mut ProgressFn,
) -> Result<ModelDatabase, String> {
    read_model_database_with_stage_progress(model_root, include_markdown, &mut |_, current, total, message| {
        on_progress(current, total, message);
    })
}

/// [REQ-02-FUNC-206] [REQ-02-FUNC-410] [REQ-02-RULE-013] Loads PERSON, EXPERIENCE,
/// FACT, and LINK records sequentially, emitting per-stage (DB_SYNC /
/// DB_LOAD_{TYPE}) progress callbacks for the detailed loading stepper.
pub fn read_model_database_with_stage_progress(
    model_root: &str,
    include_markdown: bool,
    on_progress: &mut StageProgressFn,
) -> Result<ModelDatabase, String> {
    init_logger();
    info!(
        "read_model_database start: model_root={}, include_markdown={}",
        model_root, include_markdown
    );

    let root = validate_model_root(model_root)?;
    let connection = open_connection(&root)?;

    on_progress("DB_SYNC", 0, 1, "Synchronizing workspace folders");
    sync_directories_to_db_with_progress(&connection, &root, &mut |current, total, message| {
        on_progress("DB_SYNC", current, total, message);
    })?;
    on_progress("DB_SYNC", 1, 1, "Workspace folders synchronized");

    let model = ModelDatabase {
        people: load_metadata_stage(&connection, "PERSON", on_progress, |total, progress| {
            load_people(&connection, &root, include_markdown, &mut 0, total, progress)
        })?,
        experiences: load_metadata_stage(&connection, "EXPERIENCE", on_progress, |total, progress| {
            load_experiences(&connection, &root, include_markdown, &mut 0, total, progress)
        })?,
        facts: load_metadata_stage(&connection, "FACT", on_progress, |total, progress| {
            load_facts(&connection, &root, include_markdown, &mut 0, total, progress)
        })?,
        links: load_metadata_stage(&connection, "LINK", on_progress, |total, progress| {
            load_links(&connection, &root, include_markdown, &mut 0, total, progress)
        })?,
    };

    info!(
        "read_model_database success: root={}, PERSON={}, EXPERIENCE={}, FACT={}, LINK={}",
        root.display(),
        model.people.len(),
        model.experiences.len(),
        model.facts.len(),
        model.links.len()
    );

    Ok(model)
}

fn load_metadata_stage<T>(
    connection: &Connection,
    entity_type: &str,
    on_progress: &mut StageProgressFn,
    load: impl FnOnce(usize, &mut ProgressFn) -> Result<Vec<T>, String>,
) -> Result<Vec<T>, String> {
    let total = connection
        .query_row(&format!("SELECT COUNT(*) FROM {}", entity_type.to_lowercase()), [], |row| row.get::<_, i64>(0))
        .map_err(|error| error.to_string())?;
    let total = usize::try_from(total).map_err(|error| error.to_string())?;
    let step = format!("DB_LOAD_{entity_type}");
    let message = format!("Loading {entity_type} records");
    on_progress(&step, 0, total, &message);
    let records = load(total, &mut |current, total, message| on_progress(&step, current, total, message))?;
    on_progress(&step, total, total, &message);
    Ok(records)
}

/// [REQ-04-RULE-003] [REQ-04-RULE-010] [REQ-04-RULE-011] Persists the whole model in
/// one explicit transaction after validating every entity's external URL array, so
/// link arrays round-trip through whole-model read/save.
pub fn save_model_database(model_root: &str, model: &ModelDatabase) -> Result<SaveResult, String> {
    init_logger();
    info!(
        "save_model_database start: model_root={}, PERSON={}, EXPERIENCE={}, FACT={}, LINK={}",
        model_root,
        model.people.len(),
        model.experiences.len(),
        model.facts.len(),
        model.links.len()
    );

    for links in model.people.iter().map(|entity| &entity.link)
        .chain(model.experiences.iter().map(|entity| &entity.link))
        .chain(model.facts.iter().map(|entity| &entity.link))
        .chain(model.links.iter().map(|entity| &entity.link)) {
        crate::hasm::definitions::validate_external_links(links)?;
    }

    for fact in &model.facts { fact.verify_interval()?; }
    let root = validate_model_root(model_root)?;
    let mut connection = open_connection(&root)?;
    sync_directories_to_db(&connection, &root)?;

    let transaction = connection.transaction().map_err(|error| error.to_string())?;

    for person in &model.people {
        save_person_row(&transaction, &root, person)?;
    }
    for experience in &model.experiences {
        save_experience_row(&transaction, &root, experience)?;
    }
    for fact in &model.facts {
        save_fact_row(&transaction, &root, fact)?;
    }
    for link in &model.links {
        save_link_row(&transaction, &root, link)?;
    }

    transaction.commit().map_err(|error| error.to_string())?;

    info!("save_model_database success: root={}", root.display());
    Ok(SaveResult {
        message: format!(
            "Saved main.db (PERSON={}, EXPERIENCE={}, FACT={}, LINK={})",
            model.people.len(),
            model.experiences.len(),
            model.facts.len(),
            model.links.len()
        ),
    })
}

/// [REQ-04-FUNC-103] [REQ-04-RULE-008] [REQ-04-RULE-010] Single-PERSON detail read:
/// bootstraps/queries only the requested row and returns metadata plus Markdown body.
pub fn get_person_detail(model_root: &str, entity_id: &str) -> Result<Person, String> {
    init_logger();
    info!("get_person_detail start: model_root={}, entity_id={}", model_root, entity_id);

    // Step 1. Validate/open and bootstrap only the requested entity.
    let root = validate_model_root(model_root)?;
    let connection = open_connection(&root)?;
    let person_id = parse_uuid(entity_id)?;
    ensure_entity_row(&connection, &root, "PERSON", &person_id)?;

    // Step 2. Query person row and compose detail payload with markdown content.
    let row = connection
        .query_row(
            "SELECT person_id, person_name, person_description_path, birthday, die, link_ids, link
             FROM person WHERE person_id = ?1",
            [person_id.to_string()],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                ))
            },
        )
        .optional()
        .map_err(|error| error.to_string())?;

    if let Some((person_id, person_name, description_path, birthday, die, link_ids, link)) = row {
        info!("get_person_detail success: entity_id={}", entity_id);
        return Ok(Person {
            link: parse_external_links(&link)?,
            person_id: parse_uuid_or_nil(&person_id)?,
            person_name,
            person_description_path: description_path.clone(),
            birthday,
            die,
            link_ids: parse_json_uuid_array(&link_ids),
            markdown: read_markdown(&root, &description_path),
            markdown_path: resolve_markdown_path(&root, &description_path)
                .to_string_lossy()
                .to_string(),
        });
    }

    warn!("get_person_detail not found: entity_id={}", entity_id);
    Err(format!("PERSON not found: {entity_id}"))
}

/// [REQ-04-FUNC-103] [REQ-04-RULE-008] [REQ-04-RULE-010] Single-EXPERIENCE detail read:
/// bootstraps/queries only the requested row and returns metadata plus Markdown body.
pub fn get_experience_detail(model_root: &str, entity_id: &str) -> Result<Experience, String> {
    init_logger();
    info!(
        "get_experience_detail start: model_root={}, entity_id={}",
        model_root,
        entity_id
    );

    // Step 1. Validate/open and bootstrap only the requested entity.
    let root = validate_model_root(model_root)?;
    let connection = open_connection(&root)?;
    let experience_id = parse_uuid(entity_id)?;
    ensure_entity_row(&connection, &root, "EXPERIENCE", &experience_id)?;

    // Step 2. Query experience row and compose detail payload with markdown content.
    let row = connection
        .query_row(
            "SELECT experience_id, person_id, experience_name, experience_description_path,
                    parent_experience_ids, link_ids, link
             FROM experience WHERE experience_id = ?1",
            [experience_id.to_string()],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                ))
            },
        )
        .optional()
        .map_err(|error| error.to_string())?;

    if let Some((
        experience_id,
        person_id,
        experience_name,
        description_path,
        parent_experience_ids,
        link_ids,
        link,
    )) = row
    {
        info!("get_experience_detail success: entity_id={}", entity_id);
        return Ok(Experience {
            link: parse_external_links(&link)?,
            experience_id: parse_uuid_or_nil(&experience_id)?,
            person_id: parse_uuid_or_nil(&person_id)?,
            experience_name,
            experience_description_path: description_path.clone(),
            parent_experience_ids: parse_json_uuid_array(&parent_experience_ids),
            link_ids: parse_json_uuid_array(&link_ids),
            markdown: read_markdown(&root, &description_path),
            markdown_path: resolve_markdown_path(&root, &description_path)
                .to_string_lossy()
                .to_string(),
        });
    }

    warn!("get_experience_detail not found: entity_id={}", entity_id);
    Err(format!("EXPERIENCE not found: {entity_id}"))
}

/// [REQ-04-FUNC-103] [REQ-04-RULE-008] [REQ-04-RULE-010] Single-FACT detail read:
/// bootstraps/queries only the requested row and returns metadata plus Markdown body.
pub fn get_fact_detail(model_root: &str, entity_id: &str) -> Result<Fact, String> {
    init_logger();
    info!("get_fact_detail start: model_root={}, entity_id={}", model_root, entity_id);

    // Step 1. Validate/open and bootstrap only the requested entity.
    let root = validate_model_root(model_root)?;
    let connection = open_connection(&root)?;
    let fact_id = parse_uuid(entity_id)?;
    ensure_entity_row(&connection, &root, "FACT", &fact_id)?;

    // Step 2. Query fact row and compose detail payload with markdown content.
    let row = connection
        .query_row(
            "SELECT fact_id, fact_name, occurred_at, fact_description_path, experience_ids, person_ids, link_ids, link, end_time
             FROM fact WHERE fact_id = ?1",
            [fact_id.to_string()],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                    row.get::<_, String>(6)?,
                    row.get::<_, String>(7)?,
                    row.get::<_, String>(8)?,
                ))
            },
        )
        .optional()
        .map_err(|error| error.to_string())?;

    if let Some((fact_id, fact_name, occurred_at, description_path, experience_ids, person_ids, link_ids, link, end_time)) =
        row
    {
        info!("get_fact_detail success: entity_id={}", entity_id);
        return Ok(Fact {
            link: parse_external_links(&link)?,
            fact_id: parse_uuid_or_nil(&fact_id)?,
            fact_name,
            occurred_at,
            end_time,
            fact_description_path: description_path.clone(),
            experience_ids: parse_json_uuid_array(&experience_ids),
            person_ids: parse_json_uuid_array(&person_ids),
            link_ids: parse_json_uuid_array(&link_ids),
            markdown: read_markdown(&root, &description_path),
            markdown_path: resolve_markdown_path(&root, &description_path)
                .to_string_lossy()
                .to_string(),
        });
    }

    warn!("get_fact_detail not found: entity_id={}", entity_id);
    Err(format!("FACT not found: {entity_id}"))
}

/// [REQ-04-FUNC-103] [REQ-04-RULE-008] [REQ-04-RULE-010] Single-LINK detail read:
/// bootstraps/queries only the requested row and returns metadata plus Markdown body.
pub fn get_link_detail(model_root: &str, entity_id: &str) -> Result<Link, String> {
    init_logger();
    info!("get_link_detail start: model_root={}, entity_id={}", model_root, entity_id);

    // Step 1. Validate/open and bootstrap only the requested entity.
    let root = validate_model_root(model_root)?;
    let connection = open_connection(&root)?;
    let link_id = parse_uuid(entity_id)?;
    ensure_entity_row(&connection, &root, "LINK", &link_id)?;

    // Step 2. Query link row and compose detail payload with markdown content.
    let row = connection
        .query_row(
            "SELECT link_id, link_name, link_type, link_description_path, related_ids, link
             FROM link WHERE link_id = ?1",
            [link_id.to_string()],
            |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, String>(3)?,
                    row.get::<_, String>(4)?,
                    row.get::<_, String>(5)?,
                ))
            },
        )
        .optional()
        .map_err(|error| error.to_string())?;

    if let Some((link_id, link_name, link_type, description_path, related_ids, link)) = row {
        info!("get_link_detail success: entity_id={}", entity_id);
        return Ok(Link {
            link: parse_external_links(&link)?,
            link_id: parse_uuid_or_nil(&link_id)?,
            link_name,
            link_type,
            link_description_path: description_path.clone(),
            related_ids: parse_json_uuid_array(&related_ids),
            markdown: read_markdown(&root, &description_path),
            markdown_path: resolve_markdown_path(&root, &description_path)
                .to_string_lossy()
                .to_string(),
        });
    }

    warn!("get_link_detail not found: entity_id={}", entity_id);
    Err(format!("LINK not found: {entity_id}"))
}

/// [REQ-04-RULE-008] [REQ-04-RULE-010] [REQ-04-RULE-011] Typed PERSON save backing
/// `save_person_detail` IPC: validates external URLs, then upserts only this row.
pub fn save_person_detail(model_root: &str, detail: &Person) -> Result<SaveResult, String> {
    crate::hasm::definitions::validate_external_links(&detail.link)?;
    init_logger();
    info!(
        "save_person_detail start: model_root={}, person_id={}",
        model_root,
        detail.person_id
    );

    // Step 1. Validate/open and bootstrap only the edited entity.
    let root = validate_model_root(model_root)?;
    let connection = open_connection(&root)?;
    ensure_entity_row(&connection, &root, "PERSON", &detail.person_id)?;

    // Step 2. Upsert person row into DB and markdown file.
    save_person_row(&connection, &root, detail)?;

    // Step 3. Return save result message.
    info!("save_person_detail success: person_id={}", detail.person_id);
    Ok(SaveResult {
        message: format!("Saved PERSON {}", detail.person_id),
    })
}

/// [REQ-04-RULE-008] [REQ-04-RULE-010] [REQ-04-RULE-011] Typed EXPERIENCE save backing
/// `save_experience_detail` IPC: validates external URLs, then upserts only this row.
pub fn save_experience_detail(model_root: &str, detail: &Experience) -> Result<SaveResult, String> {
    crate::hasm::definitions::validate_external_links(&detail.link)?;
    init_logger();
    info!(
        "save_experience_detail start: model_root={}, experience_id={}",
        model_root,
        detail.experience_id
    );

    // Step 1. Validate/open and bootstrap only the edited entity.
    let root = validate_model_root(model_root)?;
    let connection = open_connection(&root)?;
    ensure_entity_row(&connection, &root, "EXPERIENCE", &detail.experience_id)?;

    // Step 2. Upsert experience row into DB and markdown file.
    save_experience_row(&connection, &root, detail)?;

    // Step 3. Return save result message.
    info!("save_experience_detail success: experience_id={}", detail.experience_id);
    Ok(SaveResult {
        message: format!("Saved EXPERIENCE {}", detail.experience_id),
    })
}

/// [REQ-04-RULE-008] [REQ-04-RULE-010] [REQ-04-RULE-011] Typed FACT save backing
/// `save_fact_detail` IPC: validates external URLs, then upserts only this row.
pub fn save_fact_detail(model_root: &str, detail: &Fact) -> Result<SaveResult, String> {
    detail.verify_interval()?;
    crate::hasm::definitions::validate_external_links(&detail.link)?;
    init_logger();
    info!(
        "save_fact_detail start: model_root={}, fact_id={}",
        model_root,
        detail.fact_id
    );

    // Step 1. Validate/open and bootstrap only the edited entity.
    let root = validate_model_root(model_root)?;
    let connection = open_connection(&root)?;
    ensure_entity_row(&connection, &root, "FACT", &detail.fact_id)?;

    // Step 2. Upsert fact row into DB and markdown file.
    save_fact_row(&connection, &root, detail)?;

    // Step 3. Return save result message.
    info!("save_fact_detail success: fact_id={}", detail.fact_id);
    Ok(SaveResult {
        message: format!("Saved FACT {}", detail.fact_id),
    })
}

/// [REQ-04-RULE-008] [REQ-04-RULE-010] [REQ-04-RULE-011] Typed LINK save backing
/// `save_link_detail` IPC: validates external URLs, then upserts only this row.
pub fn save_link_detail(model_root: &str, detail: &Link) -> Result<SaveResult, String> {
    crate::hasm::definitions::validate_external_links(&detail.link)?;
    init_logger();
    info!(
        "save_link_detail start: model_root={}, link_id={}",
        model_root,
        detail.link_id
    );

    // Step 1. Validate/open and bootstrap only the edited entity.
    let root = validate_model_root(model_root)?;
    let connection = open_connection(&root)?;
    ensure_entity_row(&connection, &root, "LINK", &detail.link_id)?;

    // Step 2. Upsert link row into DB and markdown file.
    save_link_row(&connection, &root, detail)?;

    // Step 3. Return save result message.
    info!("save_link_detail success: link_id={}", detail.link_id);
    Ok(SaveResult {
        message: format!("Saved LINK {}", detail.link_id),
    })
}

fn validate_model_root(model_root: &str) -> Result<PathBuf, String> {
    init_logger();
    debug!("validate_model_root: {}", model_root);

    // Step 1. Validate root existence and directory type.
    let root = PathBuf::from(model_root);
    if !root.exists() {
        error!("Model root does not exist: {}", model_root);
        return Err(format!("Model root does not exist: {model_root}"));
    }
    if !root.is_dir() {
        error!("Model root is not a directory: {}", model_root);
        return Err(format!("Model root is not a directory: {model_root}"));
    }

    // Step 2. Validate required entity folders.
    for entity_type in ENTITY_TYPES {
        let path = root.join(entity_type);
        if !path.exists() {
            error!("Missing required folder: {}", path.display());
            return Err(format!("Missing required folder: {}", path.to_string_lossy()));
        }
    }

    debug!("validate_model_root success: {}", root.display());
    Ok(root)
}

/// [REQ-02-FUNC-202] [REQ-02-FUNC-404] [REQ-02-FUNC-411] Opens the tuned main.db
/// connection (WAL/NORMAL/MEMORY/negative cache, foreign keys off), bootstrapping
/// from legacy hasm.db when needed, and ensures the schema before returning.
pub(super) fn open_connection(model_root: &Path) -> Result<Connection, String> {
    init_logger();
    debug!("open_connection start: {}", model_root.display());

    // Step 1. Ensure target main.db exists, optionally bootstrapped from legacy hasm.db.
    let main_db_path = model_root.join(MAIN_DB_FILENAME);
    if !main_db_path.exists() {
        let legacy_db_path = model_root.join(LEGACY_DB_FILENAME);
        if legacy_db_path.exists() {
            info!(
                "main.db missing; copying legacy DB from {} to {}",
                legacy_db_path.display(),
                main_db_path.display()
            );
            fs::copy(&legacy_db_path, &main_db_path).map_err(|error| {
                format!(
                    "Failed to copy {} to {}: {error}",
                    legacy_db_path.display(),
                    main_db_path.display()
                )
            })?;
        }
    }

    // Step 2. Open main.db connection from model root.
    let connection = Connection::open(&main_db_path).map_err(|error| error.to_string())?;

    // Step 3. Apply large-package I/O tuning before any statement runs. Without WAL
    // and relaxed sync, every bootstrap INSERT costs a full fsync (SEQ-MD-02 budget).
    // Foreign key enforcement stays off so legacy databases that still carry the
    // experience -> person constraint can bootstrap folder-only entities.
    connection
        .execute_batch(
            "PRAGMA foreign_keys = OFF;
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA temp_store = MEMORY;
            PRAGMA cache_size = -65536;",
        )
        .map_err(|error| error.to_string())?;

    // Step 4. Ensure required schema exists.
    ensure_schema(&connection)?;
    crate::hasm::entity_deletion_commands::recover_pending_archives(model_root, &connection)?;
    debug!("open_connection success: {}", main_db_path.display());
    Ok(connection)
}

/// [REQ-01-RULE-008] [REQ-02-FUNC-405] [REQ-02-FUNC-411] Creates the entity tables
/// without a person_id foreign key, applies the idempotent transactional `link`
/// column migration, and builds the ORDER BY expression indexes.
pub(super) fn ensure_schema(connection: &Connection) -> Result<(), String> {
    connection
        .execute_batch(
            "CREATE TABLE IF NOT EXISTS person (
                person_id UUID PRIMARY KEY,
                person_name TEXT NOT NULL DEFAULT '',
                person_description_path TEXT NOT NULL DEFAULT '',
                birthday TEXT NOT NULL DEFAULT '',
                die TEXT NOT NULL DEFAULT '',
                link_ids TEXT NOT NULL DEFAULT '[]'
            );
            CREATE TABLE IF NOT EXISTS experience (
                experience_id UUID PRIMARY KEY,
                -- Folder-only EXPERIENCE entities are bootstrapped with the nil owner
                -- placeholder before their PERSON is known, so ownership is validated in
                -- the domain layer rather than by a SQL foreign key.
                person_id UUID NOT NULL DEFAULT '00000000-0000-0000-0000-000000000000',
                experience_name TEXT NOT NULL DEFAULT '',
                experience_description_path TEXT NOT NULL DEFAULT '',
                parent_experience_ids TEXT NOT NULL DEFAULT '[]',
                link_ids TEXT NOT NULL DEFAULT '[]'
            );
            CREATE TABLE IF NOT EXISTS fact (
                fact_id UUID PRIMARY KEY,
                fact_name TEXT NOT NULL DEFAULT '',
                occurred_at TEXT NOT NULL DEFAULT '',
                fact_description_path TEXT NOT NULL DEFAULT '',
                experience_ids TEXT NOT NULL DEFAULT '[]',
                person_ids TEXT NOT NULL DEFAULT '[]',
                link_ids TEXT NOT NULL DEFAULT '[]'
            );
            CREATE TABLE IF NOT EXISTS link (
                link_id UUID PRIMARY KEY,
                link_name TEXT NOT NULL DEFAULT '',
                link_type TEXT NOT NULL DEFAULT '',
                link_description_path TEXT NOT NULL DEFAULT '',
                related_ids TEXT NOT NULL DEFAULT '[]'
            );",
        )
        .map_err(|error| error.to_string())?;
    let _ = connection.execute("ALTER TABLE fact ADD COLUMN occurred_at TEXT NOT NULL DEFAULT ''", []);

    // SEQ-MD-01/02: additive migration preserves legacy rows and graph link_ids.
    let transaction = connection.unchecked_transaction().map_err(|error| error.to_string())?;
    let has_end_time = {
        let mut statement = transaction.prepare("PRAGMA table_info(fact)").map_err(|error| error.to_string())?;
        let columns = statement.query_map([], |row| row.get::<_, String>(1)).map_err(|error| error.to_string())?;
        columns.collect::<Result<Vec<_>, _>>().map_err(|error| error.to_string())?.iter().any(|name| name == "end_time")
    };
    if !has_end_time {
        transaction.execute("ALTER TABLE fact ADD COLUMN end_time TEXT NOT NULL DEFAULT ''", [])
            .map_err(|error| format!("ERR_FACT_SCHEMA_MIGRATION: {error}"))?;
        info!("[SEQ-MD-02][FACT-SCHEMA] added optional interval end");
    }
    for table in ["person", "experience", "fact", "link"] {
        let has_link = {
            let mut statement = transaction.prepare(&format!("PRAGMA table_info({table})"))
                .map_err(|error| error.to_string())?;
            let columns = statement.query_map([], |row| row.get::<_, String>(1))
                .map_err(|error| error.to_string())?;
            let columns = columns.collect::<Result<Vec<_>, _>>().map_err(|error| error.to_string())?;
            columns.iter().any(|column| column == "link")
        };
        if !has_link {
            transaction.execute(&format!("ALTER TABLE {table} ADD COLUMN link TEXT NOT NULL DEFAULT '[]'"), [])
                .map_err(|error| format!("ERR_LINK_SCHEMA_MIGRATION: {table}: {error}"))?;
            info!("[SEQ-MD-01][LINK-SCHEMA] added external URL array to {table}");
        }
    }
    transaction.commit().map_err(|error| error.to_string())?;

    // Expression indexes matching the list ORDER BY keys, so a 60k-entity package is
    // streamed from an index instead of a full temporary B-tree sort on every load.
    connection
        .execute_batch(
            "CREATE INDEX IF NOT EXISTS idx_person_sort
                ON person(COALESCE(NULLIF(person_name, ''), person_id));
            CREATE INDEX IF NOT EXISTS idx_experience_sort
                ON experience(COALESCE(NULLIF(experience_name, ''), experience_id));
            CREATE INDEX IF NOT EXISTS idx_fact_sort
                ON fact(COALESCE(NULLIF(fact_name, ''), fact_id));
            CREATE INDEX IF NOT EXISTS idx_link_sort
                ON link(COALESCE(NULLIF(link_name, ''), link_id));
            CREATE INDEX IF NOT EXISTS idx_experience_person ON experience(person_id);",
        )
        .map_err(|error| error.to_string())?;
    Ok(())
}

fn sync_directories_to_db(connection: &Connection, model_root: &Path) -> Result<(), String> {
    sync_directories_to_db_with_progress(connection, model_root, &mut |_, _, _| {})
}

fn entity_directory_exists(root: &Path, entity_type: &str, id: &Uuid) -> Result<bool, String> {
    let path = root.join(entity_type).join(id.to_string());
    match fs::metadata(&path) {
        Ok(metadata) if metadata.is_dir() => Ok(true),
        Ok(_) => Err(format!("Entity path is no longer a directory: {}", path.display())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(format!("Cannot inspect entity directory {}: {error}", path.display())),
    }
}

/// Bootstraps folder-only entities into `main.db`.
///
/// Runs inside a single transaction and issues an INSERT only for folders that are
/// genuinely absent from the database, so an unchanged 60k-entity package costs four
/// index scans instead of 60k autocommit statements (SEQ-MD-02 load budget).
fn sync_directories_to_db_with_progress(
    connection: &Connection,
    model_root: &Path,
    on_progress: &mut ProgressFn,
) -> Result<(), String> {
    init_logger();
    debug!("sync_directories_to_db start: {}", model_root.display());

    // Step 1. Enumerate folders and existing rows once per entity type.
    let person_ids = read_entity_directories(model_root, "PERSON")?;
    let experience_ids = read_entity_directories(model_root, "EXPERIENCE")?;
    let fact_ids = read_entity_directories(model_root, "FACT")?;
    let link_ids = read_entity_directories(model_root, "LINK")?;
    let total = (person_ids.len() + experience_ids.len() + fact_ids.len() + link_ids.len()).max(1);

    // SEQ-MD-04: read all IDs from one snapshot and recheck missing folders
    // before insertion, so a concurrent archive cannot resurrect an entity.
    let transaction = connection.unchecked_transaction().map_err(|error| error.to_string())?;
    let existing_people = read_existing_ids(&transaction, "person", "person_id")?;
    let existing_experiences = read_existing_ids(&transaction, "experience", "experience_id")?;
    let existing_facts = read_existing_ids(&transaction, "fact", "fact_id")?;
    let existing_links = read_existing_ids(&transaction, "link", "link_id")?;

    // Step 2. Insert only the missing rows, batched into one transaction.
    let mut processed = 0usize;
    let mut inserted = 0usize;

    {
        let mut statement = transaction
            .prepare_cached(
                "INSERT OR IGNORE INTO person (person_id, person_name, person_description_path, birthday, die, link_ids)
                 VALUES (?1, '', ?2, '', '', '[]')",
            )
            .map_err(|error| error.to_string())?;
        for entity_id in &person_ids {
            if !existing_people.contains(entity_id) && entity_directory_exists(model_root, "PERSON", entity_id)? {
                statement
                    .execute(params![entity_id.to_string(), Person::default_markdown_path(entity_id)])
                    .map_err(|error| error.to_string())?;
                inserted += 1;
            }
            processed += 1;
            on_progress(processed, total, "Synchronizing PERSON folders");
        }
    }

    {
        let mut statement = transaction
            .prepare_cached(
                "INSERT OR IGNORE INTO experience (experience_id, person_id, experience_name, experience_description_path, parent_experience_ids, link_ids)
                 VALUES (?1, '00000000-0000-0000-0000-000000000000', '', ?2, '[]', '[]')",
            )
            .map_err(|error| error.to_string())?;
        for entity_id in &experience_ids {
            if !existing_experiences.contains(entity_id) && entity_directory_exists(model_root, "EXPERIENCE", entity_id)? {
                statement
                    .execute(params![entity_id.to_string(), Experience::default_markdown_path(entity_id)])
                    .map_err(|error| error.to_string())?;
                inserted += 1;
            }
            processed += 1;
            on_progress(processed, total, "Synchronizing EXPERIENCE folders");
        }
    }

    {
        let mut statement = transaction
            .prepare_cached(
                "INSERT OR IGNORE INTO fact (fact_id, fact_name, fact_description_path, experience_ids, person_ids, link_ids)
                 VALUES (?1, '', ?2, '[]', '[]', '[]')",
            )
            .map_err(|error| error.to_string())?;
        for entity_id in &fact_ids {
            if !existing_facts.contains(entity_id) && entity_directory_exists(model_root, "FACT", entity_id)? {
                statement
                    .execute(params![entity_id.to_string(), Fact::default_markdown_path(entity_id)])
                    .map_err(|error| error.to_string())?;
                inserted += 1;
            }
            processed += 1;
            on_progress(processed, total, "Synchronizing FACT folders");
        }
    }

    {
        let mut statement = transaction
            .prepare_cached(
                "INSERT OR IGNORE INTO link (link_id, link_name, link_type, link_description_path, related_ids)
                 VALUES (?1, '', '', ?2, '[]')",
            )
            .map_err(|error| error.to_string())?;
        for entity_id in &link_ids {
            if !existing_links.contains(entity_id) && entity_directory_exists(model_root, "LINK", entity_id)? {
                statement
                    .execute(params![entity_id.to_string(), Link::default_markdown_path(entity_id)])
                    .map_err(|error| error.to_string())?;
                inserted += 1;
            }
            processed += 1;
            on_progress(processed, total, "Synchronizing LINK folders");
        }
    }

    transaction.commit().map_err(|error| error.to_string())?;

    debug!(
        "sync_directories_to_db success: PERSON={}, EXPERIENCE={}, FACT={}, LINK={}, inserted={}",
        person_ids.len(),
        experience_ids.len(),
        fact_ids.len(),
        link_ids.len(),
        inserted
    );
    Ok(())
}

fn read_existing_ids(
    connection: &Connection,
    table: &str,
    id_column: &str,
) -> Result<HashSet<Uuid>, String> {
    let mut statement = connection
        .prepare(&format!("SELECT {id_column} FROM {table}"))
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|error| error.to_string())?;

    let mut ids = HashSet::new();
    for row in rows {
        let raw = row.map_err(|error| error.to_string())?;
        if let Ok(id) = Uuid::parse_str(raw.trim()) {
            ids.insert(id);
        }
    }
    Ok(ids)
}

/// Bootstraps a single folder-only entity row.
///
/// SEQ-04 detail reads and saves use this instead of a whole-package folder sync so
/// opening or saving one ticket stays constant-time regardless of package size.
fn ensure_entity_row(
    connection: &Connection,
    model_root: &Path,
    entity_type: &str,
    entity_id: &Uuid,
) -> Result<(), String> {
    if !model_root.join(entity_type).join(entity_id.to_string()).is_dir() {
        return Ok(());
    }

    let id = entity_id.to_string();
    let result = match entity_type {
        "PERSON" => connection.execute(
            "INSERT OR IGNORE INTO person (person_id, person_name, person_description_path, birthday, die, link_ids)
             VALUES (?1, '', ?2, '', '', '[]')",
            params![id, Person::default_markdown_path(entity_id)],
        ),
        "EXPERIENCE" => connection.execute(
            "INSERT OR IGNORE INTO experience (experience_id, person_id, experience_name, experience_description_path, parent_experience_ids, link_ids)
             VALUES (?1, '00000000-0000-0000-0000-000000000000', '', ?2, '[]', '[]')",
            params![id, Experience::default_markdown_path(entity_id)],
        ),
        "FACT" => connection.execute(
            "INSERT OR IGNORE INTO fact (fact_id, fact_name, fact_description_path, experience_ids, person_ids, link_ids)
             VALUES (?1, '', ?2, '[]', '[]', '[]')",
            params![id, Fact::default_markdown_path(entity_id)],
        ),
        "LINK" => connection.execute(
            "INSERT OR IGNORE INTO link (link_id, link_name, link_type, link_description_path, related_ids)
             VALUES (?1, '', '', ?2, '[]')",
            params![id, Link::default_markdown_path(entity_id)],
        ),
        other => return Err(format!("Unknown entity type: {other}")),
    };

    result.map(|_| ()).map_err(|error| error.to_string())
}

fn save_person_row(connection: &Connection, model_root: &Path, detail: &Person) -> Result<(), String> {
    crate::hasm::definitions::validate_external_links(&detail.link)?;
    info!("[SEQ-MD-04][EXTERNAL-LINKS] saving PERSON references; count={}", detail.link.len());
    debug!("save_person_row: person_id={}", detail.person_id);
    let description_path = sanitize_relative_path(
        &detail.person_description_path,
        Person::default_markdown_path(&detail.person_id),
    );
    write_markdown(model_root, &description_path, &detail.markdown)?;

    connection
        .execute(
            "INSERT INTO person (person_id, person_name, person_description_path, birthday, die, link_ids, link)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(person_id) DO UPDATE SET
                person_name = excluded.person_name,
                person_description_path = excluded.person_description_path,
                birthday = excluded.birthday,
                die = excluded.die,
                link_ids = excluded.link_ids,
                link = excluded.link",
            params![
                detail.person_id.to_string(),
                detail.person_name,
                description_path,
                detail.birthday,
                detail.die,
                to_json_uuid_array(&detail.link_ids),
                serde_json::to_string(&detail.link).map_err(|error| error.to_string())?,
            ],
        )
        .map_err(|error| error.to_string())?;

    Ok(())
}

fn save_experience_row(
    connection: &Connection,
    model_root: &Path,
    detail: &Experience,
) -> Result<(), String> {
    debug!("save_experience_row: experience_id={}", detail.experience_id);
    crate::hasm::definitions::validate_external_links(&detail.link)?;
    info!("[SEQ-MD-04][EXTERNAL-LINKS] saving EXPERIENCE references; count={}", detail.link.len());
    let description_path = sanitize_relative_path(
        &detail.experience_description_path,
        Experience::default_markdown_path(&detail.experience_id),
    );
    write_markdown(model_root, &description_path, &detail.markdown)?;

    connection
        .execute(
            "INSERT INTO experience (experience_id, person_id, experience_name, experience_description_path,
                                     parent_experience_ids, link_ids, link)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(experience_id) DO UPDATE SET
                person_id = excluded.person_id,
                experience_name = excluded.experience_name,
                experience_description_path = excluded.experience_description_path,
                parent_experience_ids = excluded.parent_experience_ids,
                link_ids = excluded.link_ids,
                link = excluded.link",
            params![
                detail.experience_id.to_string(),
                detail.person_id.to_string(),
                detail.experience_name,
                description_path,
                to_json_uuid_array(&detail.parent_experience_ids),
                to_json_uuid_array(&detail.link_ids),
                serde_json::to_string(&detail.link).map_err(|error| error.to_string())?,
            ],
        )
        .map_err(|error| error.to_string())?;

    Ok(())
}

fn save_fact_row(connection: &Connection, model_root: &Path, detail: &Fact) -> Result<(), String> {
    detail.verify_interval()?;
    crate::hasm::definitions::validate_external_links(&detail.link)?;
    info!("[SEQ-MD-04][EXTERNAL-LINKS] saving FACT references; count={}", detail.link.len());
    debug!("save_fact_row: fact_id={}", detail.fact_id);
    let description_path = sanitize_relative_path(
        &detail.fact_description_path,
        Fact::default_markdown_path(&detail.fact_id),
    );
    write_markdown(model_root, &description_path, &detail.markdown)?;

    connection
        .execute(
                "INSERT INTO fact (fact_id, fact_name, occurred_at, fact_description_path, experience_ids, person_ids, link_ids, link, end_time)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
             ON CONFLICT(fact_id) DO UPDATE SET
                fact_name = excluded.fact_name,
                     occurred_at = excluded.occurred_at,
                end_time = excluded.end_time,
                fact_description_path = excluded.fact_description_path,
                experience_ids = excluded.experience_ids,
                person_ids = excluded.person_ids,
                link_ids = excluded.link_ids,
                link = excluded.link",
            params![
                detail.fact_id.to_string(),
                detail.fact_name,
                detail.occurred_at,
                description_path,
                to_json_uuid_array(&detail.experience_ids),
                to_json_uuid_array(&detail.person_ids),
                to_json_uuid_array(&detail.link_ids),
                serde_json::to_string(&detail.link).map_err(|error| error.to_string())?,
                if detail.end_time.is_empty() { &detail.occurred_at } else { &detail.end_time },
            ],
        )
        .map_err(|error| error.to_string())?;

    Ok(())
}

fn save_link_row(connection: &Connection, model_root: &Path, detail: &Link) -> Result<(), String> {
    crate::hasm::definitions::validate_external_links(&detail.link)?;
    info!("[SEQ-MD-04][EXTERNAL-LINKS] saving LINK references; count={}", detail.link.len());
    debug!("save_link_row: link_id={}", detail.link_id);
    let description_path = sanitize_relative_path(
        &detail.link_description_path,
        Link::default_markdown_path(&detail.link_id),
    );
    write_markdown(model_root, &description_path, &detail.markdown)?;

    connection
        .execute(
            "INSERT INTO link (link_id, link_name, link_type, link_description_path, related_ids, link)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(link_id) DO UPDATE SET
                link_name = excluded.link_name,
                link_type = excluded.link_type,
                link_description_path = excluded.link_description_path,
                related_ids = excluded.related_ids,
                link = excluded.link",
            params![
                detail.link_id.to_string(),
                detail.link_name,
                detail.link_type,
                description_path,
                to_json_uuid_array(&detail.related_ids),
                serde_json::to_string(&detail.link).map_err(|error| error.to_string())?,
            ],
        )
        .map_err(|error| error.to_string())?;

    Ok(())
}

fn list_people(connection: &Connection) -> Result<Vec<EntitySummary>, String> {
    let mut statement = connection
        .prepare(
            "SELECT person_id, person_name, birthday, die
             FROM person ORDER BY COALESCE(NULLIF(person_name, ''), person_id)",
        )
        .map_err(|error| error.to_string())?;

    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })
        .map_err(|error| error.to_string())?;

    let mut items = Vec::new();
    for row in rows {
        let (person_id, person_name, birthday, die) = row.map_err(|error| error.to_string())?;
        let person = Person {
            link: Vec::new(),
            person_id: parse_uuid_or_nil(&person_id)?,
            person_name,
            person_description_path: String::new(),
            birthday,
            die,
            link_ids: Vec::new(),
            markdown: String::new(),
            markdown_path: String::new(),
        };

        items.push(EntitySummary {
            id: person.person_id.to_string(),
            title: person.title(),
            subtitle: person.subtitle(),
        });
    }

    Ok(items)
}

fn list_experiences(connection: &Connection) -> Result<Vec<EntitySummary>, String> {
    let mut statement = connection
        .prepare(
            "SELECT experience_id, person_id, experience_name
             FROM experience ORDER BY COALESCE(NULLIF(experience_name, ''), experience_id)",
        )
        .map_err(|error| error.to_string())?;

    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(|error| error.to_string())?;

    let mut items = Vec::new();
    for row in rows {
        let (experience_id, person_id, experience_name) = row.map_err(|error| error.to_string())?;
        let experience = Experience {
            link: Vec::new(),
            experience_id: parse_uuid_or_nil(&experience_id)?,
            person_id: parse_uuid_or_nil(&person_id)?,
            experience_name,
            experience_description_path: String::new(),
            parent_experience_ids: Vec::new(),
            link_ids: Vec::new(),
            markdown: String::new(),
            markdown_path: String::new(),
        };

        items.push(EntitySummary {
            id: experience.experience_id.to_string(),
            title: experience.title(),
            subtitle: experience.subtitle(),
        });
    }

    Ok(items)
}

fn list_facts(connection: &Connection) -> Result<Vec<EntitySummary>, String> {
    let mut statement = connection
        .prepare(
            "SELECT fact_id, fact_name, occurred_at, person_ids, link_ids
             FROM fact ORDER BY COALESCE(NULLIF(fact_name, ''), fact_id)",
        )
        .map_err(|error| error.to_string())?;

    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
            ))
        })
        .map_err(|error| error.to_string())?;

    let mut items = Vec::new();
    for row in rows {
        let (fact_id, fact_name, occurred_at, person_ids, link_ids) = row.map_err(|error| error.to_string())?;
        let fact = Fact {
            link: Vec::new(),
            end_time: String::new(),
            fact_id: parse_uuid_or_nil(&fact_id)?,
            fact_name,
            occurred_at,
            fact_description_path: String::new(),
            experience_ids: Vec::new(),
            person_ids: parse_json_uuid_array(&person_ids),
            link_ids: parse_json_uuid_array(&link_ids),
            markdown: String::new(),
            markdown_path: String::new(),
        };

        items.push(EntitySummary {
            id: fact.fact_id.to_string(),
            title: fact.title(),
            subtitle: fact.subtitle(),
        });
    }

    Ok(items)
}

fn list_links(connection: &Connection) -> Result<Vec<EntitySummary>, String> {
    let mut statement = connection
        .prepare(
            "SELECT link_id, link_name, link_type FROM link ORDER BY COALESCE(NULLIF(link_name, ''), link_id)",
        )
        .map_err(|error| error.to_string())?;

    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })
        .map_err(|error| error.to_string())?;

    let mut items = Vec::new();
    for row in rows {
        let (link_id, link_name, link_type) = row.map_err(|error| error.to_string())?;
        let link = Link {
            link: Vec::new(),
            link_id: parse_uuid_or_nil(&link_id)?,
            link_name,
            link_type,
            link_description_path: String::new(),
            related_ids: Vec::new(),
            markdown: String::new(),
            markdown_path: String::new(),
        };

        items.push(EntitySummary {
            id: link.link_id.to_string(),
            title: link.title(),
            subtitle: link.subtitle(),
        });
    }

    Ok(items)
}

fn load_people(
    connection: &Connection,
    model_root: &Path,
    include_markdown: bool,
    loaded: &mut usize,
    total: usize,
    on_progress: &mut ProgressFn,
) -> Result<Vec<Person>, String> {
    let mut statement = connection
        .prepare(
            "SELECT person_id, person_name, person_description_path, birthday, die, link_ids, link
             FROM person ORDER BY COALESCE(NULLIF(person_name, ''), person_id)",
        )
        .map_err(|error| error.to_string())?;

    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
            ))
        })
        .map_err(|error| error.to_string())?;

    let mut people = Vec::new();
    for row in rows {
        let (person_id, person_name, description_path, birthday, die, link_ids, link) =
            row.map_err(|error| error.to_string())?;

        people.push(Person {
            link: parse_external_links(&link)?,
            person_id: parse_uuid_or_nil(&person_id)?,
            person_name,
            person_description_path: description_path.clone(),
            birthday,
            die,
            link_ids: parse_json_uuid_array(&link_ids),
            markdown: read_markdown_if(model_root, &description_path, include_markdown),
            markdown_path: resolve_markdown_path(model_root, &description_path)
                .to_string_lossy()
                .to_string(),
        });
        *loaded += 1;
        on_progress(*loaded, total, "Loading PERSON records");
    }

    Ok(people)
}

fn load_experiences(
    connection: &Connection,
    model_root: &Path,
    include_markdown: bool,
    loaded: &mut usize,
    total: usize,
    on_progress: &mut ProgressFn,
) -> Result<Vec<Experience>, String> {
    let mut statement = connection
        .prepare(
            "SELECT experience_id, person_id, experience_name, experience_description_path,
                    parent_experience_ids, link_ids, link
             FROM experience ORDER BY COALESCE(NULLIF(experience_name, ''), experience_id)",
        )
        .map_err(|error| error.to_string())?;

    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
            ))
        })
        .map_err(|error| error.to_string())?;

    let mut experiences = Vec::new();
    for row in rows {
        let (
            experience_id,
            person_id,
            experience_name,
            description_path,
            parent_experience_ids,
            link_ids,
            link,
        ) = row.map_err(|error| error.to_string())?;

        experiences.push(Experience {
            link: parse_external_links(&link)?,
            experience_id: parse_uuid_or_nil(&experience_id)?,
            person_id: parse_uuid_or_nil(&person_id)?,
            experience_name,
            experience_description_path: description_path.clone(),
            parent_experience_ids: parse_json_uuid_array(&parent_experience_ids),
            link_ids: parse_json_uuid_array(&link_ids),
            markdown: read_markdown_if(model_root, &description_path, include_markdown),
            markdown_path: resolve_markdown_path(model_root, &description_path)
                .to_string_lossy()
                .to_string(),
        });
        *loaded += 1;
        on_progress(*loaded, total, "Loading EXPERIENCE records");
    }

    Ok(experiences)
}

fn load_facts(
    connection: &Connection,
    model_root: &Path,
    include_markdown: bool,
    loaded: &mut usize,
    total: usize,
    on_progress: &mut ProgressFn,
) -> Result<Vec<Fact>, String> {
    let mut statement = connection
        .prepare(
            "SELECT fact_id, fact_name, occurred_at, fact_description_path, experience_ids, person_ids, link_ids, link, end_time
             FROM fact ORDER BY COALESCE(NULLIF(fact_name, ''), fact_id)",
        )
        .map_err(|error| error.to_string())?;

    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, String>(7)?,
                row.get::<_, String>(8)?,
            ))
        })
        .map_err(|error| error.to_string())?;

    let mut facts = Vec::new();
    for row in rows {
        let (fact_id, fact_name, occurred_at, description_path, experience_ids, person_ids, link_ids, link, end_time) =
            row.map_err(|error| error.to_string())?;

        facts.push(Fact {
            link: parse_external_links(&link)?,
            fact_id: parse_uuid_or_nil(&fact_id)?,
            fact_name,
            occurred_at,
            end_time,
            fact_description_path: description_path.clone(),
            experience_ids: parse_json_uuid_array(&experience_ids),
            person_ids: parse_json_uuid_array(&person_ids),
            link_ids: parse_json_uuid_array(&link_ids),
            markdown: read_markdown_if(model_root, &description_path, include_markdown),
            markdown_path: resolve_markdown_path(model_root, &description_path)
                .to_string_lossy()
                .to_string(),
        });
        *loaded += 1;
        on_progress(*loaded, total, "Loading FACT records");
    }

    Ok(facts)
}

fn load_links(
    connection: &Connection,
    model_root: &Path,
    include_markdown: bool,
    loaded: &mut usize,
    total: usize,
    on_progress: &mut ProgressFn,
) -> Result<Vec<Link>, String> {
    let mut statement = connection
        .prepare(
            "SELECT link_id, link_name, link_type, link_description_path, related_ids, link
             FROM link ORDER BY COALESCE(NULLIF(link_name, ''), link_id)",
        )
        .map_err(|error| error.to_string())?;

    let rows = statement
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, String>(4)?,
                row.get::<_, String>(5)?,
            ))
        })
        .map_err(|error| error.to_string())?;

    let mut links = Vec::new();
    for row in rows {
        let (link_id, link_name, link_type, description_path, related_ids, link) =
            row.map_err(|error| error.to_string())?;

        links.push(Link {
            link: parse_external_links(&link)?,
            link_id: parse_uuid_or_nil(&link_id)?,
            link_name,
            link_type,
            link_description_path: description_path.clone(),
            related_ids: parse_json_uuid_array(&related_ids),
            markdown: read_markdown_if(model_root, &description_path, include_markdown),
            markdown_path: resolve_markdown_path(model_root, &description_path)
                .to_string_lossy()
                .to_string(),
        });
        *loaded += 1;
        on_progress(*loaded, total, "Loading LINK records");
    }

    Ok(links)
}

fn parse_external_links(value: &str) -> Result<Vec<String>, String> {
    let links = serde_json::from_str::<Vec<String>>(value)
        .map_err(|error| format!("ERR_INVALID_EXTERNAL_LINK_DATA: {error}"))?;
    crate::hasm::definitions::validate_external_links(&links)?;
    Ok(links)
}

#[cfg(test)]
mod external_link_tests {
    use super::*;

    // TC-01-RUST-LINK-001
    #[test]
    fn migrates_legacy_link_columns_idempotently_without_changing_relationships() {
        let connection = Connection::open_in_memory().unwrap();
        ensure_schema(&connection).unwrap();
        for table in ["person", "experience", "fact", "link"] {
            connection.execute(&format!("ALTER TABLE {table} DROP COLUMN link"), []).unwrap();
            let id_column = format!("{table}_id");
            connection.execute(&format!("INSERT INTO {table} ({id_column}) VALUES (?1)"), ["legacy-id"]).unwrap();
        }
        connection.execute("UPDATE person SET person_name = 'Ada', link_ids = '[\"11111111-1111-1111-1111-111111111111\"]'", []).unwrap();
        ensure_schema(&connection).unwrap();
        ensure_schema(&connection).unwrap();
        for table in ["person", "experience", "fact", "link"] {
            let links: String = connection.query_row(&format!("SELECT link FROM {table}"), [], |row| row.get(0)).unwrap();
            assert_eq!(links, "[]");
        }
        let retained: (String, String) = connection.query_row("SELECT person_name, link_ids FROM person", [], |row| Ok((row.get(0)?, row.get(1)?))).unwrap();
        assert_eq!(retained, ("Ada".into(), "[\"11111111-1111-1111-1111-111111111111\"]".into()));
    }

    #[test]
    fn rejects_corrupt_external_link_storage_instead_of_returning_empty_arrays() {
        for value in ["null", "{}", "[1]", "not-json", "[\"file:///secret\"]"] {
            assert!(parse_external_links(value).is_err(), "{value}");
        }
    }

    #[test]
    fn external_links_survive_full_model_read_and_save() {
        let demo = crate::hasm::visualizer_commands::create_test_workspace_fixture().unwrap();
        let mut model = read_model_database(&demo.path).unwrap();
        let urls = vec!["https://example.org/path?q=value#fragment".to_string(), "https://x.com/test/status/1".to_string()];
        for links in model.people.iter_mut().map(|entity| &mut entity.link)
            .chain(model.experiences.iter_mut().map(|entity| &mut entity.link))
            .chain(model.facts.iter_mut().map(|entity| &mut entity.link))
            .chain(model.links.iter_mut().map(|entity| &mut entity.link)) {
            *links = urls.clone();
        }
        save_model_database(&demo.path, &model).unwrap();
        let model = read_model_database_with_progress(&demo.path, false, &mut |_, _, _| {}).unwrap();
        for links in model.people.iter().map(|entity| &entity.link)
            .chain(model.experiences.iter().map(|entity| &entity.link))
            .chain(model.facts.iter().map(|entity| &entity.link))
            .chain(model.links.iter().map(|entity| &entity.link)) {
            assert_eq!(links, &urls);
        }
        fs::remove_dir_all(demo.path).unwrap();
    }
}

#[cfg(test)]
mod workspace_overview_tests {
    use super::*;
    use serde_json::json;

    /// Builds a minimal workspace with two folder-only PERSON entities.
    fn overview_fixture() -> (PathBuf, Uuid, Uuid) {
        let root = std::env::temp_dir().join(format!("hasm-seq-02-overview-{}", Uuid::new_v4()));
        for entity_type in ENTITY_TYPES {
            fs::create_dir_all(root.join(entity_type)).unwrap();
        }
        let named = Uuid::from_u128(0xA1);
        let unnamed = Uuid::from_u128(0xA2);
        for id in [named, unnamed] {
            let folder = root.join("PERSON").join(id.to_string());
            fs::create_dir_all(&folder).unwrap();
            fs::write(folder.join("main.md"), "# Overview fixture").unwrap();
        }
        (root, named, unnamed)
    }

    // TC-02-RUST-007: [REQ-02-DATA-006][REQ-02-DATA-007] open_hasm_model returns per-type
    // sections/counts and EntitySummary rows whose title falls back to the UUID.
    #[test]
    fn returns_sections_counts_and_uuid_fallback_titles() {
        let (root, named, unnamed) = overview_fixture();
        {
            let connection = open_connection(&root).unwrap();
            sync_directories_to_db(&connection, &root).unwrap();
            connection
                .execute(
                    "UPDATE person SET person_name = 'Ada', birthday = '1815-12-10' WHERE person_id = ?1",
                    [named.to_string()],
                )
                .unwrap();
        }

        let workspace = open_hasm_model(&root.to_string_lossy()).unwrap();
        assert_eq!(workspace.model_root, root.to_string_lossy().to_string());
        assert_eq!(workspace.sections.len(), 4);
        for entity_type in ENTITY_TYPES {
            assert!(workspace.sections.contains_key(entity_type), "missing section {entity_type}");
        }
        assert_eq!(workspace.counts.get("PERSON"), Some(&2));
        for entity_type in ["EXPERIENCE", "FACT", "LINK"] {
            assert_eq!(workspace.counts.get(entity_type), Some(&0), "{entity_type} count");
            assert!(workspace.sections.get(entity_type).unwrap().is_empty());
        }

        let people = workspace.sections.get("PERSON").unwrap();
        let ada = people.iter().find(|entry| entry.id == named.to_string()).unwrap();
        assert_eq!(ada.title, "Ada");
        assert_eq!(ada.subtitle, "1815-12-10");
        // [REQ-02-DATA-007] unnamed entities fall back to the UUID for title and subtitle.
        let anonymous = people.iter().find(|entry| entry.id == unnamed.to_string()).unwrap();
        assert_eq!(anonymous.title, unnamed.to_string());
        assert_eq!(anonymous.subtitle, unnamed.to_string());

        // Serialized payload contract: camelCase keys for the frontend.
        let value = serde_json::to_value(&workspace).unwrap();
        assert!(value.get("modelRoot").is_some());
        assert!(value.get("sections").is_some());
        assert!(value.get("counts").is_some());
        let row = &value["sections"]["PERSON"][0];
        for key in ["id", "title", "subtitle"] {
            assert!(row.get(key).is_some(), "EntitySummary row missing key {key}");
        }
        fs::remove_dir_all(root).unwrap();
    }

    // TC-02-RUST-008: [REQ-02-DATA-006][REQ-02-DATA-007] invalid roots are refused and
    // malformed overview payloads never deserialize into partially valid structures.
    #[test]
    fn refuses_invalid_roots_and_malformed_overview_payloads() {
        let missing = std::env::temp_dir().join(format!("hasm-seq-02-overview-missing-{}", Uuid::new_v4()));
        let error = open_hasm_model(&missing.to_string_lossy()).unwrap_err();
        assert!(error.contains("does not exist"), "{error}");

        // A root lacking a required entity folder is refused before any DB work.
        let partial = std::env::temp_dir().join(format!("hasm-seq-02-overview-partial-{}", Uuid::new_v4()));
        fs::create_dir_all(partial.join("PERSON")).unwrap();
        let error = open_hasm_model(&partial.to_string_lossy()).unwrap_err();
        assert!(error.contains("Missing required folder"), "{error}");
        fs::remove_dir_all(partial).unwrap();

        assert!(serde_json::from_value::<EntitySummary>(json!({ "id": 7 })).is_err());
        assert!(serde_json::from_value::<EntitySummary>(json!({ "id": "x", "title": "y" })).is_err());
        assert!(serde_json::from_value::<ModelWorkspace>(json!({ "modelRoot": "x", "sections": {} })).is_err());
    }
}

fn read_entity_directories(model_root: &Path, entity_type: &str) -> Result<Vec<Uuid>, String> {
    debug!(
        "read_entity_directories start: root={}, entity_type={}",
        model_root.display(),
        entity_type
    );

    // Step 1. Walk the target entity directory.
    let entity_path = model_root.join(entity_type);
    let mut entity_ids = Vec::new();
    let entries = fs::read_dir(&entity_path)
        .map_err(|error| format!("Failed to read {}: {error}", entity_path.display()))?;

    // Step 2. Collect child folder names as UUID entity IDs.
    for entry in entries {
        let entry = entry.map_err(|error| format!("Failed to inspect directory entry: {error}"))?;
        // `file_type()` comes from the directory listing itself, unlike `path().is_dir()`
        // which costs an extra stat syscall for each of the package's entity folders.
        let is_directory = entry
            .file_type()
            .map_err(|error| format!("Failed to inspect directory entry: {error}"))?
            .is_dir();
        if is_directory {
            let raw_id = entry.file_name().to_string_lossy().to_string();
            let parsed_id = parse_uuid(&raw_id)?;
            entity_ids.push(parsed_id);
        }
    }

    // Step 3. Sort and return deterministic entity ID list.
    entity_ids.sort_unstable();
    debug!(
        "read_entity_directories success: entity_type={}, count={}",
        entity_type,
        entity_ids.len()
    );
    Ok(entity_ids)
}

fn read_markdown(model_root: &Path, relative_path: &str) -> String {
    let path = resolve_markdown_path(model_root, relative_path);
    fs::read_to_string(path).unwrap_or_default()
}

fn read_markdown_if(model_root: &Path, relative_path: &str, include_markdown: bool) -> String {
    if include_markdown {
        read_markdown(model_root, relative_path)
    } else {
        String::new()
    }
}

fn write_markdown(model_root: &Path, relative_path: &str, markdown: &str) -> Result<(), String> {
    debug!(
        "write_markdown start: root={}, relative_path={}",
        model_root.display(),
        relative_path
    );

    let path = resolve_markdown_path(model_root, relative_path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            format!(
                "Failed to create markdown directory {}: {error}",
                parent.display()
            )
        })?;
    }
    fs::write(&path, markdown).map_err(|error| {
        error!("write_markdown failed: path={}, error={}", path.display(), error);
        format!("Failed to write {}: {error}", path.display())
    })?;

    debug!("write_markdown success: {}", path.display());
    Ok(())
}

fn resolve_markdown_path(model_root: &Path, relative_path: &str) -> PathBuf {
    let normalized = sanitize_relative_path(relative_path, String::new());
    if normalized.is_empty() {
        model_root.join("main.md")
    } else {
        model_root.join(normalized)
    }
}

fn sanitize_relative_path(value: &str, fallback: String) -> String {
    let normalized = value.trim().replace('\\', "/");
    if normalized.is_empty() {
        fallback
    } else {
        normalized
    }
}

fn parse_uuid(value: &str) -> Result<Uuid, String> {
    Uuid::parse_str(value.trim()).map_err(|error| {
        error!("Invalid UUID '{}': {}", value, error);
        format!("Invalid UUID '{value}': {error}")
    })
}

fn parse_uuid_or_nil(value: &str) -> Result<Uuid, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        Ok(Uuid::nil())
    } else {
        parse_uuid(trimmed)
    }
}

fn parse_json_uuid_array(value: &str) -> Vec<Uuid> {
    serde_json::from_str::<Vec<String>>(value)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|raw| Uuid::parse_str(raw.trim()).ok())
        .collect()
}

fn to_json_uuid_array(values: &[Uuid]) -> String {
    let text_values: Vec<String> = values.iter().map(ToString::to_string).collect();
    serde_json::to_string(&text_values).unwrap_or_else(|_| "[]".to_string())
}
