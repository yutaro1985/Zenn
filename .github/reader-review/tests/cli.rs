use serde_json::{Value, json};
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use tempfile::TempDir;

const GUIDE: &str = include_str!("../../../docs/reader-review.md");
const WORKFLOW: &str = include_str!("../../workflows/reader-review.yml");
const ROLES: [&str; 3] = ["ジュニア", "専門外の実務経験者", "この領域のシニア"];
const ARTICLE: &str = "articles/intro.md";
const START: &str = "books/demo/start.md";
const DETAIL: &str = "books/demo/detail.md";

struct Repo(TempDir);

impl Repo {
    fn new() -> Self {
        let repo = Self(tempfile::tempdir().unwrap());
        repo.git(&["init", "--quiet", "--template=", "--object-format=sha1"]);
        repo
    }

    fn write(&self, path: &str, contents: &str) {
        let path = self.0.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, contents).unwrap();
    }

    fn git(&self, args: &[&str]) -> String {
        let mut git = Command::new("git");
        self.configure(&mut git);
        String::from_utf8(checked(git.args(args)).stdout).unwrap()
    }

    fn configure(&self, command: &mut Command) {
        command
            .current_dir(self.0.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1");
    }

    fn commit(&self) -> String {
        self.git(&["add", "-A"]);
        self.commit_index()
    }

    fn commit_index(&self) -> String {
        self.git(&[
            "-c",
            "user.name=Fixture",
            "-c",
            "user.email=fixture@example.invalid",
            "commit",
            "-qm",
            "fixture",
        ]);
        self.git(&["rev-parse", "HEAD"]).trim().to_owned()
    }

    fn prepare(&self, base: &str, head: &str) -> Value {
        serde_json::from_slice(&checked(&mut self.prepare_command(base, head)).stdout).unwrap()
    }

    fn prepare_command(&self, base: &str, head: &str) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_reader-review"));
        self.configure(&mut command);
        command
            .arg("prepare")
            .env("BASE_SHA", base)
            .env("HEAD_SHA", head);
        command
    }

    fn review(&self, groups: &Value, scenario: &str) -> Review {
        self.write("docs/reader-review.md", GUIDE);
        let temp = tempfile::tempdir().unwrap();
        let temp = temp.path();
        fs::create_dir(temp.join("calls")).unwrap();
        fs::write(temp.join("pages.json"), groups.to_string()).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_reader-review"));
        self.configure(&mut command);
        command.env_remove("READER_DEADLINE");
        if scenario == "short_budget" {
            let now = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();
            command.env("READER_DEADLINE", (now + 60).to_string());
        }
        if matches!(scenario, "timeout" | "oversize") {
            command.env("READER_TIMEOUT_SECONDS", "1");
        }
        let output = checked(
            command
                .arg("review")
                .arg(temp.join("pages.json"))
                .env("READER_COPILOT", executable(temp, "copilot", COPILOT))
                .env("READER_REVIEW_MODEL", "test-model")
                .env("GITHUB_TOKEN", "test-github-token")
                .env("GH_TOKEN", "test-gh-token")
                .env("COPILOT_GITHUB_TOKEN", "test-copilot-token")
                .env("CALLS", temp.join("calls"))
                .env("SCENARIO", scenario)
                .env("FIXTURE_REPOSITORY", self.0.path())
                .env("RUNNER_TEMP", temp)
                .env("HEAD_SHA", self.git(&["rev-parse", "HEAD"]).trim())
                .env("GITHUB_OUTPUT", temp.join("output"))
                .env("GITHUB_SERVER_URL", "https://github.com")
                .env("GITHUB_REPOSITORY", "owner/repo")
                .env("GITHUB_RUN_ID", "42"),
        );
        eprint!("{}", String::from_utf8_lossy(&output.stderr));
        Review {
            report: fs::read_to_string(temp.join("reader-review.md")).unwrap(),
            comment: fs::read_to_string(temp.join("reader-comment.md")).unwrap(),
            completion: fs::read_to_string(temp.join("output")).unwrap(),
            calls: fs::read_dir(temp.join("calls"))
                .unwrap()
                .map(|entry| {
                    serde_json::from_slice(&fs::read(entry.unwrap().path()).unwrap()).unwrap()
                })
                .collect(),
        }
    }
}

struct Review {
    report: String,
    comment: String,
    completion: String,
    calls: Vec<Value>,
}

fn checked(command: &mut Command) -> Output {
    let output = command.output().unwrap();
    assert!(
        output.status.success(),
        "{:?}: {}\n{}",
        command.get_program(),
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

fn executable(dir: &Path, name: &str, source: &str) -> PathBuf {
    let path = dir.join(name);
    fs::write(&path, source).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn manuscripts() -> (Repo, String, String) {
    let repo = Repo::new();
    repo.write(
        "books/demo/config.yaml",
        "published_at: 2026-12-03\nchapters: [intro, start, detail]\n",
    );
    repo.write("books/demo/config.yml", "chapters: [detail, start]\n");
    repo.write("books/demo/intro.md", "# はじめに\n");
    repo.write("articles/deleted.md", "old");
    let base = repo.commit();
    fs::remove_file(repo.0.path().join("articles/deleted.md")).unwrap();
    repo.write(ARTICLE, "# 記事\n検証用メモです。\n");
    repo.write(START, "# 操作\n作業セットを選びます。\n");
    repo.write(DETAIL, "# 補足\n作業セットは保存先です。\n");
    repo.write("books/demo/draft.md", "未掲載の説明\n");
    repo.write("README.md", "対象外\n");
    symlink("../README.md", repo.0.path().join("articles/symlink.md")).unwrap();
    let head = repo.commit();
    (repo, base, head)
}

fn paths(groups: &Value) -> Vec<Vec<&str>> {
    groups
        .as_array()
        .unwrap()
        .iter()
        .map(|group| {
            group
                .as_array()
                .unwrap()
                .iter()
                .map(|page| page["path"].as_str().unwrap())
                .collect()
        })
        .collect()
}

#[test]
fn prepares_only_changed_published_manuscripts_in_reading_order() {
    let (repo, base, head) = manuscripts();
    let groups = repo.prepare(&base, &head);
    assert_eq!(paths(&groups), [vec![ARTICLE], vec![START, DETAIL]]);
    assert_eq!(groups[1][1]["unread"], json!(["books/demo/intro.md"]));

    repo.write("books/numbered/config.yaml", "chapters: []\n");
    repo.write("books/numbered/10.end.md", "last");
    repo.write("books/numbered/2.start.md", "first");
    let head = repo.commit();
    assert_eq!(
        paths(&repo.prepare(&base, &head))[2],
        ["books/numbered/2.start.md", "books/numbered/10.end.md"]
    );
    repo.write("README.md", "対象外の追加\n");
    assert_eq!(repo.prepare(&head, &repo.commit()), json!([]));

    fs::remove_file(repo.0.path().join("books/demo/config.yaml")).unwrap();
    assert_eq!(
        paths(&repo.prepare(&base, &repo.commit()))[1],
        [DETAIL, START]
    );
}

#[test]
fn includes_only_type_changes_to_regular_manuscripts() {
    let (repo, _, base) = manuscripts();
    let link = "articles/symlink.md";
    let article = repo.0.path().join(ARTICLE);
    fs::rename(&article, repo.0.path().join(link)).unwrap();
    symlink("../README.md", article).unwrap();
    assert_eq!(paths(&repo.prepare(&base, &repo.commit())), [vec![link]]);
}

#[test]
fn invalid_paths_do_not_dump_the_git_file_list() {
    let (repo, base, head) = manuscripts();
    let blob = repo.git(&["rev-parse", &format!("{head}:{ARTICLE}")]);
    // Git can store names that cannot be created on a macOS filesystem.
    let mut git = Command::new("git");
    repo.configure(&mut git);
    checked(
        git.args([
            "update-index",
            "--add",
            "--cacheinfo",
            "100644",
            blob.trim(),
        ])
        .arg(OsStr::from_bytes(b"articles/non-utf8-\xff.txt")),
    );
    let output = repo
        .prepare_command(&base, &repo.commit_index())
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap().trim(),
        "Error: \"Git returned a non-UTF-8 path\""
    );
}

#[test]
fn rejects_invalid_book_configs_before_reading() {
    let (repo, base, _) = manuscripts();
    for config in [
        "titles: &titles [start]\nchapters: *titles",
        "chapters: [{unexpected: private-text}]",
        "chapters: [start]\n---\nchapters: [detail]",
        "chapters: [1]",
        "chapters: [true]",
        "chapters: [null]",
        "chapters: [!!binary \"c3RhcnQ=\"]",
    ] {
        repo.write("books/demo/config.yaml", config);
        let output = repo
            .prepare_command(&base, &repo.commit())
            .output()
            .unwrap();
        assert!(!output.status.success(), "unexpectedly accepted {config}");
        assert!(output.stdout.is_empty());
        let error = String::from_utf8(output.stderr).unwrap();
        assert!(error.contains("Invalid book configuration"));
        assert!(!error.contains("private-text"));
    }
}

#[test]
fn requires_a_book_config_and_distinguishes_quoted_chapter_names() {
    let repo = Repo::new();
    repo.write("README.md", "base");
    let base = repo.commit();
    repo.write("books/demo/1.intro.md", "序章");
    let missing = repo
        .prepare_command(&base, &repo.commit())
        .output()
        .unwrap();
    assert!(
        !missing.status.success(),
        "accepted a book without a config"
    );
    assert!(missing.stdout.is_empty());

    repo.write("books/demo/config.yml", "chapters: ['1', on, !!str 2]\n");
    repo.write("books/demo/1.md", "数字の章名");
    repo.write("books/demo/on.md", "文字列の章名");
    repo.write("books/demo/2.md", "文字列を明示した章名");
    assert_eq!(
        paths(&repo.prepare(&base, &repo.commit())),
        [vec![
            "books/demo/1.md",
            "books/demo/on.md",
            "books/demo/2.md"
        ]]
    );
}

#[test]
fn only_the_same_readers_history_reaches_the_next_chapter() {
    let (repo, base, head) = manuscripts();
    let result = repo.review(&repo.prepare(&base, &head), "history");
    assert_eq!(result.completion, "complete=true\n");
    assert_eq!(result.calls.len(), 9);
    for role in ROLES {
        let prompt = |path| {
            result
                .calls
                .iter()
                .find(|call| call["role"] == role && call["page"]["原稿"] == path)
                .unwrap()
        };
        let empty_memory = json!({"要点": [], "疑問": {}});
        assert_eq!(prompt(ARTICLE)["page"]["自分の既読メモ"], empty_memory);
        let start = &prompt(START)["page"];
        assert_eq!(start["自分の既読メモ"], empty_memory);
        assert!(!start["行"].to_string().contains("作業セットは保存先です。"));
        assert_eq!(
            prompt(DETAIL)["page"]["自分の既読メモ"],
            json!({
                "要点": [[START, format!("要点・{role}")]],
                "疑問": {"books/demo/start.md:2": ["作業セットを選びます。", format!("所感・{role}")]},
            })
        );
    }
    assert!(result.report.lines().any(|line| {
        ["補足", "解決", "books/demo/start.md:2"]
            .iter()
            .all(|text| line.contains(text))
    }));
    let original = result
        .report
        .lines()
        .find(|l| l.starts_with("| ` 操作 `・2行目"))
        .unwrap();
    let readers: Vec<_> = original.split('|').skip(2).take(3).collect();
    for expected in ["解決", DETAIL, "補足", "作業セットは保存先です。"] {
        assert!(
            readers[0].contains(expected),
            "missing {expected} in {}",
            readers[0]
        );
    }
    for cell in &readers[1..] {
        assert!(cell.contains("疑問") && !cell.contains("解決"));
    }
    assert_eq!(result.comment, result.report);
}

#[test]
fn insufficient_time_leaves_both_articles_and_chapters_unread() {
    let (repo, base, head) = manuscripts();
    let result = repo.review(&repo.prepare(&base, &head), "short_budget");
    assert_eq!(result.calls.len(), 0);
    assert_eq!(result.completion, "complete=false\n");
    for path in [ARTICLE, START, DETAIL] {
        assert!(
            result
                .comment
                .contains(&format!("未試読（残り時間不足）　` {path} `"))
        );
    }
    assert_eq!(result.report, result.comment);
}

#[test]
fn a_shortened_list_counts_unread_pages_within_the_comment_limit() {
    let (repo, base, head) = manuscripts();
    let groups = repo.prepare(&base, &head);
    let mut chapters = vec![groups[1][0].clone(); 1200];
    for (i, page) in chapters.iter_mut().enumerate() {
        page["path"] = json!(format!("books/demo/chapter-{i}.md"));
    }
    let result = repo.review(&json!([chapters]), "short_budget");
    assert!(result.calls.is_empty());
    assert_eq!(
        result.report.matches("未試読（残り時間不足）").count(),
        1200
    );
    let shown = result.comment.matches("未試読（残り時間不足）").count();
    assert!((1..1200).contains(&shown));
    assert!(
        result
            .comment
            .contains(&format!("未取得・未試読{}件", 1200 - shown))
    );
    assert!(result.comment.len() <= 60_000 && result.comment.contains("actions/runs/42"));
}

#[test]
fn a_stalled_reader_leaves_the_other_responses_and_skips_later_chapters() {
    let (repo, base, head) = manuscripts();
    let groups = repo.prepare(&base, &head);
    let result = repo.review(&json!([groups[1]]), "timeout");
    assert_eq!(result.completion, "complete=false\n");
    assert_eq!(result.calls.len(), 3);
    assert!(result.comment.contains("| ジュニア | 未取得 |"));
    for name in &ROLES[1..] {
        assert!(result.comment.contains(&format!("| {name} | ` 読めた ` |")));
    }
    assert!(result.comment.contains("未試読の後続章") && result.comment.contains(DETAIL));
}

#[test]
fn an_oversized_response_does_not_leave_the_cli_running() {
    let (repo, base, head) = manuscripts();
    let groups = repo.prepare(&base, &head);
    let result = repo.review(&json!([groups[0]]), "oversize");
    assert_eq!(result.completion, "complete=false\n");
    let pid = fs::read_to_string(repo.0.path().join("reader.pid")).unwrap();
    let probe = Command::new("kill")
        .args(["-0", pid.trim()])
        .output()
        .unwrap();
    assert!(!probe.status.success(), "model CLI is still running");
}

#[test]
fn technical_quotes_keep_the_original_at_signs() {
    let (repo, base, _) = manuscripts();
    let commands = "mise install node@20 / npm install @scope/pkg";
    repo.write(ARTICLE, &format!("# 実行\n{commands}\n"));
    let groups = repo.prepare(&base, &repo.commit());
    let result = repo.review(&json!([groups[0]]), "history");
    assert_eq!(result.completion, "complete=true\n");
    assert_eq!(
        result.comment.matches(commands).count(),
        3,
        "{}",
        result.comment
    );
}

#[test]
fn a_shortened_comment_still_identifies_the_failed_reader_and_unread_chapter() {
    let repo = Repo::new();
    repo.write("README.md", "base");
    let base = repo.commit();
    repo.write(
        "books/demo/config.yaml",
        "chapters: [one, two, three, four, five, six]",
    );
    for chapter in ["one", "two", "three", "four", "five", "six"] {
        repo.write(
            &format!("books/demo/{chapter}.md"),
            "# 見出し\n例1\n例2\n例3\n",
        );
    }
    let result = repo.review(&repo.prepare(&base, &repo.commit()), "late_failure");
    assert_eq!(result.completion, "complete=false\n");
    assert!(result.report.len() > 60_000);
    assert!(result.comment.len() <= 60_000 && result.comment.contains("actions/runs/42"));
    let omitted = result.report.matches("### ").count() - result.comment.matches("### ").count();
    assert!(
        result
            .comment
            .contains(&format!("試読結果{omitted}件を省略"))
    );
    let header = result.comment.split("\n### ").next().unwrap();
    for expected in [
        "未取得",
        "ジュニア",
        "books/demo/five.md",
        "未試読",
        "books/demo/six.md",
    ] {
        assert!(header.contains(expected), "missing {expected} in {header}");
    }
}

#[test]
fn an_invalid_quote_stops_only_the_current_book() {
    let (repo, base, head) = manuscripts();
    let groups = repo.prepare(&base, &head);
    let result = repo.review(&json!([groups[1], groups[0]]), "invalid_quote");
    assert_eq!(result.completion, "complete=false\n");
    assert_eq!(result.calls.len(), 6);
    assert!(
        result
            .calls
            .iter()
            .all(|call| call["page"]["原稿"] != DETAIL)
    );
    let (book, article) = result.report.split_once(ARTICLE).unwrap();
    assert!(book.contains("未取得"));
    assert!(
        book.lines()
            .any(|line| line.contains("未試読の後続章") && line.contains(DETAIL))
    );
    assert!(!article.contains("未取得"));
}

#[test]
fn rejects_unknown_resolutions_and_keeps_markup_literal_within_output_limits() {
    let repo = Repo::new();
    repo.write("README.md", "base");
    let base = repo.commit();
    let markup =
        "# 章\n```shell\n# comment\n```\n```例```\n## 次\n`a` | @someone <img>\n最後の行\n";
    for number in 0..6 {
        repo.write(&format!("articles/markup-{number}.md"), markup);
    }
    repo.write("articles/z-large-blob.md", &"x".repeat(120_001));
    repo.write("articles/z-large-prompt.md", &"x".repeat(120_000));
    let result = repo.review(&repo.prepare(&base, &repo.commit()), "markup");
    assert_eq!(result.completion, "complete=false\n");
    assert_eq!(result.calls.len(), 18);
    assert!(result.calls.iter().all(|call| {
        call["page"]["原稿"]
            .as_str()
            .unwrap()
            .starts_with("articles/markup-")
    }));
    assert!(
        result
            .report
            .lines()
            .any(|line| line.starts_with("| ` 章 `・3行目 | 未取得 | 理解"))
    );
    assert!(
        result
            .report
            .lines()
            .any(|line| line.starts_with("| ` 次 `・7行目 | 未取得 | 理解"))
    );
    let protected = result
        .report
        .matches("`` `a`  ``&#124;``  @someone <img> ``")
        .count();
    assert!(protected > 0);
    assert_eq!(result.report.matches("@someone").count(), protected);
    assert!(!result.report.contains("別の読者:1"));
    assert!(result.report.len() > 60_000);
    assert!(result.comment.len() <= 60_000);
    assert!(result.comment.contains("articles/markup-0.md"));
    assert!(
        result
            .comment
            .contains("https://github.com/owner/repo/actions/runs/42")
    );
}

#[test]
fn inference_uses_the_configured_model_in_isolation_and_rejects_invalid_events() {
    let (repo, base, head) = manuscripts();
    let groups = repo.prepare(&base, &head);
    let result = repo.review(&json!([groups[0]]), "invalid_events");
    assert_eq!(result.completion, "complete=false\n");
    assert_eq!(result.calls.len(), 3);
    assert!(result.report.contains("| ジュニア | 未取得 |"));
    assert!(result.report.contains("| 専門外の実務経験者 | 未取得 |"));
    assert!(result.report.contains("| この領域のシニア | ` 読めた ` |"));
}

#[test]
fn accepts_a_missing_model_only_with_valid_content() {
    let (repo, base, head) = manuscripts();
    let groups = repo.prepare(&base, &head);
    let result = repo.review(&json!([groups[0]]), "missing_model");
    assert_eq!(result.completion, "complete=true\n");
    assert_eq!(result.report.matches("` 読めた `").count(), 3);
}

#[test]
fn publishes_one_owned_comment_only_for_the_current_head() {
    let workflow: Value = serde_saphyr::from_str(WORKFLOW).unwrap();
    let publish = workflow["jobs"]["comment"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|step| step["run"].as_str())
        .unwrap();
    let temp = tempfile::tempdir().unwrap();
    let temp = temp.path();
    fs::create_dir(temp.join("reader-result")).unwrap();
    let report = "<!-- zenn-reader-review -->\n新しい結果";
    fs::write(temp.join("reader-result/reader-comment.md"), report).unwrap();
    executable(temp, "gh", GH);
    let path = env::join_paths(
        [temp.to_owned()]
            .into_iter()
            .chain(env::split_paths(&env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let head = "a".repeat(40);
    let comment = |id, login, body| json!({"id":id,"user":{"login": login},"body":body});
    let other = comment(8, "contributor", report);
    let prose = comment(
        9,
        "github-actions[bot]",
        "<!-- zenn-japanese-prose-review -->\n校正",
    );
    let owned = comment(10, "github-actions[bot]", report);
    let run = |sha: &str, has_pages: &str, complete: &str, comments: Value| {
        fs::write(
            temp.join("pr"),
            json!({"state":"open","head":{"sha":sha,"repo":{"full_name":"owner/repo"}}})
                .to_string(),
        )
        .unwrap();
        fs::write(temp.join("comments"), comments.to_string()).unwrap();
        let output = Command::new("bash")
            .args(["-eo", "pipefail", "-c", publish])
            .env("PATH", &path)
            .env("RUNNER_TEMP", temp)
            .env("GITHUB_REPOSITORY", "owner/repo")
            .env("PR_NUMBER", "42")
            .env("HEAD_SHA", &head)
            .env("HAS_PAGES", has_pages)
            .env("COMPLETE", complete)
            .output()
            .unwrap();
        assert_eq!(
            output.status.success(),
            complete == "true",
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
    };
    run(&head, "true", "true", json!([other, prose]));
    run(&head, "true", "false", json!([other, prose, owned]));
    run(&"b".repeat(40), "true", "true", json!([owned]));
    run(&head, "false", "true", json!([other, prose]));
    run(&head, "false", "true", json!([owned]));
    assert_eq!(
        fs::read_to_string(temp.join("writes"))
            .unwrap()
            .lines()
            .collect::<Vec<_>>(),
        [
            "POST repos/owner/repo/issues/42/comments",
            "PATCH repos/owner/repo/issues/comments/10",
            "PATCH repos/owner/repo/issues/comments/10",
        ]
    );
    assert!(
        fs::read_to_string(temp.join("reader-empty.md"))
            .unwrap()
            .contains("試読対象の変更はありません")
    );
}

const COPILOT: &str = r##"#!/usr/bin/env bash
set -eu
[[ "$COPILOT_HOME" -ef . && ! "$COPILOT_HOME" -ef "$FIXTURE_REPOSITORY" ]]
[[ -z "${GH_TOKEN+x}${COPILOT_GITHUB_TOKEN+x}" && "$GITHUB_TOKEN" == test-github-token ]]
for flag in --model=test-model --available-tools=__none__ --disable-builtin-mcps --no-custom-instructions --sync-session=off; do
  [[ " $* " == *" $flag "* ]]
done

prompt=${!#}
role=${prompt%%$'\n'*}
page=${prompt##*$'\n\n'}
jq -cn --arg role "$role" --argjson page "$page" '{$role, $page}' > "$(mktemp "$CALLS/call.XXXXXX")"
if [[ "$SCENARIO" == timeout && "$role" == ジュニア ]]; then
  sleep 4
fi
if [[ "$SCENARIO" == oversize && "$role" == ジュニア ]]; then
  echo "$$" > "$FIXTURE_REPOSITORY/reader.pid"
  head -c 2097153 /dev/zero
  exec sleep 4
fi
printf '%s\n' '{"type":"session.start"}'
jq -cn --arg role "$role" --argjson page "$page" --arg scenario "$SCENARIO" '
  def note($kind; $line; $quote; $reaction): {$kind, $line, $quote, $reaction};
  def answer($summary; $notes): {$summary, $notes};
  $page["原稿"] as $path |
  (if $scenario == "history" then
    $page["行"][-1][1] as $quote |
    ("所感・" + $role) as $reaction |
    answer("要点・" + $role; [
      if $path == "books/demo/detail.md" and $role == "ジュニア" then
        note("解決"; 2; $quote; $reaction) + {resolves: "books/demo/start.md:2"}
      else
        note("疑問"; 2; $quote; $reaction)
      end
    ])
  elif $scenario == "late_failure" then
    if $path == "books/demo/five.md" and $role == "ジュニア" then
      answer("要点"; [note("疑問"; 2; "原稿にない引用"; "不明")])
    else
      answer("要" * 500; [$page["行"][] | select(.[0] > 1) | note("理解"; .[0]; .[1]; "反" * 500)])
    end
  elif $scenario == "invalid_quote" and $path == "books/demo/start.md" and $role == "ジュニア" then
    answer("要点"; [note("疑問"; 2; "原稿にない引用"; "不明")])
  elif $scenario == "markup" and $role == "ジュニア" then
    answer("要点"; [note("解決"; 3; "# comment"; "分かった") + {resolves: "別の読者:1"}])
  elif $scenario == "markup" then
    answer("要" * 500; [
      $page["行"][] | select(.[0] == 3 or .[0] == 7 or .[0] == 8) |
      note("理解"; .[0]; .[1]; "反" * 500)
    ])
  else
    answer("読めた"; [])
  end) as $answer |
  {type: "assistant.message", data: {
    model: (if $scenario == "invalid_events" and $role == "専門外の実務経験者" then "other-model" else "test-model" end),
    content: (if $scenario == "invalid_events" and $role == "ジュニア" then null else ($answer | tojson) end)
  }} | if $scenario == "missing_model" or $scenario == "invalid_quote" then del(.data.model) else . end
'
"##;

const GH: &str = r#"#!/usr/bin/env bash
set -eu
case "$1:$2" in
  api:--method) printf '%s %s\n' "$3" "$4" >> "$RUNNER_TEMP/writes" ;;
  api:--paginate) jq -r "${!#}" "$RUNNER_TEMP/comments" ;;
  api:repos/owner/repo/pulls/42) jq -r "${!#}" "$RUNNER_TEMP/pr" ;;
  *) exit 1 ;;
esac
"#;
