use crate::{
    Result,
    reader::{Kind, Response},
};
use regex::Regex;
use std::{collections::BTreeSet, env, fs, path::PathBuf, sync::LazyLock};

static CONTROL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]").unwrap());

pub fn valid_text(text: &str, limit: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= limit && !CONTROL.is_match(text)
}

pub fn literal(text: &str) -> String {
    let safe = CONTROL.replace_all(text, " ").replace('@', "＠");
    let longest = safe.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let ticks = "`".repeat(longest + 1);
    // A table delimiter must be escaped outside any code span.
    safe.split('|')
        .map(|s| {
            if s.is_empty() {
                String::new()
            } else {
                format!("{ticks} {s} {ticks}")
            }
        })
        .collect::<Vec<_>>()
        .join("&#124;")
}

fn headings<'a>(lines: &[&'a str]) -> Vec<Option<&'a str>> {
    static HEADING: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#{1,6}\s+(.+)").unwrap());
    static CLOSING_HASHES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+#+\s*$").unwrap());
    let mut title = None;
    let mut fence: Option<(u8, usize)> = None;
    lines
        .iter()
        .map(|&line| {
            let body = line.trim_start_matches(' ');
            if line.len() - body.len() <= 3 {
                let marker = body.as_bytes().first().copied();
                let width = body.bytes().take_while(|b| Some(*b) == marker).count();
                if let Some((ch, min)) = fence {
                    if marker == Some(ch) && width >= min && body[width..].trim().is_empty() {
                        fence = None;
                    }
                } else if matches!(marker, Some(b'`' | b'~')) && width >= 3 {
                    fence = marker.map(|ch| (ch, width));
                } else if let Some(capture) = HEADING.captures(body) {
                    let heading = capture.get(1).unwrap().as_str();
                    let end = CLOSING_HASHES
                        .find(heading)
                        .map_or(heading.len(), |m| m.start());
                    title = Some(heading[..end].trim());
                }
            }
            title
        })
        .collect()
}

pub fn page(path: &str, lines: &[&str], names: &[&str], responses: &[Option<Response>]) -> String {
    let mut rows = vec![
        format!("### {}", literal(path)),
        String::new(),
        "| 読者 | 読んで理解したこと |".into(),
        "| --- | --- |".into(),
    ];
    for (name, response) in names.iter().zip(responses) {
        let summary = response
            .as_ref()
            .map_or_else(|| "未取得".into(), |r| literal(&r.summary));
        rows.push(format!("| {name} | {summary} |"));
    }
    let locations: BTreeSet<_> = responses
        .iter()
        .flatten()
        .flat_map(|r| r.notes.iter().map(|n| n.line))
        .collect();
    if !locations.is_empty() {
        let headings = headings(lines);
        rows.extend([
            String::new(),
            format!("| 箇所 | {} |", names.join(" | ")),
            "| --- | --- | --- | --- |".into(),
        ]);
        for line in locations {
            let mut cells = Vec::new();
            for response in responses {
                let Some(response) = response else {
                    cells.push("未取得".into());
                    continue;
                };
                let Some(note) = response.notes.iter().find(|n| n.line == line) else {
                    cells.push("言及なし".into());
                    continue;
                };
                let kind = match &note.kind {
                    Kind::Understood => "理解".to_string(),
                    Kind::Question => "疑問".to_string(),
                    Kind::Resolved { resolves } => format!("解決（{} の疑問）", literal(resolves)),
                };
                cells.push(format!(
                    "{kind} {}<br>{}",
                    literal(&note.quote),
                    literal(&note.reaction)
                ));
            }
            let heading = headings[line - 1]
                .map(|s| format!("{}・", literal(s)))
                .unwrap_or_default();
            rows.push(format!("| {heading}{line}行目 | {} |", cells.join(" | ")));
        }
    }
    rows.join("\n")
}

pub fn write(head: &str, sections: &[String]) -> Result<()> {
    let header =
        format!("<!-- zenn-reader-review -->\n## 3人の読者による試読\n\n対象コミット `{head}`");
    let mut body = std::iter::once(&header)
        .chain(sections)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n\n");
    let dir = PathBuf::from(env::var("RUNNER_TEMP")?);
    fs::write(dir.join("reader-review.md"), &body)?;
    const COMMENT_LIMIT: usize = 60_000;
    if body.len() > COMMENT_LIMIT {
        let run = format!(
            "{}/{}/actions/runs/{}",
            env::var("GITHUB_SERVER_URL")?,
            env::var("GITHUB_REPOSITORY")?,
            env::var("GITHUB_RUN_ID")?
        );
        let suffix = format!(
            "\n\n[試読結果の全文はActionsの reader-review レポートで確認できます]({run})。"
        );
        body = header;
        for part in sections {
            if body.len() + part.len() + suffix.len() + 2 > COMMENT_LIMIT {
                break;
            }
            body.push_str("\n\n");
            body.push_str(part);
        }
        body.push_str(&suffix);
    }
    fs::write(dir.join("reader-comment.md"), body)?;
    Ok(())
}
