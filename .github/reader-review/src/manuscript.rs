use crate::{INPUT_LIMIT, Result};
use serde::{Deserialize, Serialize};
use serde_saphyr::Tagged;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::process::Command;

#[derive(Serialize, Deserialize)]
pub struct Page {
    pub path: String,
    pub blob: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unread: Option<Vec<String>>,
}

pub fn object_id(sha: &str) -> bool {
    sha.len() == 40
        && sha
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn git(args: &[&str]) -> Result<Vec<u8>> {
    let output = Command::new("git").args(args).output()?;
    if !output.status.success() {
        return Err("Could not read the PR commits".into());
    }
    Ok(output.stdout)
}

fn git_paths(args: &[&str]) -> Result<String> {
    String::from_utf8(git(args)?).map_err(|_| "Git returned a non-UTF-8 path".into())
}

// Only regular Git blobs from the PR tree are eligible; never follow paths from the PR.
pub fn read_blob(oid: &str) -> Result<Option<String>> {
    if !object_id(oid) {
        return Err("Invalid blob ID".into());
    }
    let size = String::from_utf8(git(&["cat-file", "-s", oid])?)?
        .trim()
        .parse::<usize>()?;
    if size > INPUT_LIMIT {
        return Ok(None);
    }
    Ok(String::from_utf8(git(&["cat-file", "blob", oid])?)
        .ok()
        .filter(|text| !text.contains('\0')))
}

#[derive(Deserialize)]
struct Contents {
    chapters: Option<Vec<Tagged<String>>>,
}

fn chapter_order(book: &str, files: &BTreeMap<&str, &str>) -> Result<Vec<String>> {
    let prefix = format!("{book}/");
    let oid = ["config.yaml", "config.yml"]
        .iter()
        .find_map(|name| files.get(format!("{prefix}{name}").as_str()))
        .ok_or("Missing book configuration")?;
    let text = read_blob(oid)?.ok_or("Book configuration is too large or is not UTF-8 text")?;
    let options = serde_saphyr::options! {
        budget: serde_saphyr::budget! { max_aliases: 0 },
        reject_unsupported_tags: true,
        no_schema: true,
        strict_booleans: true,
    };
    let config: Contents = serde_saphyr::from_str_with_options(&text, options)
        .map_err(|_| "Invalid book configuration")?;
    if let Some(chapters) = config.chapters.filter(|c| !c.is_empty()) {
        let mut seen = HashSet::new();
        let mut ordered = Vec::new();
        for Tagged(slug, tag) in &chapters {
            if !matches!(tag.as_deref(), None | Some("tag:yaml.org,2002:str")) {
                return Err("Invalid book configuration".into());
            }
            if seen.insert(slug) {
                ordered.push(format!("{prefix}{slug}.md"));
            }
        }
        return Ok(ordered);
    }

    let mut numbered = Vec::new();
    for &path in files.keys() {
        let Some(name) = path
            .strip_prefix(&prefix)
            .and_then(|p| p.strip_suffix(".md"))
        else {
            continue;
        };
        let Some((number, slug)) = name.split_once('.') else {
            continue;
        };
        if !number.is_empty()
            && number.bytes().all(|b| b.is_ascii_digit())
            && !slug.is_empty()
            && !name.contains('/')
        {
            let digits = number.trim_start_matches('0');
            numbered.push((digits.len(), digits, path));
        }
    }
    numbered.sort_unstable();
    Ok(numbered
        .into_iter()
        .map(|(_, _, path)| path.to_owned())
        .collect())
}

pub fn select(base: &str, head: &str) -> Result<Vec<Vec<Page>>> {
    if !object_id(base) || !object_id(head) {
        return Err("Invalid commit".into());
    }
    let tree = git_paths(&["ls-tree", "-rz", head, "--", "articles", "books"])?;
    let mut files = BTreeMap::new();
    for entry in tree.split_terminator('\0') {
        let (mode, path) = entry.split_once('\t').ok_or("Invalid Git tree entry")?;
        if let Some(oid) = mode
            .strip_prefix("100644 blob ")
            .or_else(|| mode.strip_prefix("100755 blob "))
        {
            files.insert(path, oid);
        }
    }

    let changed = git_paths(&[
        "diff",
        "--no-ext-diff",
        "--no-renames",
        "--name-only",
        "--diff-filter=AMT",
        "-z",
        &format!("{base}...{head}"),
        "--",
        "articles",
        "books",
    ])?;
    let mut groups = Vec::new();
    let mut books: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for path in changed.split_terminator('\0') {
        let Some(&blob) = files.get(path) else {
            continue;
        };
        let Some((dir, filename)) = path.rsplit_once('/') else {
            continue;
        };
        if !filename
            .strip_suffix(".md")
            .is_some_and(|name| !name.is_empty())
        {
            continue;
        }
        if dir == "articles" {
            groups.push(vec![Page {
                path: path.into(),
                blob: blob.into(),
                unread: None,
            }]);
        } else if dir
            .strip_prefix("books/")
            .is_some_and(|slug| !slug.is_empty() && !slug.contains('/'))
        {
            books.entry(dir).or_default().insert(path);
        }
    }
    for (book, selected) in books {
        let mut unread = Vec::new();
        let mut pages = Vec::new();
        for path in chapter_order(book, &files)? {
            if let Some(&blob) = files.get(path.as_str()) {
                if selected.contains(path.as_str()) {
                    pages.push(Page {
                        path,
                        blob: blob.into(),
                        unread: Some(unread.clone()),
                    });
                } else {
                    unread.push(path);
                }
            }
        }
        if !pages.is_empty() {
            groups.push(pages);
        }
    }
    Ok(groups)
}
