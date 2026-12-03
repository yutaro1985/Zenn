require "minitest/autorun"
require "fileutils"
require_relative "../reader-review"

class ReaderReviewTest < Minitest::Test
  GUIDE = File.read(File.expand_path("../../docs/reader-review.md", __dir__))
  WORKFLOW = YAML.safe_load(File.read(File.expand_path("../workflows/reader-review.yml", __dir__)))

  def write(path, text)
    FileUtils.mkdir_p(File.dirname(path))
    File.write(path, text)
  end

  def commit
    ReaderReview.git("add", "-A")
    ReaderReview.git("-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
                     "-c", "commit.gpgsign=false", "commit", "-qm", "fixture")
    ReaderReview.git("rev-parse", "HEAD").strip
  end

  def with_manuscripts
    Dir.mktmpdir do |dir|
      Dir.chdir(dir) do
        ReaderReview.git("init", "-q")
        write("books/demo/config.yaml", "published_at: 2026-12-03\nchapters: [intro, start, detail]\n")
        write("books/demo/config.yml", "chapters: [detail, start]\n")
        write("books/demo/intro.md", "# はじめに\n")
        write("articles/deleted.md", "old")
        base = commit
        File.unlink("articles/deleted.md")
        write("articles/intro.md", "# 記事\n検証用メモです。\n")
        write("books/demo/start.md", "# 操作\n作業セットを選びます。\n")
        write("books/demo/detail.md", "# 補足\n作業セットは保存先です。\n")
        write("books/demo/draft.md", "未掲載の説明\n")
        File.symlink("../README.md", "articles/symlink.md")
        write("README.md", "対象外\n")
        head = commit
        yield JSON.parse(JSON.generate(ReaderReview.manuscripts(base, head))), base
      end
    end
  end

  def test_changed_published_manuscripts_in_reading_order
    with_manuscripts do |groups, base|
      assert_equal [["articles/intro.md"], %w[books/demo/start.md books/demo/detail.md]],
                   groups.map { |pages| pages.map { |p| p.fetch("path") } }
      assert_equal ["books/demo/intro.md"], groups.last.last.fetch("unread")
      write("books/numbered/config.yaml", "chapters: []\n")
      write("books/numbered/10.end.md", "last")
      write("books/numbered/2.start.md", "first")
      head = commit
      selected = ReaderReview.manuscripts(base, head)
      assert_equal %w[books/numbered/2.start.md books/numbered/10.end.md],
                   selected.last.map { |p| p.fetch(:path) }
      write("README.md", "対象外の追加\n")
      assert_empty ReaderReview.manuscripts(head, commit)
      File.unlink("books/demo/config.yaml")
      alternative = ReaderReview.manuscripts(base, commit).find { |g| g.first[:path].start_with?("books/demo/") }
      assert_equal %w[books/demo/detail.md books/demo/start.md], alternative&.map { |p| p.fetch(:path) }
    end
  end

  def test_each_reader_keeps_only_their_own_history_until_the_next_chapter
    with_manuscripts do |groups, _|
      collected = Queue.new
      sections, complete = ReaderReview.review(groups, GUIDE) do |prompt|
        role = prompt.lines.first.strip
        data = JSON.parse(prompt.split("\n\n").last)
        path = data.fetch("原稿")
        memory = data.fetch("自分の既読メモ")
        collected << [role, path, memory, data.fetch("行")]
        kind = path.end_with?("detail.md") ? "解決" : "疑問"
        note = { "kind" => kind, "line" => 2, "quote" => data.fetch("行").last.last,
                 "reaction" => "所感・#{role}" }
        note["resolves"] = "books/demo/start.md:2" if kind == "解決"
        { "summary" => "要点・#{role}", "notes" => [note] }
      end
      calls = 9.times.map { collected.pop(true) }
      assert complete
      roles = ReaderReview.instructions(GUIDE).first.map(&:first)
      roles.each do |role|
        own = calls.select { |r, *| r == role }
        assert_equal %w[articles/intro.md books/demo/start.md books/demo/detail.md], own.map { |r| r[1] }
        assert_empty own[1][2].fetch("疑問")
        assert_equal [["books/demo/start.md", "要点・#{role}"]], own.last[2].fetch("要点")
        assert_equal ["作業セットを選びます。", "所感・#{role}"], own.last[2].fetch("疑問").fetch("books/demo/start.md:2")
        refute_includes own[1][3].flatten, "作業セットは保存先です。"
      end
      assert_includes sections.last, "books/demo/start.md:2"
      assert_includes sections.last, "補足"
      assert_includes sections.last, "解決"
    end
  end

  def test_missing_reader_stops_only_the_current_book
    with_manuscripts do |groups, _|
      calls = Queue.new
      sections = nil
      complete = nil
      capture_io do
        sections, complete = ReaderReview.review(groups.reverse, GUIDE) do |prompt|
          data = JSON.parse(prompt.split("\n\n").last)
          calls << data.fetch("原稿")
          note = { "kind" => "疑問", "line" => 2, "quote" => "原稿にない引用", "reaction" => "不明" }
          bad = data.fetch("原稿").end_with?("start.md") && prompt.start_with?("ジュニア\n")
          { "summary" => "要点", "notes" => bad ? [note] : [] }
        end
      end
      assert_equal 6, calls.size
      refute complete
      assert_includes sections.first, "未取得"
      assert_includes sections[1], "未試読の後続章"
      assert_includes sections.last, "articles/intro.md"
      refute_includes sections.last, "未取得"
    end
  end

  def test_model_and_markup_boundaries
    assert_raises(RuntimeError) do
      ReaderReview.validate({ "summary" => "要点", "notes" => [
        { "kind" => "解決", "line" => 1, "quote" => "本文", "reaction" => "分かった", "resolves" => "別の読者:1" }
      ] }, ["本文"], {})
    end
    assert_equal ["章", "章", "章", "章", "次"],
                 ReaderReview.section_names(["# 章", "```shell", "# comment", "```", "## 次"])
    literal = ReaderReview.literal("`a` | @someone <img>")
    refute_includes literal, "@someone"
    assert_includes literal, "&#124;"
    refute_includes literal, "|"
    assert literal.start_with?("`` ")
  end

  def test_cli_uses_an_isolated_directory_and_the_configured_model
    Dir.mktmpdir do |dir|
      cli = File.join(dir, "copilot")
      write(cli, <<~'RUBY')
        #!/usr/bin/env ruby
        require "json"
        abort unless File.realpath(ENV.fetch("COPILOT_HOME")) == Dir.pwd
        abort if ENV["COPILOT_GITHUB_TOKEN"] || ENV["GH_TOKEN"]
        abort unless %w[--model=test-model --available-tools=__none__ --disable-builtin-mcps --no-custom-instructions --sync-session=off].all? { |arg| ARGV.include?(arg) }
        puts JSON.generate(type: "session.start")
        model = ARGV.last == "wrong model" ? "other-model" : "test-model"
        content = '{"summary":"読めた","notes":[]}' unless ARGV.last.start_with?("ジュニア\n")
        puts JSON.generate(type: "assistant.message", data: { model: model, content: content })
      RUBY
      File.chmod(0755, cli)
      old_cli, old_model = ENV["READER_COPILOT"], ENV["READER_REVIEW_MODEL"]
      begin
        ENV["READER_COPILOT"], ENV["READER_REVIEW_MODEL"] = cli, "test-model"
        assert_equal "読めた", ReaderReview.infer("valid").fetch("summary")
        assert_raises(RuntimeError) { ReaderReview.infer("wrong model") }
        with_manuscripts do |groups, _|
          sections = complete = nil
          capture_io { sections, complete = ReaderReview.review([groups.first], GUIDE, &ReaderReview.method(:infer)) }
          refute complete
          assert_equal 1, sections.first.scan("未取得").size
          assert_equal 2, sections.first.scan("読めた").size
        end
      ensure
        ENV["READER_COPILOT"], ENV["READER_REVIEW_MODEL"] = old_cli, old_model
      end
    end
  end

  def test_comment_publication_uses_the_latest_head_and_one_owned_comment
    step = WORKFLOW.fetch("jobs").fetch("comment").fetch("steps").last.fetch("run")
    Dir.mktmpdir do |dir|
      report = File.join(dir, "reader-result", "reader-comment.md")
      write(report, "<!-- zenn-reader-review -->\n新しい結果")
      gh = File.join(dir, "gh")
      write(gh, <<~'SH')
        #!/usr/bin/env bash
        if [[ "$*" == *"--method"* ]]; then
          printf '%s\n' "$*" >> "$RUNNER_TEMP/writes"
        elif [[ "$*" == *"--paginate"* ]]; then
          jq -r "${!#}" "$RUNNER_TEMP/comments"
        else
          jq -r "${!#}" "$RUNNER_TEMP/pr"
        fi
      SH
      File.chmod(0755, gh)
      env = { "RUNNER_TEMP" => dir, "PATH" => "#{dir}:#{ENV.fetch("PATH")}", "GITHUB_REPOSITORY" => "owner/repo",
              "PR_NUMBER" => "42", "HEAD_SHA" => "a" * 40, "HAS_PAGES" => "true" }
      run = lambda do |sha, comments|
        write("#{dir}/pr", JSON.generate(state: "open", head: { sha: sha, repo: { full_name: "owner/repo" } }))
        write("#{dir}/comments", JSON.generate(comments))
        _, err, ok = Open3.capture3(env, "bash", "-eo", "pipefail", "-c", step)
        assert ok.success?, err
      end
      other = { user: { login: "contributor" }, body: File.read(report), id: 8 }
      prose = { user: { login: "github-actions[bot]" }, body: "<!-- zenn-japanese-prose-review -->\n校正", id: 9 }
      owned = { user: { login: "github-actions[bot]" }, body: File.read(report), id: 10 }
      run.call(env["HEAD_SHA"], [other, prose])
      run.call(env["HEAD_SHA"], [other, prose, owned])
      run.call("b" * 40, [owned])
      env["HAS_PAGES"] = "false"
      run.call(env["HEAD_SHA"], [other, prose])
      run.call(env["HEAD_SHA"], [owned])
      writes = File.readlines("#{dir}/writes")
      assert_equal 3, writes.size
      assert_includes writes[0], "POST repos/owner/repo/issues/42/comments"
      assert_includes writes[1], "PATCH repos/owner/repo/issues/comments/10"
      assert_includes File.read("#{dir}/reader-empty.md"), "試読対象の変更はありません"
    end
  end
end
