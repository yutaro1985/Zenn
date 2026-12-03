use crate::{
    Result,
    manuscript::Page,
    reader::{Kind, Response},
};
use regex::Regex;
use std::{
    collections::{BTreeMap, HashMap},
    env, fs,
    path::PathBuf,
    sync::LazyLock,
};

static CONTROL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]").unwrap());

pub fn valid_text(text: &str, limit: usize) -> bool {
    !text.trim().is_empty() && text.chars().count() <= limit && !CONTROL.is_match(text)
}

fn literal(text: &str) -> String {
    let safe = CONTROL.replace_all(text, " ");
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
                } else if width >= 3
                    && (marker == Some(b'~')
                        || (marker == Some(b'`') && !body[width..].contains('`')))
                {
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

pub struct ReviewedPage<'a> {
    path: &'a str,
    locations: BTreeMap<usize, String>,
    responses: Vec<Option<Response>>,
}

impl<'a> ReviewedPage<'a> {
    pub fn new(path: &'a str, lines: &[&str], responses: Vec<Option<Response>>) -> Self {
        let headings = headings(lines);
        let mut locations = BTreeMap::new();
        for note in responses.iter().flatten().flat_map(|r| &r.notes) {
            let line = note.line;
            locations.entry(line).or_insert_with(|| {
                let heading = headings[line - 1]
                    .map(|s| format!("{}・", literal(s)))
                    .unwrap_or_default();
                format!("{heading}{line}行目")
            });
        }
        Self {
            path,
            locations,
            responses,
        }
    }

    fn render(&self, names: &[&str], answers: &HashMap<(usize, &str), String>) -> String {
        let mut rows = vec![
            format!("### {}", literal(self.path)),
            String::new(),
            "| 読者 | 読んで理解したこと |".into(),
            "| --- | --- |".into(),
        ];
        for (name, response) in names.iter().zip(&self.responses) {
            let summary = response
                .as_ref()
                .map_or_else(|| "未取得".into(), |r| literal(&r.summary));
            rows.push(format!("| {name} | {summary} |"));
        }
        if !self.locations.is_empty() {
            rows.extend([
                String::new(),
                format!("| 箇所 | {} |", names.join(" | ")),
                "| --- | --- | --- | --- |".into(),
            ]);
            for (&line, location) in &self.locations {
                let id = format!("{}:{line}", self.path);
                let mut cells = Vec::new();
                for (reader, response) in self.responses.iter().enumerate() {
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
                        Kind::Resolved { resolves } => {
                            format!("解決（{} の疑問）", literal(resolves))
                        }
                    };
                    let mut cell = format!(
                        "{kind} {}<br>{}",
                        literal(&note.quote),
                        literal(&note.reaction)
                    );
                    if let Some(answer) = answers.get(&(reader, id.as_str())) {
                        cell.push_str(answer);
                    }
                    cells.push(cell);
                }
                rows.push(format!("| {location} | {} |", cells.join(" | ")));
            }
        }
        rows.join("\n")
    }
}

#[derive(Default)]
pub struct Report {
    sections: Vec<String>,
    gaps: Vec<String>,
}

impl Report {
    pub fn complete(&self) -> bool {
        self.gaps.is_empty()
    }

    pub fn add_group(
        &mut self,
        names: &[&str],
        pages: &[ReviewedPage],
        unread: &[Page],
        out_of_time: bool,
    ) {
        let mut answers = HashMap::new();
        for page in pages {
            for (reader, response) in page.responses.iter().enumerate() {
                let Some(response) = response else {
                    self.gaps
                        .push(format!("未取得　{}・{}", literal(page.path), names[reader]));
                    continue;
                };
                for note in &response.notes {
                    if let Kind::Resolved { resolves } = &note.kind {
                        answers
                            .entry((reader, resolves.as_str()))
                            .or_insert_with(|| {
                                format!(
                                    "<br>解決　{}・{}　{}",
                                    literal(page.path),
                                    page.locations[&note.line],
                                    literal(&note.quote)
                                )
                            });
                    }
                }
            }
        }
        let reason = if out_of_time {
            "未試読（残り時間不足）"
        } else {
            "未試読の後続章"
        };
        for page in unread {
            self.gaps.push(format!("{reason}　{}", literal(&page.path)));
        }
        self.sections
            .extend(pages.iter().map(|p| p.render(names, &answers)));
    }

    pub fn write(&self, head: &str) -> Result<()> {
        let mut header =
            format!("<!-- zenn-reader-review -->\n## 3人の読者による試読\n\n対象コミット `{head}`");
        if !self.complete() {
            header.push_str("\n\n**試読が完了しませんでした。**");
        }
        let sections = self.gaps.iter().chain(&self.sections);
        let mut body = std::iter::once(&header)
            .chain(sections.clone())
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
            let suffix = |remaining: usize| {
                let results = remaining.min(self.sections.len());
                let gaps = remaining - results;
                format!(
                    "\n\n未取得・未試読{gaps}件、試読結果{results}件を省略しました。\n[Actionsで試読結果の全文を確認する]({run})"
                )
            };
            body = header;
            let mut remaining = self.gaps.len() + self.sections.len();
            for part in sections {
                if body.len() + part.len() + suffix(remaining - 1).len() + 2 > COMMENT_LIMIT {
                    break;
                }
                body.push_str("\n\n");
                body.push_str(part);
                remaining -= 1;
            }
            body.push_str(&suffix(remaining));
        }
        fs::write(dir.join("reader-comment.md"), body)?;
        Ok(())
    }
}
