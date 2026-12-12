use crate::errors::AppError;
use crate::models::note::NoteContent;
use crate::services::fs_service;
use std::path::Path;

/// Reads a note from the configured root, rejecting anything that is not
/// Markdown. Both runtimes go through this so the desktop command cannot drift
/// from the web route and render a binary document as note text.
pub async fn read_markdown_note(data_dir: &Path, path: &str) -> Result<NoteContent, AppError> {
    let resolved = fs_service::resolve_note_path(data_dir, path).await?;
    if !fs_service::is_markdown_path(&resolved) {
        return Err(AppError::InvalidInput(format!(
            "Not a Markdown file: {path}"
        )));
    }
    let content = fs_service::read_file_content(&resolved.to_string_lossy()).await?;
    Ok(extract_metadata(&content, path))
}

pub fn extract_metadata(content: &str, path: &str) -> NoteContent {
    let metadata = extract_frontmatter(content);
    let title = extract_title(content, path, &metadata);
    NoteContent {
        path: path.to_string(),
        title,
        content: extract_body_content(content),
        metadata,
    }
}

fn extract_title(
    content: &str,
    path: &str,
    metadata: &std::collections::HashMap<String, String>,
) -> String {
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(stripped) = trimmed.strip_prefix("# ") {
            return stripped.trim().to_string();
        }
    }
    if let Some(title) = metadata
        .get("title")
        .filter(|title| !title.trim().is_empty())
    {
        return title.trim().to_string();
    }
    std::path::Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Untitled")
        .to_string()
}

fn extract_frontmatter(content: &str) -> std::collections::HashMap<String, String> {
    let mut metadata = std::collections::HashMap::new();
    if let Some(stripped) = content.strip_prefix("---") {
        let end = stripped.find("---");
        if let Some(pos) = end {
            let frontmatter = &content[3..pos + 3];
            for line in frontmatter.lines() {
                if let Some((key, value)) = line.split_once(':') {
                    metadata.insert(key.trim().to_string(), normalize_frontmatter_value(value));
                }
            }
        }
    }
    metadata
}

pub fn extract_body_content(content: &str) -> String {
    let Some(stripped) = content.strip_prefix("---") else {
        return content.to_string();
    };
    let Some(pos) = stripped.find("---") else {
        return content.to_string();
    };
    stripped[pos + 3..].trim_start().to_string()
}

fn normalize_frontmatter_value(value: &str) -> String {
    let value = value.trim();
    if value.len() >= 2 {
        let mut chars = value.chars();
        let first = chars.next();
        let last = chars.next_back();
        if matches!(
            (first, last),
            (Some('"'), Some('"')) | (Some('\''), Some('\''))
        ) {
            return chars.as_str().to_string();
        }
    }
    value.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::config;
    use std::fs as std_fs;

    fn temp_workspace(test_name: &str) -> (std::path::PathBuf, std::path::PathBuf) {
        let base = std::env::temp_dir()
            .join("knowtequiz-note-tests")
            .join(test_name)
            .join(uuid::Uuid::new_v4().to_string());
        let data_dir = base.join("data");
        let root = base.join("notes");
        std_fs::create_dir_all(&data_dir).expect("data dir should be created");
        std_fs::create_dir_all(&root).expect("notes dir should be created");

        let mut settings =
            config::get_settings_path(&data_dir).expect("default settings should be written");
        settings.workspace.root_path = Some(root.to_string_lossy().to_string());
        config::save_settings_path(&data_dir, &settings).expect("settings should be saved");

        (data_dir, root)
    }

    #[tokio::test]
    async fn read_markdown_note_returns_note_content() {
        let (data_dir, root) = temp_workspace("read_markdown_note_returns_note_content");
        let note_path = root.join("ownership.md");
        std_fs::write(&note_path, "# Ownership\n\nMoves transfer values.")
            .expect("note should be written");

        let note = read_markdown_note(&data_dir, note_path.to_string_lossy().as_ref())
            .await
            .expect("markdown note should be readable");

        assert_eq!(note.title, "Ownership");
        assert_eq!(note.content, "# Ownership\n\nMoves transfer values.");
    }

    #[tokio::test]
    async fn read_markdown_note_rejects_non_markdown_files() {
        let (data_dir, root) = temp_workspace("read_markdown_note_rejects_non_markdown_files");
        let doc_path = root.join("paper.pdf");
        std_fs::write(&doc_path, b"%PDF-1.7 binary").expect("document should be written");

        let error = read_markdown_note(&data_dir, doc_path.to_string_lossy().as_ref())
            .await
            .expect_err("non-markdown file should be rejected");

        assert!(matches!(error, AppError::InvalidInput(_)));
    }

    #[test]
    fn extract_metadata_uses_frontmatter_title_when_note_has_no_heading() {
        let note = extract_metadata(
            "---\ntitle: Rust Ownership\nsource: book\n---\n\nOwnership notes.",
            "/notes/ownership.md",
        );

        assert_eq!(note.title, "Rust Ownership");
        assert_eq!(
            note.metadata.get("source").map(String::as_str),
            Some("book")
        );
    }

    #[test]
    fn extract_metadata_unquotes_frontmatter_scalar_values() {
        let note = extract_metadata(
            "---\ntitle: \"Rust Ownership\"\nsource: 'book'\n---\n\nOwnership notes.",
            "/notes/ownership.md",
        );

        assert_eq!(note.title, "Rust Ownership");
        assert_eq!(
            note.metadata.get("source").map(String::as_str),
            Some("book")
        );
    }

    #[test]
    fn extract_metadata_returns_body_without_frontmatter() {
        let note = extract_metadata(
            "---\ntitle: Rust Ownership\ntags: rust\n---\n\n# Ownership\n\nMoves transfer values.",
            "/notes/ownership.md",
        );

        assert_eq!(note.content, "# Ownership\n\nMoves transfer values.");
        assert!(!note.content.contains("tags: rust"));
    }

    #[test]
    fn extract_metadata_prefers_heading_over_frontmatter_title() {
        let note = extract_metadata(
            "---\ntitle: Frontmatter Title\n---\n\n# Heading Title\n\nBody.",
            "/notes/ownership.md",
        );

        assert_eq!(note.title, "Heading Title");
    }
}
