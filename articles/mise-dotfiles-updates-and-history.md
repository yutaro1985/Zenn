---
title: "miseでMacの開発環境を更新し、dotfilesの変更履歴を管理する"
emoji: "🗂️"
type: "tech"
topics: ["mise", "macos", "dotfiles", "bash", "zsh"]
published: false
---

## はじめに

前編の「mise bootstrapとdotfilesでMacの開発環境を一元管理する」では、dotfilesリポジトリにmiseの設定も置いて、新しいMacにツールや設定ファイルを用意しました。

セットアップ後に、普段使うコマンドのオプションを変更したくなったとします。
元のリポジトリに変更をpushしても、別のMacにコピーした設定ファイルはそのままです。
逆に、コピー先のファイルを直接編集した場合は、どうすれば元のMacにも変更を反映できるのでしょうか。

今回は、インストールしたパッケージの更新と削除について確認した後、ripgrep（`rg`）の設定を変更してみます。
最後に、2つの環境で同じファイルを編集して、変更履歴を共有するところまで試してみます。

## 検証環境

設定ファイルの更新と履歴の共有は、macOS 27.2.1（arm64）で[mise 2026.11.14](https://github.com/jdx/mise/releases/tag/v2026.11.14)を使って検証しました[^tested]。
macOS付属のbash 3.2.57（`/bin/bash`）とzsh 5.9（`/bin/zsh`）の両方で試しています。
普段の環境を変更しないように、miseの設定やツールの保存先には一時ディレクトリを指定しました。

一方、Homebrewとmiseを併用する場合の検証には、Apple Silicon Mac上に用意したmacOS 26.6.2（arm64）の仮想マシン（VM）を使いました。
このVMではHomebrew 7.0.12と[mise 2026.11.16](https://github.com/jdx/mise/releases/tag/v2026.11.16)を使い、bashでコマンドを実行しています。
ホームディレクトリからの相対パスで追跡設定を共有する例は、同じOSの別のVMでmise 2026.11.14を使い、bashとzshで試しました。

パッケージの更新や削除は、Macにインストールしてあるツールやアプリケーションに影響します。
この後の更新や削除を試す場合は、普段使っているMacとは別に検証環境を用意してください。

設定ファイルの変更だけを試す場合は、「設定リポジトリの変更を手元のファイルに反映する」から始められます。

## インストールしたパッケージを更新する

miseでは、`config.toml`のどこにパッケージを書いたかによって更新方法が変わります。
前編では、CLIのバージョンを`[tools]`に、Mac全体で使うライブラリやGUIアプリケーションを`[bootstrap.packages]`に書きました。
次の例は、新しいMacにHomebrewを入れず、ripgrepとjqをどちらもmiseで管理する場合の設定です。

```toml
[tools]
ripgrep = "16.0.0"
jq = "1.8.2"

[bootstrap.packages]
"brew:openssl@3" = { os = "macos" }
"brew-cask:firefox" = { os = "macos" }
```

### `[tools]`で管理しているCLIを更新する

たとえば、jqを更新するには、`[tools]`に書いた`1.8.2`を使いたいバージョンに変更し、`mise install`を実行します。

### Homebrewのパッケージを更新する

Homebrewでは、CLIやライブラリなどのインストール定義をformula、GUIアプリケーションなどの定義をcaskと呼びます。
Apple Silicon Macでは、Homebrew本体をインストールしなくても、対応するformulaやcaskをmiseで管理できます[^mac-native]。

formulaやcaskの更新には`mise bootstrap packages upgrade`を使います。
ただし、Firefoxのように自動更新するアプリケーションが起動中の場合、miseはそのアプリケーションを置き換えません[^existing-cask]。
Homebrewでインストールしたcaskの更新には、引き続きHomebrewを使います。
また、手動で入れたFirefoxを`adopt = true`で引き継いだところ、本体は161.0でしたが、miseは更新不要と判定しました。
前編の「自動更新するアプリケーションを新しく入れた場合と引き継いだ場合の違い」で、miseの表示と実際のバージョンを比較しています。

では、Homebrewで入れたformulaは、miseで更新できるのでしょうか。

Homebrewとmiseは[同じ`/opt/homebrew`にformulaをインストールします](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew.md#L206-L216)。
そこで、YAMLなどを扱うCLIのyqを使って試してみました。
検証用のVMにHomebrewでyqをインストールし、miseで更新します。

| VMで試したこと | 結果 |
| --- | --- |
| Homebrewで入れたyqを`mise bootstrap packages upgrade brew:yq`で更新 | `brew list --versions yq`には4.54.2と4.54.3の両方が表示され、`/opt/homebrew/bin/yq`のリンク先は4.54.3に切り替わった |

更新後も古いバージョンは残っていましたが、コマンドのリンク先は新しいバージョンに切り替わりました。

### `--update`と`--upgrade`、`--self-update`の使い分け

設定リポジトリの変更を取り込みたいときは`mise bootstrap --update`を使います。
パッケージやmise本体を更新したいときは、次のようにオプションを使い分けます[^update]。

| 更新したいもの | コマンド | 実行するとどうなるか |
| --- | --- | --- |
| 設定リポジトリ | `mise bootstrap --update` | 設定リポジトリの新しいコミットを取り込む。`packages`や`[bootstrap.repos]`も適用する場合、miseはパッケージ情報を再取得したり、Gitリポジトリを更新したりする |
| インストール済みのパッケージや開発ツール | `mise bootstrap --upgrade` | miseはパッケージの固定バージョンやツールの指定範囲に従って更新する。設定リポジトリの新しいコミットは取り込まない |
| mise本体 | `mise bootstrap --self-update` | miseは自身を更新してから、再度bootstrapを実行する。Homebrewなどでmiseを入れた場合は、そのパッケージマネージャーで更新する |

今回は`mise bootstrap --upgrade`と`mise bootstrap --self-update`を実行していません。

## 不要になったパッケージを削除する

Homebrewでは、インストールしたいパッケージをBrewfileに書いておくと、`brew bundle`でまとめてインストールできます。
前編では、Brewfileに書いていたripgrepとjqのうち、ripgrepだけをmiseの`[tools]`に移す例も紹介しました。
プロジェクトごとにバージョンを切り替えたいCLIだけを移せば、それ以外のパッケージは今までどおりHomebrewで管理できます。

一部のパッケージをmiseで管理するだけなら、`mise bootstrap packages prune`を実行する必要はありません。
たとえば、Homebrewで管理しているjqだけが不要になったら、Brewfileからjqを外して`brew uninstall jq`で個別に削除できます。

一方、miseの`[bootstrap.packages]`からパッケージの記述を消しても、インストール済みのformulaやcaskはMacに残ります。
設定から外れたパッケージをまとめて削除したい場合は、`prune`を使います。
では、miseは何をもとに削除候補を選ぶのでしょうか。

### formulaとcaskの削除候補を確認する

miseはHomebrewでインストールしたformulaも削除候補に含めます。
Brewfileに残したパッケージも例外ではありません。
一括削除の前には、毎回`mise bootstrap packages prune --manager brew --dry-run`で候補を確認してください[^mac-native]。
Homebrewで使い続けたいformulaが含まれていたら、`--dry-run`を外して実行しないでください。

miseはインストール済みのformulaのうち、`/opt/homebrew/opt`にシンボリックリンクがあるものを調べます。
たとえば、`/opt/homebrew/opt/jq`が`/opt/homebrew/Cellar/jq/1.8.2`を指していれば、リンク済みのバージョンは1.8.2です。
`Cellar`に古いバージョンが残っていても、[miseは`opt`のリンクをたどって対象を調べます](https://github.com/jdx/mise/blob/v2026.11.16/crates/mise-system-packages/src/brew/maintenance.rs#L105-L128)。
コマンドを実行するための`/opt/homebrew/bin`のリンクとは別です。

miseは[削除候補を選ぶ際に](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew.md#L235-L244)、現在の設定と、追跡している信頼済みの設定ファイルを参照します。
このとき、miseが調べるのは`[bootstrap.packages]`の指定です。
リンク済みのformulaのうち、[次の両方に当てはまるものが削除候補になります](https://github.com/jdx/mise/blob/v2026.11.16/crates/mise-system-packages/src/brew/maintenance.rs#L255-L269)。

- どの設定ファイルの`[bootstrap.packages]`にも、対象のformulaを指定していない
- `[bootstrap.packages]`に指定したほかのformulaやcaskが、対象のformulaに依存していない

caskの削除候補を確認するには、`mise bootstrap packages prune --manager brew-cask --dry-run`を実行します。
formulaの場合と違い、miseはHomebrewで管理しているcaskを削除しません。

### Brewfileに残したパッケージも削除候補になるのか

Homebrewで引き続き管理するjqは、Brewfileに残しておけば削除候補から外れるのでしょうか。
また、冒頭の例のように`[tools]`にもjqを書いておくと、結果は変わるのでしょうか。

Homebrew 7.0.12を入れたVMで、Brewfileに`brew "jq"`だけを書いて`brew bundle`を実行しました。
次に、mise 2026.11.16のグローバル設定を3通り用意し、bashで次のコマンドを実行しました。

```shell
mise bootstrap packages prune --manager brew --dry-run
```

どの設定でも`[bootstrap.packages]`には`brew:openssl@3`を指定し、jqの指定だけを変えました。
jq本体と、[jqが使うライブラリのoniguruma](https://formulae.brew.sh/formula/jq)が削除候補に入るかを比較した結果が次の表です。

| `[tools]`の指定 | `[bootstrap.packages]`の指定 | 削除候補 |
| --- | --- | --- |
| なし | `brew:openssl@3`のみ | jqとoniguruma |
| `jq = "1.8.2"` | `brew:openssl@3`のみ | jqとoniguruma |
| なし | `brew:openssl@3`と`brew:jq` | なし |

`brew:jq`を指定しなかった場合は、`[tools]`にjqを書いても次の2行が表示されました。

```text
remove brew:jq@1.8.2
remove brew:oniguruma@6.9.10
```

`[tools]`で指定するのは、miseで使うCLIのバージョンです。
同じ名前のformulaをHomebrewで入れていても、その指定だけでは削除候補から外れません。
一方、`[bootstrap.packages]`に`"brew:jq" = { os = "macos" }`を追加すると、依存先のonigurumaも削除候補から外れました。

### 別のプロジェクトの`mise.toml`も削除候補の判定に使うのか

次に、グローバル設定から`brew:jq`を外し、別のプロジェクトの`mise.toml`に同じ指定を書きました。
このプロジェクトの外で、先ほどと同じ`prune --manager brew --dry-run`を実行しました。

| 別のプロジェクトで試したこと | jqとonigurumaは削除候補に入ったか |
| --- | --- |
| `mise.toml`を作成しただけで、miseではまだ読み込んでいない | 両方とも入った |
| `mise trust`で信頼し、`mise config ls`で設定を読み込んだ | 両方とも外れた |
| `mise untrust`で信頼を取り消した | 両方とも入った |
| もう一度信頼し、設定を読み込んだ | 両方とも外れた |

信頼を取り消した後も、`mise config ls --tracked-configs`の一覧にはこの`mise.toml`が残っていました。
一覧に載っていても、[miseは信頼を取り消したプロジェクトの設定を削除候補の判定には使いません](https://github.com/jdx/mise/blob/v2026.11.16/src/config/mod.rs#L1546-L1610)。

今回はすべて`--dry-run`で確認しました。
最後に`brew list --versions jq oniguruma`を実行すると、jq 1.8.2とoniguruma 6.9.10が残っていました。

### Homebrewとmiseを併用する場合の注意点

Homebrewでインストールしたformulaをmiseで更新できたので、今度は逆に、miseでインストールしたformulaをHomebrewで削除してみました。
インストール先に同じ名前のリンクがあるときに、miseがどこまで処理を進めるかも確認しました。

普段使っているMacでは試さず、先ほどと同じくHomebrew 7.0.12を入れた検証用のVMで確認しました。

| VMで試したこと | 結果 |
| --- | --- |
| `/opt/homebrew/bin/rg`に別のファイルへのリンクを作り、`mise bootstrap packages apply brew:ripgrep`を実行 | miseはリンクを上書きせず、終了コード1で停止した。この時点で依存先のpcre2はインストール済みだった |
| 検証用のリンクを退避して同じ`apply`を再実行 | `rg --version`と`brew list --versions ripgrep`の両方で16.0.0を確認できた |
| miseで入れたripgrepを`brew uninstall ripgrep`で削除 | `/opt/homebrew/bin/rg`のリンクが消え、`mise bootstrap packages status`でもripgrepが`missing`になった |

このように、`apply`が途中で止まっても、実行前の状態に戻るとは限りません。
リンクが競合したら、まずはエラーに出たパスのリンク先を確認してください。
移行の際に`/opt/homebrew`をディレクトリごと削除しないでください。

## 設定リポジトリの変更を手元のファイルに反映する

### 検証用のシェルと設定リポジトリを用意する

元のMacと新しいMacの代わりに、1台のMacの一時ディレクトリに、設定リポジトリとそのclone先を用意します。
以下の例では、`$LAB/origin`にある`files/ripgreprc`を、`mode = "copy"`で`$XDG_CONFIG_HOME/ripgrep/config`にコピーします。

```text
origin/
├── config.toml
└── files/
    └── ripgreprc
```

前編の検証環境を残しておく必要はありません。
次の手順で検証用のシェルを起動し、その中で設定リポジトリを用意してください。

:::details macOSで検証環境を用意する手順（bash・zsh共通）

この後の例ではmiseとGitのほかに、JSONの出力を絞り込むためにjqを使います。

まず、今開いているbashかzshで`git --version`を実行してください。
ここでは、Gitが個人設定を読み込まないように[`GIT_CONFIG_GLOBAL`を指定できるGit 2.32以降](https://github.com/git/git/blob/v2.32.0/Documentation/RelNotes/2.32.0.txt#L81-L84)を使います。

次に、今開いているbashかzshで、以下の関数を定義します。
`start_lab`は呼び出すたびに一時ディレクトリを作り、その中で新しいシェルを起動します。
検証用のシェルを起動するときにだけ使うコマンドと環境変数を表にまとめました。

| 指定 | 目的 |
| --- | --- |
| `env -i`、`PATH` | 元のシェルの環境変数を引き継がず、検証用のコマンドとmacOS付属のコマンドを使う |
| `XDG_CONFIG_HOME`などの`XDG_*` | 設定ファイル、ツール、キャッシュ、変更履歴を一時ディレクトリに保存する |
| `MISE_SYSTEM_CONFIG_DIR`、`MISE_SYSTEM_DATA_DIR`、`MISE_TMP_DIR` | miseがシステム共通の設定やデータを探す場所と、一時ファイルの保存先を変更する |
| [`MISE_CEILING_PATHS`](https://github.com/jdx/mise/blob/v2026.11.14/settings.toml#L432-L447) | miseが親ディレクトリをさかのぼって設定を探すときに、`$LAB`で探索を打ち切る |
| `GIT_CONFIG_NOSYSTEM`、`GIT_CONFIG_GLOBAL`、`GIT_TERMINAL_PROMPT` | Gitのシステム設定と個人設定を読み込まず、端末での認証プロンプトも無効にする |

検証用のシェルでも、今使っているGitでリポジトリを作れるようにしておきます。
たとえば、`PATH`ではGit 2.56.1を優先し、miseでは2.27.0を指定して試しました。
`mise which git`で選んだ2.27.0では`git init -b main`が失敗しましたが、`PATH`で先に見つかる2.56.1では成功しました。

ただし、`PATH`で最初に見つかる`git`がmiseの[shim](https://github.com/jdx/mise/blob/v2026.11.14/docs/dev-tools/shims.md#L73-L84)なら、どのGitを使うかはmiseの設定によって変わります。
検証用のシェルでは普段のmiseの設定を読み込みません。
そこで、`git`と`mise`が同じ実行ファイルを指す場合だけ、切り替える前に`mise which git`でGit本体の場所を調べます。

jqもshimにリンクを張って試すと、検証用のシェルではmacOS付属のjqが起動しました。
そのため、jqは`mise which jq`で実行ファイルを探し、見つからなければ`PATH`から探します。
どちらにもなければ、jqのリンクは作りません。

```bash
start_lab() (
    set -e
    lab=$(mktemp -d /private/tmp/mise-local-dev.XXXXXXXX)
    mkdir -p "$lab/bin" "$lab/origin/files" "$lab/new/check"
    mise_bin=$(/usr/bin/which mise)
    git_bin=$(/usr/bin/which git)
    if [ "$git_bin" -ef "$mise_bin" ]; then
        git_bin=$(mise which git)
    fi
    ln -s "$mise_bin" "$lab/bin/mise"
    ln -s "$git_bin" "$lab/bin/git"
    if jq_bin=$(mise which jq 2>/dev/null || /usr/bin/which jq); then
        ln -s "$jq_bin" "$lab/bin/jq"
    fi
    cd "$lab"
    exec env -i LAB="$lab" PATH="$lab/bin:/usr/bin:/bin:/usr/sbin:/sbin" \
        XDG_CONFIG_HOME="$lab/new/config" XDG_DATA_HOME="$lab/new/data" \
        XDG_CACHE_HOME="$lab/new/cache" XDG_STATE_HOME="$lab/new/state" \
        MISE_SYSTEM_CONFIG_DIR="$lab/system/config" MISE_SYSTEM_DATA_DIR="$lab/system/data" \
        MISE_TMP_DIR="$lab/temp" MISE_CEILING_PATHS="$lab" \
        GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null GIT_TERMINAL_PROMPT=0 \
        SHELL="$1" "$@"
)
```

使いたいシェルに合わせて、どちらか一方を実行します。

- zshの場合：`start_lab /bin/zsh -f`
- bashの場合：`start_lab /bin/bash --noprofile --norc`

起動後にもう一度`git --version`を実行し、先ほどと同じバージョンか確認してください。
`jq --version`も実行し、jqが使えることを確認します。

新しく起動したシェルで、検証用の一時ディレクトリと、miseが読み込んでいる設定を確認します。

```shell
echo "$LAB"
mise config ls
```

bashで実行したときの出力です。

```text
/private/tmp/mise-local-dev.dzOPGAiz
```

表示されたのは`echo "$LAB"`の出力だけで、末尾の8文字は起動するたびに変わります。
この時点ではまだ設定ファイルを用意していないので、bashとzshのどちらでも`mise config ls`の出力はありませんでした。
`$LAB`が空だったり、普段使っている設定ファイルが表示されたりした場合は、ここで`exit`を実行して元のシェルに戻ってください。

検証用のシェルでも、`/opt/homebrew`や`/Applications`は普段使っているMacと共通です。
ここでは`mise bootstrap packages upgrade`や`mise bootstrap packages prune`を実行しないでください。
検証が終わったら`exit`で元のシェルに戻ります。

:::

:::details mise専用の設定リポジトリを用意する手順（bash・zsh共通）

`start_lab`で起動したシェルを使います。
`$LAB/origin/config.toml`に次の内容を保存します。

```toml
[tools]
ripgrep = "16.0.0"

[env]
RIPGREP_CONFIG_PATH = "{{ xdg_config_home }}/ripgrep/config"

[dotfiles.ripgrep]
source = "files/ripgreprc"
mode = "copy"
variants = [{ default = true, target = "{{ xdg_config_home }}/ripgrep/config" }]
```

`[tools]`でripgrepのバージョンを、`[env]`でripgrepが読み込む設定ファイルのパスを指定します[^rg]。

`[dotfiles.ripgrep]`の`source`がコピー元、`target`がコピー先です。
[OSなどの条件ごとにコピー先を指定できる](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/managed.md#L625-L646)ので、`variants`には候補を配列で書きます。
どの条件にも当てはまらないときに使うのが、`default = true`の指定です。
今回はOSごとに分けず、`{{ xdg_config_home }}`に合わせてコピー先を変えるので、候補は1つです。

まずは、小文字だけで検索した場合に大文字と小文字を区別しないように、`--smart-case`を1行だけ書いてコミットします。

```shell
printf '%s\n' '--smart-case' > "$LAB/origin/files/ripgreprc"
git -C "$LAB/origin" init -b main
git -C "$LAB/origin" add config.toml files/ripgreprc
git -C "$LAB/origin" -c user.name=Example -c user.email=reader@example.invalid commit -m "Set up ripgrep"
```

`--adopt`に手元のリポジトリを指定し、miseのグローバル設定として取り込みます[^from]。
普段の設定を上書きしないように、`mise config ls`で検証用の設定だけを読み込んでいることを確認してください。

```shell
cd "$LAB/new/check"
mise bootstrap --adopt "$LAB/origin" --only tools --dry-run
```

bashで実行したときの出力です。

```text
Would run: git clone /private/tmp/mise-local-dev.ETliT2MN/origin /private/tmp/mise-local-dev.ETliT2MN/new/config/mise
```

初回はまだ設定リポジトリをcloneしていないので、miseはツールのインストール予定までは表示できません。
bashとzshのどちらでも、`Would run: git clone`の後に、clone元の`$LAB/origin`とclone先の`$LAB/new/config/mise`が順に表示されました。
どちらのパスも、先ほど`echo "$LAB"`で確認した一時ディレクトリの下にあることを確認してください。
この時点では、まだclone先のディレクトリはできていません。

続いてripgrepをインストールします。

```shell
mise bootstrap --adopt "$LAB/origin" --only tools
mise exec -- rg --version | head -n 1
```

```text
ripgrep 16.0.0 (rev 669cb4c755)
```

次に、`mise dotfiles diff`でコピー先に加わる変更を確認します。

```bash
config_dir="${XDG_CONFIG_HOME:-$HOME/.config}"
mise dotfiles status --json | jq -r '.files[].state'
mise dotfiles diff "$config_dir/ripgrep/config" | sed -n '/^@@/,$p'
```

```text
missing
@@ -0,0 +1 @@
+--smart-case
```

`missing`はコピー先にファイルがないことを示しています。
追加する内容が`--smart-case`だけであることを確認してから、検証用のファイルを配置します。

```shell
mise dotfiles apply "$config_dir/ripgrep/config"
mise dotfiles status --json | jq -r '.files[].state'
cat "$config_dir/ripgrep/config"
```

配置後に`status`を確認すると、`missing`から`applied`に変わりました。
コピー先のファイルを`cat`で表示すると、`--smart-case`の1行が入っていました。

:::

### 変更前の検索結果を確認する

ファイルの中身を検索するripgrepには、`--smart-case`を指定してあります。
小文字の`mise`で`tools.txt`を検索し、結果を`matches.txt`に保存してみます。

```shell
printf '%s\n' git Mise mise > tools.txt
mise exec -- rg mise tools.txt > matches.txt
cat matches.txt
```

```text
Mise
mise
```

`Mise`と`mise`の両方が見つかりました。
後から`tools.txt`のどこに書いてあったかを調べるなら、検索結果に行番号も残っていると便利です。
ripgrepは検索結果をターミナルに表示するときは行番号を付けますが、ファイルに出力するときはデフォルトでは付けません[^rg-lines]。

今度は`--line-number`を設定ファイルに追加して、検索結果をファイルに保存した場合も行番号が付くようにしてみます。

### シンボリックリンクを張っている場合

同じ設定変更でも、リポジトリ内のファイルにリンクを張っている場合と、ファイルをコピーしている場合とでは、手元に反映する手順が異なります。

まずは前編の`mode = "symlink"`の例で試した結果です。
この例では`~/.config/ripgrep/config`から、dotfilesリポジトリ内の`.config/ripgrep/config`にリンクを張りました。
冒頭で用意したコピー用の検証環境では、次のコマンドを実行する必要はありません。
元のリポジトリに`--line-number`を追記してコミットし、リンクを張ったMacで次のコマンドを実行しました。

```shell
mise bootstrap --update --only dotfiles
cat ~/.config/ripgrep/config
```

```text
--smart-case
--line-number
```

Gitが新しいコミットまでfast-forwardすると、リンク先のファイルも更新されました。
`~/.config/ripgrep/config`を読み直すと、追加した`--line-number`が確認できました。

### 設定ファイルをコピーしている場合

ここからは、冒頭の検証用のシェルで`mode = "copy"`の例を試します。
元のリポジトリの`files/ripgreprc`に`--line-number`を追記してコミットします。
まずは`--update`を付けずに`mise bootstrap --only dotfiles`を実行してみます。

```shell
printf '%s\n' '--line-number' >> "$LAB/origin/files/ripgreprc"
git -C "$LAB/origin" add files/ripgreprc
git -C "$LAB/origin" -c user.name=Example -c user.email=reader@example.invalid commit -m "Show line numbers"
mise bootstrap --only dotfiles
mise exec -- rg mise tools.txt > matches.txt
cat matches.txt
```

検索結果はまだ`Mise`と`mise`の2行で、行番号は付きませんでした。
`--update`を付けないと、miseは手元の作業ツリーをそのまま使い、元のリポジトリに追加したコミットを取り込みません。

今度は`--update`を付けて実行します。
スクリプトなどから対話なしで実行したときの挙動も確認したいので、標準入力を`/dev/null`につなぎ、出力をログに保存します。

```bash
mise bootstrap --update --only dotfiles </dev/null >"$LAB/update.log" 2>&1
echo "$?"
```

コマンドは終了コード`1`で止まりました。
ところが、`git -C "$XDG_CONFIG_HOME/mise" log -1 --format=%s`で最新のコミットを調べると、すでに`Show line numbers`を取り込んでいました。

### 変更内容を確認してコピー先に反映する

Gitの更新は済んでいましたが、miseはその後のファイルのコピーで処理を中断していました。
設定リポジトリの履歴にはコピー元の変更が残りますが、今回はコピー先のファイルをmiseで追跡していません。
このまま上書きすると、コピー先で編集した内容をmiseで元に戻せないため、上書きするかどうかの確認が入ります。
今回は標準入力を`/dev/null`につないでいるので、その確認に答えられません。

そこで、まずはコピー先のファイルと更新後の設定を比べます。

```shell
mise dotfiles status --json | jq -r '.files[].state'
mise dotfiles diff "$XDG_CONFIG_HOME/ripgrep/config" | sed -n '/^@@/,$p'
```

```text
differs
@@ -1 +1,2 @@
 --smart-case
+--line-number
```

`status`には`differs`と表示されました。
`diff`で見ると、違いは`--line-number`の1行だけです。
差分を確認できたので、検証用のコピー先を1ファイルだけ指定して上書きします。

```shell
mise dotfiles apply --yes "$XDG_CONFIG_HOME/ripgrep/config"
mise exec -- rg mise tools.txt > matches.txt
cat matches.txt
```

```text
2:Mise
3:mise
```

今度は検索結果が`2:Mise`と`3:mise`に変わりました。
それぞれ`tools.txt`の2行目と3行目に一致したことが分かります。

もう一度`mise bootstrap --only dotfiles`を実行すると、miseはすべて配置済みと表示し、コピー先の更新時刻も変わりませんでした。
Gitの更新後も検索結果が変わらないときは、`mise dotfiles diff`を使うと、コピー先にまだ反映していない変更が分かります。

### スクリプトからコピー先までまとめて更新する

では、スクリプトから設定リポジトリの更新とファイルの上書きをまとめて行うには、どうすればよいでしょうか。
`mode = "copy"`を指定したファイルが1つだけの環境で、`--yes`を付ける場合と付けない場合を比べました。
それぞれ別の一時ディレクトリを用意し、どちらも更新前の状態から試しました。

```shell
mise bootstrap --update --only dotfiles --yes </dev/null
```

bashとzshのどちらでも、`--yes`を付けると終了コードは`0`で、コピー先にも`--line-number`が加わりました。
付けなければ終了コードは`1`で、コピー先には`--smart-case`だけが残りました。

では、コピー先のファイルもmiseで追跡していれば、`--yes`を付けなくても上書きできるのでしょうか。

別の一時ディレクトリを用意し、コピー先を`$XDG_CONFIG_HOME/mise/test-out/ripgrep/config`に変えて試しました。
コピー元はどちらもGitで管理し、追跡する場合だけ、コピー先の親ディレクトリに`mode = "track"`を指定しました。
`mise dotfiles files`でコピー先の追跡状況を確認し、先ほどと同じく標準入力を`/dev/null`につないで実行しました。

| コピー先の追跡状況 | `--yes`なし | `--yes`あり |
| --- | --- | --- |
| `untracked`（追跡しない） | 終了コード1。上書きせず | 終了コード0。上書きした |
| `tracked`（追跡する） | 終了コード0。上書きした | 終了コード0。上書きした |

bashとzshで結果は同じでした。
コピー元と内容が違っていても、[miseがコピー先を追跡している場合](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/managed.md#L190-L195)は、`--yes`なしで上書きできました。

ただし、`--only dotfiles`を指定しても、上書きするファイルを個別に選ぶことはできません。
差分を見てから1ファイルだけ上書きしたいときは、先ほどのように`mise dotfiles apply --yes`にファイル名を指定します。

## dotfilesの変更履歴を管理する

Brewfileでインストールするパッケージをそろえても、`rg`の検索オプションまでは引き継げません。
そこで、ここまでは設定リポジトリで編集したファイルを別のMacにコピーしてきました。

では、コピー先で検索オプションを変更したくなったらどうでしょうか。
どのファイルを編集し、もう一方のMacにどう反映するかを、管理方法ごとに比べてみます。

| 管理方法 | どのファイルを編集するか | 別のMacに変更を反映するには |
| --- | --- | --- |
| Gitで管理 | リポジトリ内のファイル | 変更をcommitしてpushし、別のMacでpullする |
| `mode = "copy"`で配置 | 設定リポジトリ内のコピー元 | Gitで変更を共有し、別のMacで`mise dotfiles apply`を実行する |
| `mode = "track"`で履歴を管理 | miseで追跡している手元のファイル | 編集したMacで`mise dotfiles save`と`mise dotfiles sync`を実行し、別のMacで`mise dotfiles sync`と`mise dotfiles pull`を実行する |

たとえば、`rg`が読み込む設定ファイルを直接編集したとします。
このファイルを`track`で追跡しておけば、編集するたびに設定リポジトリへコピーし直す必要はありません。

### 設定ファイルの配置と変更履歴の追跡の違い

まずは、先ほど配置した設定ファイルについて、`mise dotfiles status`と`mise dotfiles files`の出力を比べてみます。

```shell
mise dotfiles status --json | jq -r '.files[].state'
mise dotfiles files --json "$XDG_CONFIG_HOME/ripgrep" | jq -r '.[].status'
```

```text
applied
untracked
```

`status`には`applied`と表示されているので、ファイルは設定どおりに配置できています。
ところが、`files`で変更履歴の追跡状況を確認すると、同じファイルが`untracked`になっています。
`mode = "copy"`だけでは、コピー先を直接編集しても、miseは変更をコピー元に書き戻したり、編集履歴を残したりしません。

どちらのMacでも設定ファイルを直接編集したい場合は、`mode = "track"`で変更履歴を残せます。

### `mode = "track"`で変更履歴を残す

すでにGitで管理しているファイルにシンボリックリンクを張っていれば、リンクを通して編集した内容をそのままコミットできます。
こうしたファイルまで`track`に切り替える必要はありません。

一方、Gitの作業ツリーの外にあるファイルを今の場所で編集しながら履歴を残したい場合は、`mode = "track"`を使えます。
`mise dotfiles save`を実行すると、miseがその時点の内容を履歴用のGitリポジトリに保存します。

ここでは2台のMacの代わりに、同じMac上に環境AとBを用意しました。
環境ごとに設定、データ、キャッシュ、状態の保存先を分けています。

両方の環境で`files/ripgreprc`を直接編集するので、今回はこのファイルを追跡します。
先ほどのコピー先をそのまま追跡する例ではありません。
同じディレクトリに置いたログファイルを履歴から除外できるかも試してみます。

履歴の共有には、設定リポジトリとは別のGitリポジトリを使います。
今回はGitHubなどにリポジトリを用意する代わりに、`git init --bare`で手元に`history.git`を作ります。
通常のGitリポジトリと違い、bareリポジトリにはファイルを編集するための作業ツリーがありません。
今回はAとBの手元でファイルを編集し、`history.git`は履歴の受け渡しにだけ使います。

`start_lab`で起動したbashかzshで次のコマンドを実行します。

```bash
cd "$LAB"
use_machine() {
    export XDG_CONFIG_HOME="$LAB/$1/config"
    export XDG_DATA_HOME="$LAB/$1/data"
    export XDG_CACHE_HOME="$LAB/$1/cache"
    export XDG_STATE_HOME="$LAB/$1/state"
}

for machine in hist-a hist-b; do
    use_machine "$machine"
    mkdir -p "$XDG_CONFIG_HOME/mise/files"
    printf '[settings]\nhistory.notify = false\nhistory.sync = "manual"\n\n[dotfiles]\n"%s/files" = { mode = "track", exclude = ["*.log"] }\n' \
        "$XDG_CONFIG_HOME/mise" > "$XDG_CONFIG_HOME/mise/config.toml"
done

git init --bare -b main "$LAB/history.git"
use_machine hist-a
printf '%s\n' '--smart-case' > "$XDG_CONFIG_HOME/mise/files/ripgreprc"
printf '%s\n' 'example log' > "$XDG_CONFIG_HOME/mise/files/test.log"
```

環境AとBの両方で、miseが各環境の`files`ディレクトリを追跡し、`*.log`を履歴から除外するように設定しました。
miseには[変更を自動で保存するサービス](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/history.md#automatic-saves)もありますが、今回は使いません。
履歴を手元に保存する操作と、ほかのMacと履歴を共有する操作は別です。
どの操作でどのファイルが変わるかを確認するため、[同期方法にも`manual`を指定しました](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/sync.md#L144-L155)。

### 履歴に残すファイルを確認する

まず、`mise dotfiles files`で、どのファイルをmiseが追跡しているか確認します[^history]。

```shell
mise dotfiles files --json "$XDG_CONFIG_HOME/mise/files" | jq -r '.[] | [(.path | split("/") | last), .status] | join(": ")'
```

```text
ripgreprc: tracked
test.log: excluded
```

`ripgreprc`は`tracked`、`test.log`は`excluded`と表示され、ログを除外できたことが分かります。

### 機密情報を含むファイルを扱う場合

トークンなどを誤って保存した場合、後からファイルを暗号化すれば、そのまま履歴を共有してもよいのでしょうか。

[`encrypt = true`を指定する](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/encryption.md)と、miseはageという暗号化ツールと同じ形式でファイルの内容を暗号化してから履歴に保存します。
暗号化するのは履歴に残すファイルの中身だけで、ファイル名や手元のファイルはそのままです。

暗号化した履歴を2台のMacで使う場合は、[それぞれのMacで鍵を用意します](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/encryption.md#L67-L82)。
`[history.encryption]`の`recipients`に指定するのは、2台分の公開鍵です。
秘密鍵はそれぞれのMacに保管し、Gitやmiseの追跡対象には含めません。

では、履歴の保存や復元にも`age`コマンドが必要なのでしょうか。

今回は`age-keygen`で検証用の鍵を2組作った後、`age`と`age-keygen`を`PATH`から外しました。
秘密鍵の場所は、環境ごとに`MISE_AGE_KEY_FILE`で指定しています。
この状態で環境Aから暗号化した履歴を送り、環境Bの秘密鍵で元のファイルを復元できました。
一方、Bに対応する秘密鍵がないと、miseはファイルを復元せずに終了コード1で止まりました。

:::message
[age 1.4.0では、`age-keygen`が標準で生成する鍵の種類が変わりました](https://github.com/FiloSottile/age/releases/tag/v1.4.0)。
この鍵を使うと、mise 2026.11.14では非対話での初回保存に失敗しました。
上記の検証に使ったのは、`age-keygen -pq=false`で作った従来のX25519鍵です。

:::

履歴を共有する例と混ざらないように、別の検証環境に架空の値を書いた`sample.txt`と、履歴を残したい別のファイルを用意しました。
最初は両方とも平文で保存し、次に`sample.txt`だけ暗号化を有効にして、値を書き換えてからもう一度保存しました。
履歴を調べると、2回目の`sample.txt`は暗号化されていましたが、1回目の値は平文のまま読めました。

このまま空のリポジトリを共有先に指定すると、miseは接続先を登録した後、[過去の平文を検出して送信を止めました](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/encryption.md#L189-L211)。
すべての機密情報を検出できるわけではないので、共有先を指定する前に履歴を確認してください。

:::details miseで平文を含む履歴を削除する手順（共有前のみ）

実際の認証情報なら、まず発行元で無効にして再発行します。
自動保存を使っている場合はサービスを停止します。
次の保存で平文が残らないように、対象ファイルを追跡から外すか暗号化を有効にしてください。

[`mise dotfiles history purge`](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/history.md#L475-L505)で、まだ共有していない履歴からファイルを取り除けます。
今回の検証では、共有先が空のままなのを確認し、`mise dotfiles origin --remove`で接続を解除してから、削除対象を確認しました。

```shell
mise dotfiles history purge --dry-run "$XDG_CONFIG_HOME/mise/sample.txt"
```

`2 of 2 checkpoints hold this path`と表示されました。
`purge`の対象には、最初の平文だけでなく、暗号化した2回目の内容も含まれます。

`--dry-run`を外して実行すると、確認後にmiseが履歴を書き換えます。
今回は検証用のファイルに限って`--yes`で確認を省略しました。
2回分の履歴から`sample.txt`だけが消え、手元のファイルと、もう一方のファイルの履歴は残りました。
暗号化を有効にしたまま`mise dotfiles save`で保存し直すと、今度は履歴を送信できました。
共有先にある`sample.txt`の履歴は、暗号化した1回分だけでした。

すでに共有した履歴は、`purge`では書き換えられません。
[公式の手順](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/encryption.md#remove-plaintext-from-history)に沿って共有先やほかのMacの履歴にも対処してください。
バックアップや別のcloneに残った平文も、手元の操作だけでは消えません。

:::

## 複数のMacでdotfilesの変更を共有する

### 変更履歴をGitリポジトリに保存する

ここからは、環境Aで編集した`ripgreprc`を環境Bと共有します。
`mise dotfiles save`で手元の履歴に保存します。
出力に出てくる[`mise dot`は`mise dotfiles`の別名](https://github.com/jdx/mise/blob/v2026.11.14/docs/cli/dotfiles.md#L6-L15)です。
この記事では、コマンド例を`mise dotfiles`に統一しています。

```shell
mise dotfiles save
```

```text
mise history: saved checkpoint 1: initial checkpoint (1 files)
```

`saved checkpoint 1`と表示され、1回目の変更履歴を保存できました。
この時点では、まだ環境Bからは復元できません。

次に、AとBで履歴を共有するために用意した`history.git`を接続先に指定します。
`--sync manual`を指定しても、初回の接続時には過去に保存した内容も含めて履歴を同期します[^sync]。
では、共有してもよい内容かどうかを、どこで確認すればよいでしょうか。

まず、[`--limit 0`で保存した履歴をすべて表示します](https://github.com/jdx/mise/blob/v2026.11.14/docs/cli/dotfiles/history.md#L20-L22)。
指定しない場合は直近の20件だけです。

```shell
mise dotfiles history --limit 0
```

一覧には保存時のIDや説明が表示されますが、ファイルに何を書いたかまでは分かりません。
[各回の変更内容を確認する](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/history.md#L268-L279)には、`history diff`にIDを1つ指定し、`--patch`を付けます。
差分には機密情報も表示されます。
画面共有や端末のログ記録を停止してから実行してください。

```shell
mise dotfiles history diff 1 --patch
```

今回はまだ1回しか保存していないので、IDは`1`です。
複数回保存していれば、一覧のIDごとに差分を確認します。

試しに、別の環境でテキストファイルを3回保存し、2回目にだけ架空の値を書いてみました。
`history show 2`では変更したファイル名は分かりましたが、書き込んだ値は表示されませんでした。
また、`history diff 1 3 --patch`で最初と最後を比べても、途中で削除した値は出てきません。
`history diff 2 --patch`では追加した行に、`history diff 3 --patch`では削除した行に、その値が表示されました。

過去の内容も含めて共有してよいことを確認してから、次のコマンドで接続先を指定します。

```shell
mise dotfiles origin set --sync manual "$LAB/history.git"
```

`connected`は接続先を登録できたことを示します。
続いて`published`とコミットIDが表示されたら、共有先に履歴を送信できています。
Bで復元する前に、Aで保存と送信の状況を確認しておきます。

```shell
mise dotfiles status | sed -n '/checkpoint · latest/p; /Branch: /p; /Last published:/p'
```

```text
  ✓ 1 checkpoint · latest 1 (save, 2026-12-07 14:27): initial checkpoint (1 files)
  Branch: main · Mode: manual
  ↑ Last published: 2026-12-07 14:27
```

今回は保存した履歴が1件で、`main`ブランチへの最終送信時刻も確認できました。
`connected`の後にエラーが出た場合は、`mise dotfiles origin`で接続先を確認し、送信できなかった原因を調べてください。

### 別の環境で設定ファイルを復元する

続いて、Bで`mise bootstrap --adopt`に履歴用のリポジトリを指定し、Aで保存したファイルを復元します。

設定リポジトリを取り込むときにも`--adopt`を使いました。
では、miseは設定リポジトリと履歴用のリポジトリをどうやって見分けるのでしょうか。

`mise dotfiles origin set`で履歴を共有すると、共有先のブランチに[`.mise-history/format.toml`](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/from-repository.md#L42-L45)ができます。
このファイルがあれば、miseは追跡中のファイルを履歴から復元します。
なければ、リポジトリの内容をグローバル設定として取り込みます。

設定リポジトリの初回のdry-runではcloneの予定しか表示されませんでしたが、今回は復元するファイルも確認できました。

```shell
use_machine hist-b
mise bootstrap --adopt "$LAB/history.git" --only dotfiles --dry-run
mise bootstrap --adopt "$LAB/history.git" --only dotfiles
cat "$XDG_CONFIG_HOME/mise/files/ripgreprc"
```

Bのファイルを`cat`で読むと、Aで保存した設定が入っていました。

```text
--smart-case
```

Bの`files`ディレクトリには`ripgreprc`だけがあり、除外した`test.log`はありませんでした。
AとBにはそれぞれ別の`config.toml`を用意し、`files`ディレクトリだけを追跡しているので、Aのグローバル設定全体がBにコピーされることはありません。

### 同じファイルを編集したときに`sync`と`pull`で何が変わるか

Aでは`--line-number`、Bでは`--hidden`を同じ位置に追加して、それぞれの履歴に保存します。

```shell
use_machine hist-a
printf '%s\n' '--line-number' >> "$XDG_CONFIG_HOME/mise/files/ripgreprc"
mise dotfiles save "$XDG_CONFIG_HOME/mise/files/ripgreprc"

use_machine hist-b
printf '%s\n' '--hidden' >> "$XDG_CONFIG_HOME/mise/files/ripgreprc"
mise dotfiles save "$XDG_CONFIG_HOME/mise/files/ripgreprc"
```

先にAの変更を履歴用のリポジトリへ送ってから、Bで同期します。
Bでは、`sync`と`pull`の出力を別々に保存し、それぞれの終了コードを確認します。

```bash
use_machine hist-a
mise dotfiles sync
use_machine hist-b
mise dotfiles sync >"$LAB/sync.log" 2>&1
echo "$?"
mise dotfiles pull >"$LAB/pull.log" 2>&1
echo "$?"
```

```text
0
1
```

`sync`の終了コードは`0`でしたが、続く`pull`は`1`で止まりました。
それぞれのログから、競合を知らせる行を抜き出します。

```shell
sed -n '/^mise WARN .*conflict/p' "$LAB/sync.log"
sed -n '/^mise ERROR sync paused:/p' "$LAB/pull.log"
```

```text
mise WARN  history: 1 conflict(s) need a decision; `mise dot status` lists them
mise ERROR sync paused: resolve all 1 conflict(s) before sharing resumes; `mise dot pull --take-remote-all` chooses the repository's version for every conflict at once, and `mise dot status` says whether any path still needs a different fix
```

警告にある`mise dot status`と`mise dotfiles status`を競合中のBで実行すると、通常の出力も`--json`の出力もそれぞれ一致しました。
`sync`の警告には`1 conflict(s) need a decision`、`pull`のエラーには`sync paused`とあります。
履歴を同期できても競合は解消していないので、Bのファイルには`--hidden`が残っていました。

エラーにある`--take-remote-all`を使うと、競合したファイルすべてにリモートの変更を反映します。
今回は差分を確認してから、対象のファイルを指定して反映します。

### 変更が競合したファイルの差分を確認する

どちらの変更を残すか決めるため、Bでファイル名を指定して差分を見ます。

```shell
mise dotfiles conflicts "$XDG_CONFIG_HOME/mise/files/ripgreprc" | sed -n '/^@@/,$p'
```

```diff
@@ -1,2 +1,2 @@
 --smart-case
---hidden
+--line-number
```

今回は行番号を表示したいので、`mise dotfiles pull --take-remote`でこのファイルだけを指定し、Bで追加した`--hidden`をAの`--line-number`に置き換えます。

```shell
mise dotfiles pull --take-remote "$XDG_CONFIG_HOME/mise/files/ripgreprc"
cat "$XDG_CONFIG_HOME/mise/files/ripgreprc"
```

`cat`の出力はAと同じになりました。

```text
--smart-case
--line-number
```

`pull`を実行すると、Bで直接編集していた`files/ripgreprc`が更新されました。
前半の例のように、このファイルを`mode = "copy"`で別の場所にも配置している場合は、続けて`mise dotfiles apply`を実行し、コピー先にも変更を反映します[^sync]。

### 変更履歴もmiseで管理するかどうか

設定リポジトリで編集したファイルを各Macに配るだけなら、これまでどおりGitやchezmoiを使えます。
一方、どちらのMacでも作業ツリーの外にあるファイルを直接編集する場合は、`mode = "track"`でその変更を保存できます。
先ほどの例では、コピー元に変更を書き戻すことなく、AとBで編集した行を比較できました。

履歴をmiseで管理する場合も、設定と履歴を同じリポジトリにまとめる必要はありません。

### 応用：設定と履歴を同じGitリポジトリで管理する

どちらにするか迷ったら、ここまでの例のように[履歴用に空の非公開リポジトリを用意する](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/sync.md#L383-L385)ほうが簡単です。
最初に履歴を送るときに、自分でブランチを作る必要がありません。
設定用のリポジトリを公開していても、履歴は非公開にできます。

一方、設定と履歴を共有する相手が同じなら、[非公開リポジトリを1つ用意してブランチを分ける方法](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/sync.md#L346-L385)もあります。
Gitの接続先とアクセス権をまとめて管理できますが、新しいMacに設定と履歴を取り込む順番に注意が必要です。

ここからは、mise 2026.11.14を使ってbashとzshで試した例を紹介します。

| 管理するもの | リモートのブランチ | 検証環境での保存先 |
| --- | --- | --- |
| `config.toml`などのグローバル設定 | `main` | `$XDG_CONFIG_HOME/mise`（作業ツリー） |
| miseが保存した`ripgreprc`の変更履歴 | `mise-history` | `$XDG_STATE_HOME/mise/history/repo.git`（履歴用のbareリポジトリ） |

ブランチを分けてもリポジトリの公開範囲は変わりません。
miseは過去に保存した内容もリモートに送るので、履歴の共有には非公開リポジトリを使ってください。

先ほどはBで作業を終えました。
ここからは別のリポジトリを使うので、いったん`exit`で元のシェルに戻ります。
前半で定義した`start_lab`を使って、新しいシェルを起動してください。

:::details mainブランチの準備と環境A・Bへの取り込み（bash・zsh共通）

`start_lab`で起動した直後のシェルで、`mise config ls`に何も表示されないことを確認します。
今回は、設定と履歴を共有するためのbareリポジトリを`$LAB/setup.git`に作ります。
まず、`$LAB/origin`で`config.toml`と`.gitignore`をコミットし、`main`をpushします。

```bash
SETUP_REPO="$LAB/setup.git"
git init --bare -b main "$SETUP_REPO"
git -C "$LAB/origin" init -b main
printf '%s\n' '[settings]' 'history.notify = false' 'history.sync = "manual"' > "$LAB/origin/config.toml"
printf '%s\n' 'files/' 'config.local.toml' 'conf.d/*.local.toml' > "$LAB/origin/.gitignore"
git -C "$LAB/origin" add config.toml .gitignore
git -C "$LAB/origin" -c user.name=Example -c user.email=reader@example.invalid commit -m "Set up mise"
git -C "$LAB/origin" push "$SETUP_REPO" main
```

`files/`の中身は履歴用のブランチで管理します。
また、miseが同期先を書き込む`config.local.toml`と、環境ごとに作る`conf.d/*.local.toml`も`main`には含めません。

新しいシェルでもう一度`use_machine`を定義し、AとBの両方に`main`の設定を取り込みます。
今回はAとBで`$XDG_CONFIG_HOME`が異なるため、それぞれの`conf.d/tracking.local.toml`に`files`の絶対パスと除外するファイルを書きます。

```bash
use_machine() {
    export XDG_CONFIG_HOME="$LAB/$1/config"
    export XDG_DATA_HOME="$LAB/$1/data"
    export XDG_CACHE_HOME="$LAB/$1/cache"
    export XDG_STATE_HOME="$LAB/$1/state"
}

for machine in hist-a hist-b; do
    use_machine "$machine"
    mise bootstrap --adopt "$SETUP_REPO" --only dotfiles
    mkdir -p "$XDG_CONFIG_HOME/mise/conf.d"
    printf '[dotfiles]\n"%s/files" = { mode = "track", exclude = ["*.log"] }\n' \
        "$XDG_CONFIG_HOME/mise" > "$XDG_CONFIG_HOME/mise/conf.d/tracking.local.toml"
done
```

:::

準備が終わったら、Aに切り替えて`ripgreprc`と`test.log`を作ります。
変更を保存したら、`mise dotfiles status`で手元の履歴の保存先を確認します。

```bash
use_machine hist-a
mkdir -p "$XDG_CONFIG_HOME/mise/files"
printf '%s\n' '--smart-case' > "$XDG_CONFIG_HOME/mise/files/ripgreprc"
printf '%s\n' 'example log' > "$XDG_CONFIG_HOME/mise/files/test.log"
mise dotfiles save
mise dotfiles status | sed -n '/Local history:/p'
```

検証用の一時ディレクトリを`$LAB`に置き換えると、次のように表示されました。

```text
  Local history: $LAB/hist-a/state/mise/history/repo.git
```

ここで表示されたパスを`LOCAL_HISTORY`に代入します。
bashとzshでは、`--json`を付けて同じパスを取り出せます。

```bash
LOCAL_HISTORY=$(mise dotfiles status --json | jq -er '.history.history_repo')
git --git-dir "$LOCAL_HISTORY" rev-parse --is-bare-repository
```

どちらのシェルでも`true`と表示され、履歴の保存先がbareリポジトリだと確認できました。

設定用の`main`と手元の履歴には共通のコミットがないので、履歴の同期には別のブランチを使います。
では、`mise dotfiles origin set`で、まだ作っていない`mise-history`ブランチを指定できるのでしょうか。

手元に空のbareリポジトリと、設定用の`main`だけがあるbareリポジトリを用意しました。
どちらも`mise dotfiles origin set`に`--branch mise-history --sync manual`を付けて、実行結果を比べました。

| リモートにあるブランチ | 実行結果 |
| --- | --- |
| なし | miseが`mise-history`を作成し、手元の履歴をpushした（終了コード0） |
| `main`のみ | `mise-history`がないというエラーで停止した（終了コード1） |

bashとzshで同じ結果になりました。
[すでにブランチがあるリポジトリでは、同期先のブランチをあらかじめ作っておく必要があります](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/sync.md#L405-L414)。

今回の`$SETUP_REPO`には設定用の`main`があるので、初回だけGitで手元の履歴を`mise-history`にpushしてから、miseの同期先に指定します。
`mise dotfiles origin set`より先にGitで履歴を送るため、ここではpushする前に共有してよい内容か確認してください。
先ほどと同じく、`mise dotfiles history --limit 0`でIDを調べ、`mise dotfiles history diff <ID> --patch`で各回の変更を確認します。

```shell
git --git-dir "$LOCAL_HISTORY" push "$SETUP_REPO" refs/heads/main:refs/heads/mise-history
mise dotfiles origin set --branch mise-history --sync manual "$SETUP_REPO"
```

`git --git-dir`で手元の履歴用リポジトリを指定したので、`refs/heads/main`はそのリポジトリの`main`を指します。

次に、Bで`?ref=mise-history`を指定して、Aで保存した`ripgreprc`を復元します。
miseは[ブランチに`.mise-history/format.toml`があるかどうか](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/from-repository.md#L42-L44)で、履歴を保存したリポジトリかどうかを判別します。
今回は`mise-history`にこのファイルがあるので、[miseはこのブランチを手元の履歴用リポジトリに取り込みます](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/from-repository.md#L152-L165)。
設定用の作業ツリーで`main`から`mise-history`に切り替えるわけではありません。

```bash
use_machine hist-b
mise bootstrap --adopt "$SETUP_REPO?ref=mise-history" --only dotfiles
cat "$XDG_CONFIG_HOME/mise/files/ripgreprc"
```

Bでも`files`を追跡する設定が必要なのでしょうか。
Bに`conf.d/tracking.local.toml`を用意した場合と、用意しなかった場合を比べました。

| Bの追跡設定 | `--adopt`の結果 | Bの`files/ripgreprc` |
| --- | --- | --- |
| あり | 終了コード0、復元は1件 | `--smart-case`が入っていた |
| なし | 終了コード0、復元は0件 | ファイルがなかった |

bashとzshで同じ結果になりました。
どちらの条件でも、除外した`test.log`はありませんでした。
今回のように追跡設定を`main`に含めない場合は、復元先でも先に追跡するファイルを指定しておきます。
`--adopt`が正常に終了しただけでは、ファイルを復元できたかどうかまでは分かりません。

:::details mainブランチで追跡設定を共有する場合（bash・zsh共通）

前半の`mode = "copy"`の例では、`variants`の`target`に`{{ xdg_config_home }}`を使ってコピー先を指定できました。
ところが、[`mode = "track"`では`target`を指定できません](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/reference.md#L79-L90)。
また、[miseは`[dotfiles]`のキーに書いたテンプレートを展開しません](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/managed.md#L633-L660)。

実際に、`variants`の`target`に`{{ xdg_config_home }}/mise/files`を指定した場合と、同じ文字列をキーに書いた場合を試しました。
どちらも`mise dotfiles paths`で`invalid`と表示され、`ripgreprc`を追跡できませんでした。

一方、どのMacでもホームディレクトリから見たパスが同じなら、次の設定を`main`の`config.toml`に書いて共有できます。

```toml
[dotfiles]
"~/.config/mise/files" = { mode = "track", exclude = ["*.log"] }
```

検証用のVMでAとBの環境を切り替え、Bでは`git clone`で`main`を取得しました。
続けてAの履歴を取り込むと、Bに`conf.d/tracking.local.toml`を用意しなくても、`ripgreprc`を復元できました。

では、先ほどのように`main`を取り込んでから追跡設定を追加する場合と、最初から`main`に書いておく場合で、復元の手順は変わるのでしょうか。

今度は一時ディレクトリを使い、AとBで同じ絶対パスを追跡するように設定しました。
Bの設定と履歴がまだない状態から、次の3通りを試しました。
いずれも最後に`?ref=mise-history`を指定して`mise bootstrap --adopt`を実行しています。

| Bで`main`を取得する方法 | 追跡設定を用意するタイミング | 復元直前のBの履歴 | 復元結果 |
| --- | --- | --- | --- |
| `mise bootstrap --adopt` | 取得後に`conf.d/tracking.local.toml`に書く | なし | `ripgreprc`を復元 |
| `mise bootstrap --adopt` | あらかじめ`main`に書く | `before bootstrap` | 終了コード1で停止 |
| `git clone` | あらかじめ`main`に書く | なし | `ripgreprc`を復元 |

`main`に追跡設定があると、`--adopt`で設定を取り込んだ時点で、miseはBに`before bootstrap`というコミットを作りました。
このコミットとAの履歴には共通の祖先がないため、miseは`local and origin histories are unrelated`と表示して復元を中断しました。

追跡設定も`main`で共有するなら、新しいMacでは先に`git clone`で`main`を取得し、履歴の取り込みにだけ`--adopt`を使います。
一方、本文のように追跡設定をMacごとに用意するなら、`--adopt`で`main`を取り込んだ後に追跡設定を追加します。
どちらの手順でも、bashとzshで`ripgreprc`を復元できました。

先に`git clone`した場合、履歴の取り込みには`--only dotfiles`が必要なのでしょうか。

`main`に動作確認用の`bootstrap`タスクを追加し、復元先を用意し直して`--only dotfiles`の有無を比べました。
どちらの場合も、miseは`mise-history`にある`.mise-history/format.toml`で履歴用のブランチだと判断します。
履歴の取り込み先は`$XDG_STATE_HOME/mise/history/repo.git`です。
設定用の作業ツリーは`main`のままで、コミットも`config.toml`の内容も変わりませんでした。

ただし、設定ディレクトリに何も書き込まないわけではありません。
どちらの場合も、miseは`files/ripgreprc`を復元し、同期先を`config.local.toml`に書き込みました。
`bootstrap`タスクが動いたのは、`--only dotfiles`を省いたときだけです。
ここでは復元後に実行する処理を絞るために、`--only dotfiles`を付けています。

また、[既存の作業ツリーの`origin`と履歴の取得元は同じリポジトリである必要があります](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/from-repository.md#L152-L165)。
`origin`を別のリポジトリに変えて試すと、`--only dotfiles`を付けても、miseはファイルを復元する前に終了コード1で止まりました。

:::

最後に、追跡設定を用意した環境で、Aの変更がどのタイミングでBに反映されるかを確認しました。

```bash
use_machine hist-a
printf '%s\n' '--line-number' >> "$XDG_CONFIG_HOME/mise/files/ripgreprc"
mise dotfiles save
mise dotfiles sync

use_machine hist-b
mise dotfiles sync
cat "$XDG_CONFIG_HOME/mise/files/ripgreprc"
mise dotfiles pull
cat "$XDG_CONFIG_HOME/mise/files/ripgreprc"
```

Bで`sync`を実行した直後は`--smart-case`だけでしたが、`pull`を実行すると`--line-number`が加わりました。
AとBの設定用の作業ツリーは、どちらも`main`のままでした。
`main`のコミットと両環境の`config.toml`に変更はありませんでした。

検証を終えたら、`exit`で元のシェルに戻ります。

## まとめ

今回は、Macの開発環境をセットアップした後で、パッケージや設定ファイルを変更してみました。

Homebrewでインストールしたformulaをmiseで更新できました。
一方、Brewfileに残したパッケージまで`prune`の削除候補に入ることがありました。
Homebrewとmiseを併用するなら、削除する前に`--dry-run`で候補を確認しておきたいところです。

設定ファイルは、コピー元をGitで更新しても、コピー先に同じ変更が反映されるとは限りません。
今回は`mise dotfiles diff`で差分を確認し、`mise dotfiles apply`でコピー先を更新すると、検索結果に行番号が付きました。

複数のMacでファイルを直接編集する場合は、`mode = "track"`で変更履歴を残せます。
`mise dotfiles sync`で履歴を同期した後、`mise dotfiles pull`で手元のファイルに反映します。
同じ箇所を両方で編集した場合も、差分を見てからどちらの変更を残すか選べました。

[^tested]: 前後編を通しての検証日は2026年11月27日・28日、12月1日・2日・4日・5日・6日・7日・8日です（日本時間）。
[^mac-native]: mise 2026.11.16の[Homebrew formulae](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew.md)と[Bootstrap packages](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/index.md)。
[^existing-cask]: mise 2026.11.16の[インストール済みのアプリケーションを引き継ぐ条件](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew-cask.md#adopt-an-existing-app)と[Homebrewで入れたcaskの扱い](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew-cask.md#casks-installed-by-homebrew)。
[^from]: [Bootstrap from a repository（mise 2026.11.14）](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/from-repository.md)
[^rg]: [ripgrep User Guide: Configuration file](https://github.com/BurntSushi/ripgrep/blob/16.0.0/GUIDE.md#configuration-file)
[^rg-lines]: [ripgrep 16.0.0の`--line-number`と`--no-line-number`のヘルプ](https://github.com/BurntSushi/ripgrep/blob/16.0.0/crates/core/flags/defs.rs#L3924-L3984)
[^update]: [mise bootstrap のオプション](https://github.com/jdx/mise/blob/v2026.11.14/docs/cli/bootstrap.md)、[mise self-update の対象](https://github.com/jdx/mise/blob/v2026.11.14/docs/cli/self-update.md)
[^history]: [Dotfiles history: Exclude files from one directory](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/history.md#L585)
[^sync]: [Sync across machines](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/sync.md)
