//! SEQ-MD-03: local entity content search without sending the corpus to the WebView.
use crate::hasm::types::ModelDatabase;
use serde::Serialize;
use std::fs;
use std::path::Path;

/// [REQ-03-RULE-025] One typed entity result, with the fields that matched.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EntitySearchResult {
    pub entity_type: String,
    pub id: String,
    pub title: String,
    pub matches: Vec<String>,
}

/// [REQ-03-RULE-025] Search results and explicit incomplete-search warnings.
#[derive(Serialize)]
pub struct EntitySearchResponse {
    pub results: Vec<EntitySearchResult>,
    pub warnings: Vec<String>,
}

/// [REQ-03-RULE-025] Case-insensitive literal search on a blocking worker.
#[tauri::command]
pub async fn search_entities(model_root: String, model: ModelDatabase, query: String) -> Result<EntitySearchResponse, String> {
    log::info!("[SEQ-MD-03][SEARCH] starting local entity search");
    let response = tauri::async_runtime::spawn_blocking(move || search(&model_root, model, &query))
        .await.map_err(|error| format!("Search worker failed: {error}"))
        .and_then(|result| result);
    match &response {
        Ok(value) => log::info!("[SEQ-MD-03][SEARCH] completed: {} results, {} warnings", value.results.len(), value.warnings.len()),
        Err(error) => log::error!("[SEQ-MD-03][SEARCH] failed: {error}"),
    }
    response
}

fn search(root: &str, model: ModelDatabase, query: &str) -> Result<EntitySearchResponse, String> {
    let query = query.trim().to_lowercase();
    if query.is_empty() { return Err("Enter a search word.".into()); }
    let root = fs::canonicalize(root).map_err(|error| format!("Cannot open search workspace: {error}"))?;
    let value = serde_json::to_value(model).map_err(|error| error.to_string())?;
    let mut response = EntitySearchResponse { results: vec![], warnings: vec![] };
    for (collection, entity_type, prefix) in [
        ("people", "PERSON", "person"), ("experiences", "EXPERIENCE", "experience"),
        ("facts", "FACT", "fact"), ("links", "LINK", "link"),
    ] {
        for entity in value[collection].as_array().ok_or("Invalid search model")? {
            let id = entity[format!("{prefix}Id")].as_str().ok_or("Invalid entity ID")?;
            let id = uuid::Uuid::parse_str(id).map_err(|error| error.to_string())?.to_string();
            let title = entity[format!("{prefix}Name")].as_str().filter(|name| !name.is_empty()).unwrap_or(&id).to_string();
            let mut matches = vec![];
            if title.to_lowercase().contains(&query) { matches.push("Name".into()); }
            let path = entity["markdownPath"].as_str().ok_or("Missing Markdown path")?;
            match safe_text(&root, Path::new(path)) {
                Ok(text) if text.to_lowercase().contains(&query) => matches.push("Markdown / asset alias".into()),
                Ok(_) => {}
                Err(error) => response.warnings.push(format!("{entity_type} {title}: {error}")),
            }
            let assets = root.join(entity_type).join(&id).join("assets");
            scan_assets(&root, &assets, &query, &mut matches, &mut response.warnings)?;
            if !matches.is_empty() {
                response.results.push(EntitySearchResult { entity_type: entity_type.into(), id, title, matches });
            }
        }
    }
    Ok(response)
}

fn safe_text(root: &Path, path: &Path) -> Result<String, String> {
    let path = fs::canonicalize(if path.is_absolute() { path.to_path_buf() } else { root.join(path) })
        .map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
    if !path.starts_with(root) { return Err("Search path is outside the workspace.".into()); }
    let size = fs::metadata(&path).map_err(|error| error.to_string())?.len();
    if size > 2 * 1024 * 1024 { return Err(format!("Text file exceeds 2 MiB: {}", path.display())); }
    fs::read_to_string(&path).map_err(|error| format!("Cannot read UTF-8 text {}: {error}", path.display()))
}

fn scan_assets(root: &Path, directory: &Path, query: &str, matches: &mut Vec<String>, warnings: &mut Vec<String>) -> Result<(), String> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => { warnings.push(format!("Cannot search {}: {error}", directory.display())); return Ok(()); }
    };
    for entry in entries {
        let entry = entry.map_err(|error| error.to_string())?;
        let kind = entry.file_type().map_err(|error| error.to_string())?;
        if kind.is_symlink() {
            warnings.push(format!("Skipped symbolic link: {}", entry.path().display()));
            continue;
        }
        let path = entry.path();
        let canonical = fs::canonicalize(&path).map_err(|error| error.to_string())?;
        if !canonical.starts_with(root) { warnings.push("Skipped asset outside workspace.".into()); continue; }
        if entry.file_name().to_string_lossy().to_lowercase().contains(query) {
            matches.push(format!("Asset filename: {}", path.strip_prefix(root).unwrap_or(&path).display()));
        }
        if kind.is_dir() { scan_assets(root, &path, query, matches, warnings)?; }
        else if kind.is_file() && matches!(path.extension().and_then(|ext| ext.to_str()).map(str::to_ascii_lowercase).as_deref(),
            Some("txt" | "md" | "csv" | "json" | "xml" | "html" | "htm" | "svg" | "yaml" | "yml" | "log")) {
            match safe_text(root, &path) {
                Ok(text) if text.to_lowercase().contains(query) => matches.push(format!("Asset text: {}", path.strip_prefix(root).unwrap_or(&path).display())),
                Ok(_) => {}
                Err(error) => warnings.push(error),
            }
        }
    }
    Ok(())
}
