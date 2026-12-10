//! Every JSON wire example in the public docs parses as an SDK client or server message and
//! serializes back to exactly the documented frame, as `acta-ws-protocol` checks it.
use std::path::{Path, PathBuf};

use acta_maker_sdk::ws::types::{ClientMessage, ServerMessage};
use serde_json::Value;

fn docs_dir() -> PathBuf {
    std::env::var_os("ACTA_DOCS_DIR").map_or_else(
        || {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../public-docs")
                .to_path_buf()
        },
        PathBuf::from,
    )
}

fn markdown_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            markdown_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "md") {
            out.push(path);
        }
    }
}

fn json_blocks(source: &str) -> Vec<String> {
    let mut blocks = Vec::new();
    let mut current: Option<String> = None;
    for line in source.lines() {
        match current.as_mut() {
            None if line.trim_start() == "```json" => current = Some(String::new()),
            None => {}
            Some(_) if line.trim_start() == "```" => blocks.extend(current.take()),
            Some(block) => {
                block.push_str(line);
                block.push('\n');
            }
        }
    }
    blocks
}

fn round_trip(frame: &Value) -> Result<Value, String> {
    serde_json::from_value::<ClientMessage>(frame.clone())
        .map(|message| serde_json::to_value(message).unwrap())
        .or_else(|client| {
            serde_json::from_value::<ServerMessage>(frame.clone())
                .map(|message| serde_json::to_value(message).unwrap())
                .map_err(|server| format!("client: {client}; server: {server}"))
        })
}

#[test]
fn public_doc_frames_round_trip() {
    let dir = docs_dir();
    if !dir.is_dir() {
        assert!(
            std::env::var_os("ACTA_REQUIRE_SIBLINGS").is_none_or(|v| v != "1"),
            "public-docs is missing and ACTA_REQUIRE_SIBLINGS=1"
        );
        eprintln!("public-docs absent; skipping");
        return;
    }
    let mut files = Vec::new();
    markdown_files(&dir, &mut files);
    files.sort();
    let mut errors = Vec::new();
    let mut frames = 0;
    for file in &files {
        let source = std::fs::read_to_string(file).unwrap();
        let name = file.strip_prefix(&dir).unwrap().display();
        for block in json_blocks(&source) {
            let value: Value = match serde_json::from_str(&block) {
                Ok(value) => value,
                Err(error) => {
                    errors.push(format!("{name}: invalid JSON block: {error}"));
                    continue;
                }
            };
            let Some(tag) = value["type"].as_str() else {
                continue;
            };
            if !tag.starts_with(char::is_uppercase) {
                continue;
            }
            frames += 1;
            match round_trip(&value) {
                Ok(again) if again == value => {}
                Ok(again) => errors.push(format!("{name} {tag}: serializes as {again}")),
                Err(error) => errors.push(format!("{name} {tag}: {error}")),
            }
        }
    }
    assert!(errors.is_empty(), "{}", errors.join("\n"));
    assert!(frames > 0, "no wire examples found in {}", dir.display());
}
