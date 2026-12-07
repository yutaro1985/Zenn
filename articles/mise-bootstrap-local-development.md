---
title: "mise bootstrapとdotfilesでMacの開発環境を一元管理する"
emoji: "🧰"
type: "tech"
topics: ["mise", "macos", "dotfiles", "bash", "zsh"]
published: false
---

## はじめに

[mise](https://zenn.dev/yutaro1985/articles/introduction_of_mise)を使うと、プロジェクトごとにNode.jsやPythonなどのバージョンを切り替えられます。
チーム開発編では、リポジトリをcloneしてプロジェクトのツールをそろえ、テストを実行するところまでを扱いました。

では、新しいMacに普段使っているツールを入れたり、シェルやCLIの設定ファイル（dotfiles）を配置したりする場合はどうでしょうか。

これまでMacで開発用のツールをそろえるには、パッケージマネージャーの[Homebrew](https://brew.sh/ja/)がほぼ必須でした。
miseのアップデートで、Homebrew本体を入れなくても、Homebrewのパッケージをmiseで管理できるようになりました。

今回は、dotfilesを管理しているGitリポジトリにmiseの設定ファイルも置いてみます。
新しいMacで`mise bootstrap`にこのリポジトリを指定すると、パッケージのインストールと設定ファイルの配置をまとめて行えます。

たとえば、ファイルの中身を検索するripgrep（`rg`）は、バージョンをそろえても、普段使っている検索オプションまでは引き継げません。
そこで、検索オプションを書いた設定ファイルも一緒に配置して、`rg`の検索結果がどう変わるかを試しました。
セットアップ後に設定を変更したり、複数のMacで変更履歴を共有したりする方法は、後編で紹介します。

## 検証環境

普段使っているMacの環境を変えずに試すため、Apple Silicon Mac上に検証用の仮想マシン（VM）を用意しました[^tested]。
VMのOSはmacOS 26.6.2（arm64）です。
OpenSSLとFirefoxのインストールはHomebrewを入れていないVMで試しました。
Homebrewとの併用や、手動で入れたアプリケーションを引き継ぐ場合の比較には、Homebrew 7.0.12または7.0.19を入れたVMを使いました。
Firefoxの更新については、HomebrewのないVMで、新しくインストールした場合と手動で入れたものを引き継いだ場合を比べました。

CLIのインストールやdotfilesの配置は、普段使っているMac（macOS 27.2.1、arm64）でも試しました。
その際は、miseの設定やツールの保存先に一時ディレクトリを指定しています。
miseのバージョンは2026.11.14と2026.11.16で、主にbashとzshで検証しました。

## Homebrewやdotfiles管理ツールとmiseをどう使い分けるか

Homebrewでは、インストールしたいパッケージを[Brewfile](https://docs.brew.sh/Brew-Bundle-and-Brewfile)に書いておくと、別のMacでも`brew bundle`でまとめてインストールできます。
Homebrewで使うインストール定義のうち、CLIやライブラリ向けのものをformula、GUIアプリケーションなどに使うものをcaskと呼びます。

設定ファイルも、GNU Stowやchezmoiといったdotfiles管理ツールを使っていれば、自分でコピーする必要はありません。
たとえばchezmoiなら、Gitで管理している設定ファイルを`chezmoi apply`でホームディレクトリに配置できます。

今の作業をどこまでmiseで置き換えられるのか、パッケージのインストールと設定ファイルの配置に分けて比較してみます。

| 今の作業 | miseで管理する場合 | 今のツールを使い続ける場合 |
| --- | --- | --- |
| HomebrewでCLIを入れる | `[tools]`にバージョンを書く。プロジェクトごとに異なるバージョンも選べる | 移さないCLIはBrewfileに残し、`brew bundle`で入れる |
| HomebrewでMac全体にライブラリやGUIアプリケーションを入れる | Apple Silicon Macなら、対応するformulaやcaskを`[bootstrap.packages]`に書いてmiseで入れられる[^brew-packages] | Homebrewで入れたcaskの更新・削除は引き続きHomebrewで行う。`brew services`のサービス起動もmiseは引き継がない |
| [GNU Stow](https://www.gnu.org/software/stow/manual/stow.html)で設定ファイルにリンクを張る | 1ファイルなら`[dotfiles]`の[`mode = "symlink"`](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/managed.md#L52-L66)でリンクを作れる | ほかのリンクはStowのままでよい。どちらでもリンクを通して編集すれば元のファイルが変わる |
| [chezmoi](https://www.chezmoi.io/user-guide/manage-machine-to-machine-differences/#use-templates)で設定ファイルを配る | 内容が固定なら`mode = "copy"`で配置できる。Goテンプレートをmiseで使うには[Teraのテンプレート](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/managed.md#L231-L240)に書き直す | 端末ごとに内容を変えるGoテンプレートは、引き続き`chezmoi apply`で配れる |

GNU Stowについては公式マニュアルをもとに比較しました。

### Homebrewを入れずに済むか確認する

新しいMacにHomebrewを入れずに済むかどうかは、今使っているパッケージと、普段`brew`コマンドで何をしているかによって変わります。
すでにBrewfileがあれば、中身を見ながら次の点を確認してみてください。

- CLIは`mise registry`で探し、必要なバージョンを`[tools]`で指定できるか確認します。
- ライブラリやアプリケーションは、miseが対応している[formulaのインストール方法](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew.md)や[caskの配布形式](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew-cask.md#supported-artifacts)を確認します。
- 手動で入れたアプリケーションは、caskに`auto_updates: true`の指定があるか確認します。
  この指定によって、後述する`adopt = true`で引き継げる条件が変わります。
- `brew services`で起動しているサービスや、`brew --prefix`を呼び出すビルドスクリプトがないか調べます。

パッケージをインストールできても、スクリプトの中で`brew`を呼び出していれば、そのままでは動きません。
今回はOpenSSLを使って、`brew --prefix`の代わりにmiseでインストール先を調べる方法も試しました。

## dotfilesリポジトリにmiseの設定をまとめる

まず、今回使うリポジトリの中身を見てみます。
シェルの起動ファイルやripgrepの設定ファイルと一緒に、miseのグローバル設定を`.config/mise/config.toml`に置きます。

```text
dotfiles/
├── .zshrc
└── .config/
    ├── mise/config.toml
    └── ripgrep/config
```

### CLIとMac全体で使うパッケージを指定する

今回はripgrepのほかに、JSONを読むためのjq、ビルドに使うOpenSSL、ブラウザのFirefoxを入れてみます。
プロジェクトごとにバージョンを切り替えたいCLIは`[tools]`に、Mac全体で使うライブラリやGUIアプリケーションは`[bootstrap.packages]`に書きます。

dotfilesリポジトリの`.config/mise/config.toml`に次のように書きます。

```toml
[tools]
ripgrep = "16.0.0"
jq = "1.8.2"

[bootstrap.packages]
"brew:openssl@3" = { os = "macos" }
"brew-cask:firefox" = { os = "macos" }
```

`brew:`や`brew-cask:`と書いていますが、miseは`brew`コマンドを実行せずに、Homebrewのパッケージ定義や配布物を使います。
Apple Silicon Macでは、miseがformulaを`/opt/homebrew`に、Firefoxを`/Applications`に配置します。
`/opt/homebrew`がまだなければ、miseはこのディレクトリを作るときに`sudo`を使います。
Intel Macでは`brew:`を使えません。
また、`brew services`で起動していたサービスを使うには、起動方法を別に用意します[^mac-native]。

### 設定ファイルの配置先を指定する

パッケージのインストールだけでなく、設定ファイルの配置もmiseで行うことができます。
同じ`config.toml`に、ripgrepの設定ファイルをどこに置くかも書いておきます。
たとえば、`XDG_CONFIG_HOME`を設定していないMacでは、`~/.config/ripgrep/config`にシンボリックリンクを作ります。
このリンクが参照するのは、リポジトリ内の`.config/ripgrep/config`です。

```toml
[env]
RIPGREP_CONFIG_PATH = "{{ xdg_config_home }}/ripgrep/config"

[dotfiles.ripgrep]
source = "../ripgrep/config"
mode = "symlink"
variants = [{ default = true, target = "{{ xdg_config_home }}/ripgrep/config" }]
```

配置先を固定するなら、`[dotfiles."~/.config/ripgrep/config"]`のようにパスを直接指定できます。
この場合、`variants`は不要です。

今回は`XDG_CONFIG_HOME`に合わせてリンクを作る場所を変えたいので、`[dotfiles.ripgrep]`と名前を付け、`variants`の`target`に配置先を書きました[^managed]。
`variants`ではOSごとに配置先を変えられます。
ここでは条件を付けずに同じ式を使うので、`default = true`を指定しています。

`source`には、`config.toml`があるディレクトリから見た相対パスを指定します。
リンク先の`.config/ripgrep/config`には`--smart-case`を1行だけ書いておきます。
たとえば、この設定で小文字の`mise`を検索すると、大文字で始まる`Mise`も見つかります。

設定ファイルを配置しただけでは、ripgrepはそのファイルを読み込みません。
そこで、`[env]`で環境変数`RIPGREP_CONFIG_PATH`にリンクのパスを指定します[^rg]。
`{{ xdg_config_home }}`には環境変数`XDG_CONFIG_HOME`の値が入ります。
macOSでこの環境変数を設定していなければ、miseは`~/.config`を使います。

### 今使っている設定ファイルを登録する

すでにMacで使っているファイルをコピーして管理したい場合は、[`mise dotfiles`](https://github.com/jdx/mise/blob/v2026.11.16/docs/cli/dotfiles.md)で登録できます。
公式の使用例に出てくる`mise dot`は`mise dotfiles`の短縮名です。

:::details mise dotfiles addで既存の設定を登録する手順（元のMac）

ここからは、先ほどのシンボリックリンクの例とは別に、miseのグローバル設定にコピー元のファイルを置く方法を紹介します。
元のMacに`ripgrep/config`がある状態で、[`mise dotfiles add`](https://github.com/jdx/mise/blob/v2026.11.16/docs/cli/dotfiles/add.md)を実行します。
bashとzshでは、ripgrepの設定を探す場所と、miseのグローバル設定を置く場所を次のように指定します。

```bash
config_dir="${XDG_CONFIG_HOME:-$HOME/.config}"
mise_dir="${MISE_CONFIG_DIR:-$config_dir/mise}"
mkdir -p "$mise_dir"
mise -C "$mise_dir" dotfiles add --mode copy --source files/ripgreprc --no-apply --dry-run "$config_dir/ripgrep/config"
```

`-C`でmiseのグローバル設定のディレクトリを指定し、まずは`--dry-run`で登録予定の内容を確認します。
内容に問題がなければ、次のコマンドで登録します。

```bash
mise -C "$mise_dir" dotfiles add --mode copy --source files/ripgreprc --no-apply "$config_dir/ripgrep/config"
```
実行すると、miseは今使っているファイルを`files/ripgreprc`にコピーし、グローバル設定の`config.toml`に`[dotfiles]`の項目を追加しました。
`--no-apply`を付けているので、登録した内容を元のファイルに書き戻すことはありません。
今回の検証では、miseが配置先に一時ディレクトリの絶対パスを書き込みました。
別のMacでも使えるように、配置先は先ほどの例と同じく`{{ xdg_config_home }}`を使った指定に直します。
設定ファイルに認証情報などがないか確認してから、`config.toml`とコピー元のファイルを一緒にGitで管理します。

:::

## 新しいMacに開発環境を構築する

### miseとGitを用意する

新しいMacでは、まず[公式の手順](https://github.com/jdx/mise/blob/v2026.11.16/docs/installing-mise.md#L30-L42)でmiseをインストールします。

dotfilesリポジトリを取得するためのGitも、Homebrewを使わずに用意できます。
ターミナルで`git --version`を実行してみてください。
インストールを求められたら、[Git公式の案内](https://git-scm.com/book/en/v2/Getting-Started-Installing-Git)に沿って`Xcode Command Line Tools`をインストールします。
インストールが終わったら、もう一度`git --version`でバージョンを確認します。

Homebrewを入れていない環境で試すため、追加のソフトウェアを含まない[Cirrus LabsのmacOSイメージ（vanilla）](https://github.com/cirruslabs/macos-image-templates#macos-packer-templates-for-tart)からVMを作りました。
このVMには[mise 2026.11.16](https://github.com/jdx/mise/releases/tag/v2026.11.16)をインストールしました。
VM内で`command -v brew`を実行すると、出力はありませんでした。
`/opt/homebrew`と`/Applications/Firefox.app`が存在しないことも確認しました。
VMではAppleの開発ツールを追加せず、[GitHub Desktopが配布するGit 2.56.1](https://github.com/desktop/dugite-native/releases/tag/v2.56.1)を使いました。
後述の配置先の検証では、Gitの起動時に`GIT_EXEC_PATH`を指定し、同梱の補助コマンドを使っています。

### `--from`と`--adopt`の使い分け

dotfilesリポジトリの一部をmiseのグローバル設定として使う場合は、`mise bootstrap --from`に`--config-dir`を指定します。
一方、mise専用のリポジトリなら、ルートに`config.toml`を置いて`mise bootstrap --adopt`で取り込みます。
この場合、miseはグローバル設定のディレクトリにリポジトリを直接cloneします。

:::message alert
`--from`や`--adopt`に指定したリポジトリの設定に従って、miseはツールをインストールしたり、hookを実行したりします。
`--dry-run`を付ける場合も、先にリポジトリの設定やhook、テンプレートの中身を確認してください。
`mise bootstrap --dry-run`では、miseはツールをインストールせず、hookも実行しません。
ただし、ファイルの配置方法によっては、変更内容を調べる段階でコマンドを実行することがあります[^plan]。

- 今回使う`[dotfiles]`では、`--dry-run`のときにmiseはテンプレートを展開しません。
- セットアップ時にファイルを作る`[bootstrap.files]`で`template = true`を指定すると、miseは手元のファイルと比較するためにテンプレートを展開します。
  テンプレート内に`exec()`があれば、そのコマンドも実行します。
:::

チーム共通の設定を使う場合も含めて、リポジトリの用途ごとに、初回のコマンドと手元に残るファイルをまとめました[^from]。

| リポジトリに置くもの | 初回の操作 | Macに残るものと更新方法 |
| --- | --- | --- |
| dotfilesリポジトリの一部に置いた個人の設定 | `mise bootstrap --from <リポジトリ> --from-dir ~/.dotfiles --config-dir .config/mise` | グローバル設定のディレクトリ（通常は`~/.config/mise`）からclone先の`.config/mise`にリンクを張る。リポジトリ全体は`~/.dotfiles`に残る |
| 個人のグローバル設定。ルートに`config.toml`を置く | `mise bootstrap --adopt <リポジトリ>` | グローバル設定のディレクトリ（通常は`~/.config/mise`）がGitの作業ツリーになり、`mise bootstrap --update`で更新できる |
| チームの端末に適用する`mise.toml`や設定ファイル | `mise bootstrap --from <リポジトリ>` | デフォルトでは`$MISE_DATA_DIR/bootstrap-repo`の作業ツリーを再利用する。その中でセットアップを実行し、個人のグローバル設定は置き換えない |

では、`--config-dir`を付けずに[チームの設定を`--from`で取り込む](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/from-repository.md#L64-L78)とき、個人の設定と同じ環境変数を指定していたら、どちらの値を使うのでしょうか。

個人の`config.toml`の`[env]`に`EDITOR = "nano"`、チームの`mise.toml`には`EDITOR = "vim"`と書いて試しました。
mise 2026.11.16で`mise bootstrap --from`を実行すると、チームの`bootstrap`タスクでは`EDITOR`の値が`vim`になりました。
同じタスクから、個人の設定にしかない変数とチームの設定にしかない変数も参照できました。

セットアップ後、チームのリポジトリの外でmiseが読み込む`EDITOR`の値は、個人の設定どおり`nano`でした。

古い導入例に出てくる`mise bootstrap --from-git`は[2026.10.0で廃止になりました](https://github.com/jdx/mise/releases/tag/v2026.10.0)。
その手順を今のコマンドで試すなら、名前の似た`--from`ではなく`--adopt`を使います。

グローバル設定を`--adopt`で取り込むときは、まだ存在しないパスか、空のディレクトリをclone先に指定します。
すでにGitの作業ツリーがある場合でも、originが同じなら、そのまま使えます。

### dotfilesリポジトリから設定を取り込む

まずは、先ほど用意したdotfilesリポジトリを`--from`で取り込みます。
`--from-dir`でclone先を決め、リポジトリ内のどのディレクトリをmiseのグローバル設定にするかを[`--config-dir`](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/from-repository.md#L179-L225)で指定します。

新しいMacや検証用のVMでセットアップする場合は、そのまま次の「Gitリポジトリを手元に用意する手順」に進んでください。
すでにリポジトリがあれば、`DOTFILES_REPO`にそのURLか手元のリポジトリの絶対パスを指定します。

普段使っているMacでは、次の手順で検証用のシェルを起動し、この記事の例で設定ファイルの配置だけを試します。

:::message alert
検証用のシェルでも、`~`は普段使っているホームディレクトリを指します。
`--only dotfiles`で絞り込めるのはセットアップの処理で、ファイルの配置先ではありません。

既存のリポジトリを使う場合は、先に`[dotfiles]`の各項目を確認してください。
`variants`の条件やシンボリックリンクの参照先も含め、すべての配置先が検証用の一時ディレクトリ内に収まるかを確認します。
`~/.zshenv`など一時ディレクトリの外に書き込む設定がある場合や、配置先を判断できない場合は、検証用のVMを使ってください。

:::

非公開リポジトリを使う場合は、普段のシェルで先にcloneし、設定やhookの内容を確認しておきます。
たとえば、HTTPSでの認証にGitの個人設定で指定した認証ヘルパーを使っていても、検証用のシェルではその設定を読み込みません。
Gitが端末でユーザー名やパスワードを尋ねる機能も無効にしています。

:::details macOSで検証環境を用意する手順（bash・zsh共通）

設定ファイルの配置だけなら、miseとGitがあれば試せます。
後でJSONの出力を絞り込むときに使うjqは、ここではまだ必要ありません。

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
GitHub Desktop配布のGit 2.56.1を使うと、`git init`やcloneの際にテンプレートが見つからないという警告が出ました。
今回の検証では、bashとzshのどちらでもリポジトリを作成し、cloneできました。

新しく起動したシェルで、検証用の一時ディレクトリと、miseが読み込んでいる設定を確認します。

```shell
echo "$LAB"
mise config ls
```

bashで実行したときの出力です。

```text
/private/tmp/mise-local-dev.uEHxFCS8
```

表示されたのは`echo "$LAB"`の出力だけで、末尾の8文字は起動するたびに変わります。
この時点ではまだ設定ファイルを用意していないので、bashとzshのどちらでも`mise config ls`の出力はありませんでした。
`$LAB`が空だったり、普段使っている設定ファイルが表示されたりした場合は、ここで`exit`を実行して元のシェルに戻ってください。

`/opt/homebrew`や`/Applications`、Finderの設定、ログインシェルも普段のMacと共通です。

:::

事前にcloneした場合は、検証用のシェルを起動してから、`DOTFILES_REPO`にそのディレクトリの絶対パスを指定します。
たとえば、clone先が`/path/to/dotfiles`なら、次のように指定します。

```bash
DOTFILES_REPO=/path/to/dotfiles
```

これからリポジトリを作る場合は、配置を試すシェルで次の手順を実行します。

:::details Gitリポジトリを手元に用意する手順（bash・zsh共通）

`dotfiles`というディレクトリがまだない場所で、次のコマンドを実行します。

```bash
DOTFILES_REPO="$PWD/dotfiles"
git init -b main "$DOTFILES_REPO"
mkdir -p "$DOTFILES_REPO/.config/mise" "$DOTFILES_REPO/.config/ripgrep"
```

先ほどの例に合わせて、`dotfiles`の中に次の3つのファイルを用意します。

- `.config/mise/config.toml`：先ほどの`[tools]`と`[bootstrap.packages]`の例に、`[env]`と`[dotfiles.ripgrep]`の例を続けて書きます。
- `.config/ripgrep/config`：`--smart-case`を1行だけ書きます。
- `.zshrc`：配置先を指定しなかったファイルの扱いを確認するため、空のファイルを作ります。

miseはこのリポジトリをcloneするので、用意したファイルをコミットしておきます。
ここではGitのユーザー名とメールアドレスを今回のコミットにだけ指定します。

```shell
git -C "$DOTFILES_REPO" add .zshrc .config/mise/config.toml .config/ripgrep/config
git -C "$DOTFILES_REPO" -c user.name=Example -c user.email=reader@example.invalid commit -m "Set up dotfiles"
```

同じシェルで次の手順に進めば、`DOTFILES_REPO`には今作ったリポジトリのパスが入っています。

:::

次に、miseがどこにシンボリックリンクを作るか確認しておきます。
`--config-dir .config/mise`で指定するのはリポジトリ内のディレクトリで、Mac側に作るリンクの場所ではありません。

```bash
config_dir="${XDG_CONFIG_HOME:-$HOME/.config}"
mise_dir="${MISE_CONFIG_DIR:-$config_dir/mise}"
printf '%s\n' "$mise_dir" "$config_dir/ripgrep/config"
```

1行目がmiseのグローバル設定、2行目がripgrepの設定ファイルの配置先です。
VMで`MISE_CONFIG_DIR`と`XDG_CONFIG_HOME`を指定した場合と指定しなかった場合を組み合わせ、bashとzshでリンクの場所を確認しました。

| 指定した環境変数 | miseのグローバル設定 | ripgrepの設定ファイル |
| --- | --- | --- |
| なし | `~/.config/mise` | `~/.config/ripgrep/config` |
| `XDG_CONFIG_HOME`のみ | `$XDG_CONFIG_HOME/mise` | `$XDG_CONFIG_HOME/ripgrep/config` |
| `MISE_CONFIG_DIR`のみ | `$MISE_CONFIG_DIR` | `~/.config/ripgrep/config` |
| 両方 | `$MISE_CONFIG_DIR` | `$XDG_CONFIG_HOME/ripgrep/config` |

`MISE_CONFIG_DIR`を変えても、ripgrepのリンクの場所は変わりません。
また、`$MISE_CONFIG_DIR`にすでに`config.toml`がある状態でも試しました。
miseはリポジトリをcloneした後、既存の設定を上書きせずに終了コード1で止まりました。

パッケージはインストール前に内容を確認したいので、`--only dotfiles`で設定ファイルだけを配置します。
以下は、miseの設定ディレクトリが存在しないか空で、ripgrepの設定ファイルの配置先にもファイルやリンクがない場合の例です。

**新しいMacやVM**では、まだ存在しない`~/.dotfiles`をclone先に指定します。

```bash
mise bootstrap --from "$DOTFILES_REPO" --from-dir ~/.dotfiles --config-dir .config/mise --only dotfiles
```

**`start_lab`で起動したシェル**では、clone先を`$LAB/.dotfiles`に変更します。
実行する前に、先ほど表示した2つのパスがどちらも`$LAB`の下にあることを確認してください。

VMのbashとzshで試すと、miseとripgrepのリンクはどちらも`$LAB`の下にできました。
ところが、ホーム直下にファイルをコピーする設定を1件追加すると、同じコマンドでVMのホームにもファイルができました。
`--from-dir`で指定できるのはリポジトリのclone先です。
個々のファイルをどこに置くかは、`[dotfiles]`の設定で決まります。

```bash
mise bootstrap --from "$DOTFILES_REPO" --from-dir "$LAB/.dotfiles" --config-dir .config/mise --only dotfiles
```

どちらの場合も、次のコマンドで配置した設定を確認できます。

```bash
mise config get --global tools.ripgrep
cat "$config_dir/ripgrep/config"
```

```text
16.0.0
--smart-case
```

`$mise_dir`からclone先の`.config/mise`にリンクができ、miseは`config.toml`からripgrepのバージョン（`16.0.0`）を読み込みました。
2行目には、リンク先のファイルに書いた`--smart-case`が表示されました。

一方、同じリポジトリにある`.zshrc`は`[dotfiles]`に書いていないため、miseはホームディレクトリに配置しませんでした。

bashとzshのどちらでも、事前にcloneしたリポジトリのパスを指定して試しました。
jqが`PATH`にない状態でも、同じリンクができ、`16.0.0`と`--smart-case`を確認できました。

:::message alert
`start_lab`で配置だけを試す場合は、ここで`exit`を実行して終了してください。
`/opt/homebrew`や`/Applications`は一時ディレクトリに切り替わりません。
また、`exit`で元のシェルに戻ると、miseは検証用の設定を読み込まなくなります。

試しに、元のシェルと検証用のシェルに別々の設定を用意して、`mise config get --global bootstrap.packages`を実行しました。
検証用のシェルではOpenSSLとFirefoxが表示されましたが、`exit`後は元の設定に書いたjqだけが表示されました。

:::

### Homebrewを入れずにパッケージをインストールする

ここからは、先ほどのdotfilesリポジトリを取り込んだ新しいMacかVMで作業します。
次のコマンドで、miseがインストールするパッケージを確認します。

```shell
mise config get --global bootstrap.packages
```

VMではホームディレクトリから実行しても、`brew:openssl@3`と`brew-cask:firefox`の定義を確認できました。
想定と違う場合は、インストールする前に`mise config ls`で設定の読み込み先を確認してください。

続いて、インストール状況と、`apply`で何が変わるかを確認します。

```shell
mise bootstrap packages status
mise bootstrap packages apply --dry-run
```

VMで`status`を実行すると、OpenSSLとFirefoxはどちらも`missing`と表示されました。
`apply --dry-run`の出力からは、miseが`/opt/homebrew`を作成し、OpenSSLの依存パッケージの`ca-certificates`もインストールすることが分かりました。
Firefoxのインストール先もこの時点で確認できます。
ただし、`--dry-run`で確認できるのは実行予定の操作です。
インストールから普段使うツールの動作まで確認したい場合は、HomebrewのないVMなどで実際に試してください。

:::message alert
普段使っているMacにはすでにFirefoxが入っていますが、`status`を実行すると`missing`と表示されました。
`brew-cask:`の場合、[miseはcaskのインストール記録を調べます](https://github.com/jdx/mise/blob/v2026.11.16/crates/mise-system-packages/src/brew/cask/state.rs#L581-L666)。
miseとHomebrewのどちらにも記録がなければ、`/Applications/Firefox.app`があっても`missing`です。
上の設定のまま`apply`を実行すると、miseは警告を出して、すでにあるFirefoxを置き換えます。
手動で入れたアプリケーションがあるMacでは、先に設定やデータをバックアップしてください。
本体を置き換えると、[画面収録などの権限をmacOSで設定し直す場合があります](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew-cask.md#L155-L162)。
:::

手動で入れたFirefoxを置き換えずにmiseで管理したい場合は、caskに`adopt = true`を指定します[^existing-cask]。
`apply`の実行前に、Firefoxの行を`"brew-cask:firefox" = { os = "macos", adopt = true }`に書き換えてください。
この`adopt`は、mise専用のリポジトリを取り込む`--adopt`とは別の設定です。
アプリケーションごとの違いについては、後述の「手動で入れたアプリケーションを引き継ぐ」で紹介します。

今回のVMにはFirefoxが入っていないので、`adopt`は指定しませんでした。

`/opt/homebrew`は事前に作っておく必要はありません。
miseが[`sudo`を使ってディレクトリを作成し、所有者を変更します](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew.md#L42-L46)。
`mise bootstrap packages apply`自体には`sudo`を付けず、普段使うユーザーで実行します。

まず`apply`を実行します。

```shell
mise bootstrap packages apply
```

対話形式で実行すると、パッケージごとにインストールするかどうかを聞かれます。
今回の検証では、次の順に操作しました。

1. `brew: install openssl@3?`と表示されたら、`y`を入力します。
2. `sudo`の認証が必要な場合は、ここで`Password:`と表示されるので、Macのログインパスワードを入力します。
3. `brew-cask: install firefox?`と表示されたら、`y`を入力します。

```shell
mise bootstrap packages status
```

インストール後に`status`を実行すると、どちらも`installed`に変わりました。

```text
brew       openssl@3  3.5.9  installed
brew-cask  firefox    161.0  installed (auto-updates)
```

このVMで`/usr/bin/openssl version`を実行した結果は、インストールの前後とも`LibreSSL 3.3.6`でした。
そこで、miseがインストールしたOpenSSLとFirefoxのパスを指定して、バージョンを確認しました。

```shell
/opt/homebrew/opt/openssl@3/bin/openssl version
/Applications/Firefox.app/Contents/MacOS/firefox --version
```

```text
OpenSSL 3.5.9 29 Sep 2026 (Library: OpenSSL 3.5.9 29 Sep 2026)
Mozilla Firefox 161.0
```

初回の検証ではzshで1回だけインストールしました。
その後、bashとzshで上のコマンドを実行したところ、どちらのシェルでも同じバージョンが表示されました。
このOpenSSLでSHA-256も計算できました。
インストール後に`/opt/homebrew`を確認すると、ディレクトリはできていましたが、`/opt/homebrew/bin/brew`はありませんでした。
`command -v brew`の出力も空のままでした。
Homebrew本体を入れずに、dotfilesリポジトリの設定からOpenSSLとFirefoxをインストールできました。

### どのタイミングでパスワードを求められるのか

Homebrewが入っていない別のVMで、`sudo`の実行にパスワードが必要な状態にして試しました。
`apply --dry-run`では、`sudo mkdir`と`sudo chown`が実行予定に表示されただけで、`/opt/homebrew`はできませんでした。

zshで`apply`を実行し、OpenSSLのインストールに同意すると、`/opt/homebrew`を作る直前に`Password:`と表示されました。
パスワードを入力すると、miseは`/opt/homebrew`の所有者を実行ユーザーに変更し、OpenSSL 3.5.10とFirefox 161.0.1をインストールしました。
その後、`sudo -k`で直前の認証を無効にして、もう一度`apply`を実行しました。
今度はどちらもインストール済みで、パスワードを入力する必要はありませんでした。

### `[tools]`と`brew:`でインストールしたコマンドの実行方法

たとえば、`[tools]`に書いたripgrepを`rg`で実行する方法には、[shimsと`mise activate`](https://github.com/jdx/mise/blob/v2026.11.16/docs/dev-tools/shims.md#L5-L20)があります。

- shimsを使うと、`rg`という名前の小さな実行ファイル（shim）が、今いるディレクトリの設定に合ったripgrepを呼び出します。
- [`mise activate`の出力をシェルで読み込む](https://github.com/jdx/mise/blob/v2026.11.16/docs/cli/activate.md#L12-L18)と、ディレクトリを移動するたびに、そのシェルの`PATH`や環境変数が切り替わります。

一方、miseは`brew:`で入れたコマンドにはshimsを作りません。
`/opt/homebrew/bin`にリンクを作るformulaなら、このディレクトリを`PATH`に加えるとコマンド名だけで実行できます。
今回の[`openssl@3`は`/opt/homebrew/bin`にリンクを作らない](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew.md#L172-L176)ので、上の例では実行ファイルを直接指定しました。

:::details OpenSSLを使うCプログラムのビルド例（Homebrew本体なし）

ビルドスクリプトで`brew --prefix openssl@3`を実行し、ヘッダファイルやライブラリの場所を調べている場合はどうでしょうか。
Homebrew本体がないので、OpenSSLをインストールできても`brew --prefix`は使えません。

mise 2026.11.16では、代わりに[`mise bootstrap packages where`](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew.md#L179-L196)を使えます。

```shell
mise bootstrap packages where brew:openssl@3
```

```text
/opt/homebrew/opt/openssl@3
```

このパスを指定して、実際にOpenSSLを使うプログラムをビルドしてみました。

追加検証には、Homebrewを入れずにmiseでOpenSSL 3.5.10をインストールしたVMを使いました。
このVMにはAppleの開発ツールも入っていないため、[Zig 0.15.2](https://ziglang.org/download/)に付属するCコンパイラを使いました。

次の内容を`version.c`に保存します。

```c
#include <openssl/crypto.h>
#include <stdio.h>

int main(void) {
    puts(OpenSSL_version(OPENSSL_VERSION));
    return 0;
}
```

今回は`version.c`と同じディレクトリに`zig`というディレクトリを作り、そこにZigを展開しました。
bashでOpenSSLのインストール先を調べ、`-I`でヘッダファイル、`-L`でライブラリを探す場所を指定します。

```bash
if openssl_dir=$(mise bootstrap packages where brew:openssl@3); then
    zig/zig cc -I"$openssl_dir/include" version.c -L"$openssl_dir/lib" -lcrypto -o version && ./version
fi
```

```text
OpenSSL 3.5.10 1 Dec 2026
```

`DYLD_PRINT_LIBRARIES=1 ./version`で、実行時にどのライブラリを読み込むかも確認しました。
一覧の中に、miseで入れた`/opt/homebrew/Cellar/openssl@3/3.5.10/lib/libcrypto.3.dylib`がありました。

:::

`[tools]`に書いたripgrepとjqは、dotfilesの配置後に`mise bootstrap --only tools`でインストールできます。
この手順は普段使っているMacのmise 2026.11.16で試しました。
Homebrewはアンインストールせず、`brew`があるディレクトリを`PATH`から外しました。
miseの設定、ツール、キャッシュ、状態の保存先には一時ディレクトリを指定しました。
シェルの起動ファイルを変更せずに、miseで用意したjqを実行するには`mise exec -- jq --version`を使います。
[`--`はmiseに渡す引数と、実行するコマンドの区切り](https://github.com/jdx/mise/blob/v2026.11.16/docs/cli/exec.md#L8-L35)です。
この例では、`--`の後ろにある`jq`が`--version`を受け取ります。
bashとzshのどちらでも`jq-1.8.2`と表示されました。

:::details Mac App Storeや配布元からのインストール（masとmacos-app）

Mac App Storeから入れたいソフトウェアがあれば、[数値IDを指定する`mas:`](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/mas.md)も使えます。
通常、`mise bootstrap`は`tools`よりも先に`packages`を処理します。
そのため、Mac App Store用のCLIである`mas`自体を`[tools]`で管理する場合は、初回だけ`mise bootstrap --only tools`で先に`mas`をインストールしてください。
App Storeへのサインインや有料ソフトウェアの購入は別途必要です。
Homebrewにcaskがないアプリケーションは、[`macos-app:`](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/macos-app.md#L53-L74)で配布元を直接指定して入れることもできます。
その場合はバージョン、ダウンロードURL、SHA-256のチェックサム、アーカイブ内のアプリケーション名（`Example.app`など）を指定します。

:::

### mise専用のリポジトリから設定ファイルをコピーする

ここまでは、リポジトリ内のファイルにリンクを張りました。
今度はmise専用のリポジトリを用意して、設定ファイルをコピーしてみます。
コピーする前に差分を確認したいので、ツールのインストールとファイルの配置を分けて実行します。

ここからは、先ほどのdotfilesリポジトリを使った手順とは別の例です。
「dotfilesリポジトリから設定を取り込む」で紹介した`start_lab`を使い、新しく検証用のシェルを起動してください。

インストールするツールのバージョンと設定ファイルのコピー先を`config.toml`に書き、コピー元のファイルを`files/`に置きます。

```text
origin/
├── config.toml
└── files/
    └── ripgreprc
```

この例では[mise 2026.11.14](https://github.com/jdx/mise/releases/tag/v2026.11.14)を使いました。
macOS 27.2.1（arm64）付属のbash 3.2.57（`/bin/bash`）とzsh 5.9（`/bin/zsh`）で、同じ手順を試しています。

ここからはJSONの出力を絞り込むためにjqも使います。
`jq --version`でバージョンが表示されることを確認してから進めてください。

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

[bootstrap.mise_shell_activate]
bash = true
zsh = true

[bootstrap.settings.macos.finder]
show_pathbar = true
```

mise 2026.11.14のregistryでは、`ripgrep`の最初の候補は`aqua:BurntSushi/ripgrep`でした。

`[dotfiles.ripgrep]`では、`source`にコピー元、`target`に配置先を指定します[^managed]。
`source`には`config.toml`があるディレクトリから見た相対パスを書きます。
miseは`target`の`{{ xdg_config_home }}`を環境変数`XDG_CONFIG_HOME`で指定したパスに置き換えます。
macOSでこの環境変数を設定していなければ、miseは`~/.config`を使います。

ファイルをコピーしても、ripgrepがその場所を自動で探すわけではありません。
`rg`がコピー先のファイルを読むよう、`[env]`で環境変数`RIPGREP_CONFIG_PATH`にそのパスを指定します[^rg]。
まず、`files/ripgreprc`に`--smart-case`だけを書いてコミットします。
小文字の`mise`で検索したときに、大文字で始まる`Mise`も見つかれば、この設定が効いていると分かります。

```shell
printf '%s\n' '--smart-case' > "$LAB/origin/files/ripgreprc"
git -C "$LAB/origin" init -b main
git -C "$LAB/origin" add config.toml files/ripgreprc
git -C "$LAB/origin" -c user.name=Example -c user.email=reader@example.invalid commit -m "Set up ripgrep"
```

検証用のシェルで、新しいMacのセットアップを試します。
通常は`--adopt`に自分の設定リポジトリのURLを指定しますが、今回は手元に用意したリポジトリの絶対パスを指定します。

```shell
cd "$LAB/new/check"
mise bootstrap --adopt "$LAB/origin" --only tools --dry-run
```

bashで実行したときの出力です。

```text
Would run: git clone /private/tmp/mise-local-dev.LplI2fIC/origin /private/tmp/mise-local-dev.LplI2fIC/new/config/mise
```

初回はまだ設定リポジトリをcloneしていないので、miseはツールのインストール予定までは表示できません。
bashとzshのどちらでも、`Would run: git clone`の後に、clone元の`$LAB/origin`とclone先の`$LAB/new/config/mise`が順に表示されました。
どちらのパスも、先ほど`echo "$LAB"`で確認した一時ディレクトリの下にあることを確認してください。
この時点では、まだclone先のディレクトリはできていません。

続いて、`--dry-run`を外して設定リポジトリを取り込み、ripgrepをインストールします。
`--only tools`ではdotfilesを配置しません。

初回のインストールについては、`rg`が入っていない検証用のVM（macOS 26.6.2、arm64）でも試しました。
VMにはmise 2026.11.14を用意し、bashとzshでそれぞれ空のインストール先とキャッシュを使いました。

```shell
mise bootstrap --adopt "$LAB/origin" --only tools
mise exec -- rg --version | head -n 1
```

```text
ripgrep 16.0.0 (rev 669cb4c755)
```

bashとzshのどちらでも、miseは`[tools]`に書いたripgrep 16.0.0をインストールしました。

### `mise dotfiles`で差分を確認して配置する

`start_lab`で起動したシェルでは、`XDG_CONFIG_HOME`が検証用のディレクトリを指しています。
一方、`XDG_CONFIG_HOME`が未設定のbashとzshで`"$XDG_CONFIG_HOME/ripgrep/config"`を展開すると、どちらも`/ripgrep/config`になりました。
miseの配置先とそろえるため、次の例では`XDG_CONFIG_HOME`が未設定か空なら`$HOME/.config`を使います。

`mise dotfiles status`で配置の状態を、`mise dotfiles diff`でこれから書き込む内容を確認します。
検証環境には設定ファイルが1つしかないので、`status`の出力からその状態だけを抜き出します。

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

`status`に`missing`と表示されました。
コピー先にはまだ設定ファイルがありません。
`diff`の出力で`--smart-case`の1行だけが加わることを確認したら、`mise dotfiles apply`にコピー先を指定します。

普段のシェルで`apply`を実行すると、今使っている設定ファイルを上書きする可能性があります。
次のコマンドは`start_lab`で起動した検証用のシェルで実行してください。

```shell
mise dotfiles apply "$config_dir/ripgrep/config"
mise dotfiles status --json | jq -r '.files[].state'
cat "$config_dir/ripgrep/config"
```

配置後に`status`を確認すると、`missing`から`applied`に変わりました。
コピー先のファイルを`cat`で表示すると、`--smart-case`の1行が入っていました。

VMのbashとzshで、`XDG_CONFIG_HOME`の設定によってコピー先がどう変わるかも確認しました。
どちらのシェルでも、miseは次の場所にファイルをコピーしました。

- `XDG_CONFIG_HOME`を設定した場合：`$XDG_CONFIG_HOME/ripgrep/config`
- 設定しなかった場合：`~/.config/ripgrep/config`

今回はファイルを置く前に差分を見るため、ツールの導入とdotfilesの配置を分けました。
同じ設定をまとめて適用するなら、初回の`mise bootstrap --adopt`に`--only dotfiles,tools`を指定できます。

### 配置した設定ファイルをCLIが読み込むか確認する

実際に`rg`を実行して、`--smart-case`が効いているか試してみます。
今のシェルの起動ファイルは変えていないので、`mise exec`から`rg`を呼びます。
3行のテキストファイル`tools.txt`を用意し、`mise`を含む行を検索して、結果を`matches.txt`に保存します。

```shell
printf '%s\n' git Mise mise > tools.txt
mise exec -- rg mise tools.txt > matches.txt
cat matches.txt
```

```text
Mise
mise
```

コマンドに`--smart-case`を書かなくても、小文字の`mise`で検索すると`Mise`の行も見つかりました。

試しに区切りの`--`を省いて`mise exec rg mise tools.txt`を実行すると、miseは実行するコマンドが指定されていないと判断し、終了コード2で止まりました。
末尾の`> matches.txt`は、検索結果をファイルに保存するためのシェルのリダイレクトです。

プロジェクトで共有したいツールのバージョンは、これまでどおりプロジェクト側の`mise.toml`に書けます。
個人の検索設定をチームのリポジトリに入れる必要はありません。

## シェルやFinderの設定もmiseで管理する

先ほどの`config.toml`には、シェルの起動時にmiseを有効にする設定と、Finderにパスバーを表示する設定も書きました。
検証用のシェルでも、起動ファイルとFinderの設定は普段使っているMacと共通です。
そこで、手元では`--dry-run`で変更内容を確認し、実際の適用にはVMを使いました。

### bashとzshの起動ファイルに何を追記するか

`mise bootstrap plan`はOSパッケージやGitリポジトリなどを対象にしています。
dotfilesや開発ツール、シェルの起動設定、Finderの設定は件数に含めません[^plan]。

そのため、今回の設定で`plan`を実行すると、結果は`0`件でした。
一方、`--dry-run`を付けて実行すると、miseが編集する起動ファイルと、Finderの設定を変更するコマンドが表示されました。

```shell
mise bootstrap plan --json | jq '.resources | length'
mise bootstrap --only mise-shell-activate,macos-defaults --dry-run 2>&1 | sed -n '/^edit /p; /^defaults write /p'
```

```text
0
edit ~/.bash_profile (block:activate)
edit ~/.bashrc (block:activate)
edit ~/.zprofile (block:activate)
edit ~/.zshrc (block:activate)
defaults write com.apple.finder ShowPathbar -bool true
```

起動ファイルの違いを見るために、この例では`bash = true`と`zsh = true`を両方指定しました。
自分のMacに設定するなら、使うシェルだけを指定できます。
miseは`~/.bash_profile`と`~/.zprofile`に、shimsを`PATH`に加える設定を書き込みます。
一方、`~/.bashrc`と`~/.zshrc`には、シェルの環境変数も切り替えるために`mise activate`の設定を書き込みます[^shell]。

実際に起動ファイルがどう変わるか、VMのmise 2026.11.14で試しました。
次のコマンドは`start_lab`で起動したシェルでも普段のMacの設定を変更するので、VM内で実行します。

```shell
mise bootstrap --only mise-shell-activate,macos-defaults
```

4つの起動ファイルにそれぞれ設定が加わり、もう一度実行してもファイルの内容は変わりませんでした。
bashとzshをそれぞれ対話シェルとして新しく起動し、`mise doctor --json`を実行しました。
どちらも`activated`は`true`でした。

ただし、ログインシェルとして起動したbashは、`~/.bashrc`を自動では読み込みません。
`~/.bash_profile`から`~/.bashrc`を読み込むようにしていなければ、shimsだけが有効になります。

:::details fishを使っている場合（自分の環境）

自分は普段fishを使っているので、fish 3.7.1でも`[bootstrap.mise_shell_activate]`に`fish = "auto"`を指定して試しました。
`--dry-run`を実行すると、編集予定のファイルとして`~/.config/fish/config.fish`が表示されました。
この設定では対話シェルならmiseをactivateし、それ以外ではshimsを使います[^shell]。

:::

### `.zshrc`をdotfilesで管理している場合

ここまでに紹介した`copy`と`symlink`は、どちらもリポジトリにあるファイルを手元に配置する方法です。
一方、`mode = "track"`を指定すると、今使っているファイルをそのままの場所で編集し、変更履歴を残せます。
履歴の保存方法は後編で紹介します。

では、`.zshrc`を`[dotfiles]`に登録していると、miseは起動設定をどこに追記するのでしょうか。

VMのmise 2026.11.14で`zsh = true`を指定し、`mise bootstrap --only dotfiles,mise-shell-activate`を実行しました。
`.zshrc`の管理方法を変えて、`eval "$(mise activate zsh)"`を追記するかどうかを比べました。

| `.zshrc`の管理方法 | 実行後の`~/.zshrc` |
| --- | --- |
| `mode = "copy"` | コピー元と同じ内容で、追記はなかった |
| `mode = "symlink"` | リンク先のファイルに追記はなかった |
| `mode = "track"` | 手元のファイルに起動設定が1回だけ加わった |

`symlink`の場合は、VMのbashで同じコマンドをもう一度実行してもリンク先のファイルのSHA-256は変わりませんでした。
`[dotfiles]`に登録していない`~/.zprofile`には、shimsを使うための設定が入りました。

`.zshrc`全体を[dotfilesで配置する場合](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/shell.md#L150-L177)は、必要な起動設定もリポジトリ側の`.zshrc`に書いておきます。

### shimsだけでもCLIは設定ファイルを読み込むか

先ほどの例では、`[env]`で設定ファイルのパスを環境変数`RIPGREP_CONFIG_PATH`に指定しました。
では、シェルで`mise activate`を有効にせず、shimsだけを使った場合でも、`rg`はその設定ファイルを読み込めるのでしょうか。

普段の起動ファイルを読み込まないbashとzshで、`mise activate`に`--shims`を付けた場合と付けない場合を比べました。
どちらのシェルでも、`mise link`でmise 2026.11.14にripgrep 16.0.0を登録し、設定ファイルには`--smart-case`だけを書きました。

自分のシェルでは、`mise doctor`で有効な設定を、`command -v rg`で実際に呼び出すコマンドの場所を確認できます。

```shell
mise doctor --json | jq -c '{activated,shims_on_path}'
command -v rg
printenv RIPGREP_CONFIG_PATH
rg mise tools.txt | paste -sd, -
```

[`mise doctor`](https://github.com/jdx/mise/blob/v2026.11.14/docs/cli/doctor.md)の`activated`が`true`なら、シェルで`mise activate`が有効です。
shimsのディレクトリが`PATH`にあれば、`shims_on_path`が`true`になります。
最後の`paste`で検索結果をカンマ区切りの1行にまとめました。
bashとzshで結果は同じでした。

| 確認したこと | shimsだけを使う場合 | `mise activate`を使う場合 |
| --- | --- | --- |
| `activated` / `shims_on_path` | `false` / `true` | `true` / `false` |
| `command -v rg`が指すもの | `shims/rg` | インストール先の`bin/rg` |
| `printenv RIPGREP_CONFIG_PATH` | 出力なし | 設定ファイルのパス |
| `rg`の検索結果 | `Mise,mise` | `Mise,mise` |

shimsだけを使った場合、`printenv`で`RIPGREP_CONFIG_PATH`を確認しても何も表示されませんでした。
それでも、[shimが`rg`の起動時に環境変数を渡す](https://github.com/jdx/mise/blob/v2026.11.14/docs/dev-tools/shims.md#L227-L245)ので、`rg`は設定ファイルを読み込めました。
一方、`mise activate`を使うと、シェルからも設定ファイルのパスを参照できます。

### Finderの設定をリポジトリで管理する

先ほどの`--dry-run`の出力にあった`defaults write`は、Finderのウィンドウにパスバーを表示するコマンドです。
mise 2026.11.8からは、`[bootstrap.settings.macos.finder]`に`show_pathbar = true`と書きます[^finder]。
mise 2026.11.7以前はこの書き方に対応していないので、複数のMacで設定を共有する場合は、各Macでmiseのバージョンを確認してください。

VMではあらかじめ`ShowPathbar`を`false`にしてから、シェルの起動設定と一緒にFinderの設定を適用しました。
次のコマンドで適用前後の設定値を確認しました。

```shell
defaults read com.apple.finder ShowPathbar
```

適用前は`0`、適用後は`1`でした。
再度適用すると、miseは`1 value(s) already set`と表示し、Finderを再起動した後も値は`1`のままでした。
今回は設定値の変更までを確認し、Finderの画面上での表示は確認していません。

### ログインシェルやログイン時に起動する処理を設定する

`mise bootstrap`では、ツールのインストールやdotfilesの配置のほかに、ログインシェルの変更やログイン時に起動する処理の登録もできます。
ここまでに紹介した項目も含めて、用途ごとに`config.toml`の記述先と、Macの何が変わるかをまとめました。

| 管理するもの | `config.toml`の記述先 | 設定を適用した結果と注意点 |
| --- | --- | --- |
| 個人で使うCLIやランタイム | グローバル設定の`[tools]` | 普段使うバージョンを指定できる。プロジェクトごとにバージョンを変える場合は、そのプロジェクトの`mise.toml`に書く |
| OSパッケージやデスクトップアプリケーション | [`[bootstrap.packages]`](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/packages/index.md) | 対応するHomebrewのformulaやcaskは、miseが`brew`コマンドを呼ばずに直接インストールする。`[tools]`と違い、ディレクトリを移動しても使うバージョンは切り替わらない |
| 個人用の別のGitリポジトリ | [`[bootstrap.repos]`](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/repos.md) | dotfilesを適用する前に指定した場所へcloneする。そのリポジトリのファイルをコピー元にも使える |
| ログインシェル | [`[bootstrap.user]`](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/shell.md) | ユーザーのログインシェルを変える。起動したシェルでmiseを使えるようにする`[bootstrap.mise_shell_activate]`とは別 |
| ログイン時などに起動する処理 | [`[bootstrap.macos.launchd.agents]`](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/launchd.md) | ユーザーのLaunchAgentを配置して読み込む |

なお、Finderの設定は[mise本体が扱う](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/settings-plugins.md#L57-L59)ので、実験的な機能を有効にする必要はありません。
検証用のVMで`mise settings get experimental`を実行すると、`false`と表示されました。

一方、外部プラグインでアプリケーションを設定する[bootstrap settings plugins](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/settings-plugins.md#L6-L16)は実験的な機能です。
外部プラグインを使う場合は、`[settings]`に`experimental = true`と書くか、環境変数`MISE_EXPERIMENTAL`に`1`を指定します。

検証用のシェルを起動した場合は、ここで`exit`を実行して元のシェルに戻ります。

## すでにHomebrewやchezmoiを使っている場合

これまでの例では新しいMacを想定しましたが、すでに使っているMacのパッケージや設定ファイルをすべてmiseに移す必要はありません。

### 一部のパッケージのみをmiseに移す

HomebrewでインストールしたCLIのうち、ripgrepだけをmiseで管理し、jqは引き続きHomebrewで管理してみます。

`brew bundle --file`で別のBrewfileを指定しても、Homebrewのインストール先は変わりません。
そこで、普段使っているMacの一時ディレクトリに検証用のHomebrewと空のCellar（formulaのインストール先）を用意しました。
miseの設定とツールのインストール先も、普段とは別のディレクトリにしました。
Homebrewのバージョンは7.0.12-62-gb090520、miseは2026.11.14です。
手元で試す場合は、普段のHomebrewやmiseを変更しないよう、検証用のmacOS仮想マシンなどを使ってください。

まず、Brewfileにripgrepとjqの両方を書き、`brew bundle install`でインストールしました。

```ruby:Brewfile
brew "ripgrep"
brew "jq"
```

```shell
brew bundle install --no-upgrade --file=./Brewfile
/usr/bin/which rg jq
```

この時点では、`rg`と`jq`はどちらも検証用Homebrewの`bin`にありました。
次に、Brewfileから`brew "ripgrep"`の1行だけを削り、`brew "jq"`はそのまま残しました。
代わりに、miseのグローバル設定（通常は`~/.config/mise/config.toml`）にripgrepのバージョンを指定します。

```toml
[tools]
ripgrep = "16.0.0"
```

```shell
brew bundle install --no-upgrade --file=./Brewfile
mise bootstrap --only tools
```

Brewfileに残った項目と、miseを通して起動するコマンドの場所を確認します。

```shell
brew bundle list --brews --file=./Brewfile
mise exec -- /usr/bin/which rg jq
```

`brew bundle list`の出力には`jq`だけが残っていました。
`mise exec`で`rg`と`jq`のパスを調べてみると、`rg`はmiseのインストール先を、`jq`は検証用Homebrewの`bin`を指していました。
出力中の`$LAB`は検証用の一時ディレクトリです。

```text
$LAB/xdg/data/mise/installs/ripgrep/16.0.0/ripgrep-16.0.0-aarch64-apple-darwin/rg
$LAB/brew/bin/jq
```

miseの`rg`で2行のJSONから`"rg"`を含む行を探し、その結果をHomebrewの`jq`に渡して`tool`の値を取り出してみます。

```shell
printf '%s\n' '{"tool":"rg"}' '{"tool":"jq"}' | mise exec -- rg '"rg"' | jq -r .tool
```

bashとzshのどちらでも、出力は`rg`の1行だけでした。

では、Homebrewで入れたripgrepはどうなったのでしょうか。
移行後に`brew list --versions ripgrep`を実行したところ、`ripgrep 16.0.0`と表示されました。
Brewfileから`brew "ripgrep"`を削除しても、Homebrewで入れたripgrepは残っています。
`mise exec`で`rg`を実行するときだけ、miseで入れたripgrepを使うようになりました。

今回のようにHomebrewとmiseを併用するなら、`mise bootstrap packages prune`を使わずに運用できます。
一部のパッケージを移すときにも、移した後でツールを更新するときにも、`prune`は必要ありません。

**miseは削除候補を選ぶときにBrewfileを参照しません。**

不要なパッケージを削除したいときは、まず`mise bootstrap packages prune --manager brew --dry-run`で削除候補を確認してください。
使い続けたいパッケージが削除候補に含まれていたら、削除は見送ってください。

実際に試したところ、Brewfileに残したjqとその依存先のonigurumaが削除候補に入りました。
`[tools]`にjqを指定しても結果は変わりませんでしたが、`[bootstrap.packages]`に`brew:jq`を指定すると、両方とも候補から外れました。
後編では、別のプロジェクトの`mise.toml`に`brew:jq`を書いた場合も含めて、miseが何をもとに削除候補を選ぶのかを紹介します。

Homebrewでインストールしたパッケージをmiseで管理したい場合、formulaとcaskでは移行の手順が異なります。

:::details Homebrewを使っているMacからの移行（formulaとcask）

元のMacで`mise bootstrap packages import --manager brew --dry-run`を実行すると、取り込み候補のformulaを確認できます。
`import`を実行すると、miseはHomebrewで明示的にインストールしたformulaをもとに`[bootstrap.packages]`の設定を作ります。
このとき、miseはBrewfileを参照しません。
ripgrepのように`[tools]`へ移すCLIを除き、Mac全体で引き続き使うものだけを`brew:`に残します。

miseの`import`ではcaskを取り込めません。
`brew-cask:`に書いたうえで、手動で入れたアプリケーションを引き継ぐための`adopt = true`を指定すると、Homebrewで入れたcaskもmiseで管理できるのでしょうか。

検証用のVMで、Homebrew 7.0.19を使ってKeePassXCをインストールしました。
次の設定で、VMのbashからmise 2026.11.16の`apply`と`upgrade`を順に実行しました。

```toml
[bootstrap.packages]
"brew-cask:keepassxc" = { adopt = true }
```

`mise bootstrap packages status --json`で確認すると、実行前後で`managed_by`は`homebrew`のままでした。
KeePassXCの実行ファイルのSHA-256も変わりませんでした。

さらに、設定からKeePassXCを外し、`mise bootstrap packages prune --manager brew-cask --dry-run`で削除候補を確認しました。
KeePassXCの行には`skipped: Homebrew owns this cask`と表示されました。

このように、`adopt = true`を指定しても、[Homebrewで入れたcask](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew-cask.md#L186-L197)の管理元は変わりません。
更新や削除には引き続きHomebrewを使います。
同じMacで更新や削除もmiseで行いたい場合は、必要なデータをバックアップしてから、対象のcaskをHomebrewで個別に削除します。
その後、`mise bootstrap packages apply brew-cask:firefox`のように、対象を指定してmiseで入れ直します。

一方、Homebrewとmiseは[同じ`/opt/homebrew`にformulaをインストールします](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew.md#L206-L216)。
検証用のVMで、Homebrewから入れたyqをmiseで更新してみました。
4.54.2と4.54.3の両方が残り、`/opt/homebrew/bin/yq`のリンク先は4.54.3に切り替わりました。
逆に、miseで入れたripgrepを`brew uninstall ripgrep`で削除すると、`rg`のリンクが消え、miseの`status`でも`missing`になりました。

また、`rg`と同名のリンクがすでにあると、miseはリンクを上書きせずにインストールを中断しました。
この時点で依存先のpcre2はインストール済みでした。
詳しい検証結果は後編の「Homebrewのパッケージを更新する」と「Homebrewとmiseを併用する場合の注意点」で紹介します。
移行の際に`/opt/homebrew`をディレクトリごと削除しないでください。

:::

### 手動で入れたアプリケーションを引き継ぐ

Homebrewを使わずに入れたアプリケーションをそのまま使いたい場合は、先ほどのFirefoxの例のように`adopt = true`を指定します。
ただし、miseが引き継げるかどうかは、caskの自動更新の設定によって変わります。

:::details Macに手動で入れたアプリケーションを引き継ぐ場合（adoptの有無による違い）

Homebrew 7.0.12を入れたVMで、mise 2026.11.16とbashを使って比較しました。

比較にはFirefoxと、パスワード管理アプリケーションのKeePassXCを使いました。
HomebrewのcaskでFirefoxには`auto_updates: true`の指定がありますが、KeePassXCにはありません。
それぞれの配布元から入手したFirefox 161.0とKeePassXC 2.7.12を`/Applications`にコピーし、この状態のVMを複製しました。
各VMでFirefoxの検証用プロファイルにブックマークを1件登録し、ホームページも変更しました。

最初はどちらのアプリケーションも`mise bootstrap packages status`で`missing`と表示されました。
そこで、一方のVMでは`adopt`を指定せず、もう一方ではそれぞれのcaskに`adopt = true`を指定しました。
各VMで`mise bootstrap packages apply`にcaskを1つずつ指定し、実行後に各アプリケーションの`Info.plist`でバージョンを確認しました。

| 手動で入れたアプリケーション | `adopt`の指定なし | `adopt = true` |
| --- | --- | --- |
| Firefox 161.0 | 警告が出て161.0.1に置き換わった | 161.0のままmiseで管理できた |
| KeePassXC 2.7.12 | 警告が出て2.8.0に置き換わった | 内容が一致せず、終了コード1で停止した。2.7.12が残った |

Firefoxのバージョンは異なりますが、`status`にはどちらも`161.0.1  installed (auto-updates)`と表示されました。
`status`の表示だけでは、miseがFirefox本体を置き換えたかどうかまでは分かりません。

一方、`adopt = true`を指定したVMでは、KeePassXCの`status`は`missing`のままで、実行ファイルのSHA-256も変わりませんでした。
自動更新しないアプリケーションを引き継ぐときは、miseが手元のアプリケーションとダウンロードしたものを比較します。
内容が違っていれば、miseは手元のアプリケーションを置き換えずに処理を中断します[^existing-cask]。

Firefoxは[ブックマークや設定を本体とは別のプロファイルに保存します](https://support.mozilla.org/ja/kb/profiles-where-firefox-stores-user-data)。
そこで、Firefox本体を置き換えた後も、先ほど登録したブックマークとホームページの設定が残っているか調べました。
両方のVMで`apply`の前と同じプロファイルを指定し、Firefoxをヘッドレスモードで再起動しました。
どちらのVMでも`places.sqlite`にブックマークが1件残っていて、`prefs.js`のホームページの設定も変わっていませんでした。
ほかの設定やアプリケーションのデータについては確認していません。

:::

### 自動更新するアプリケーションを新しく入れた場合と引き継いだ場合の違い

手動で入れたFirefox 161.0を引き継ぐと、miseの`status`には161.0.1と表示されました。
では、もう一度`apply`を実行したり、`upgrade`で更新したりすると、Firefox本体も161.0.1に変わるのでしょうか。

今度はHomebrewを入れていないVMにFirefox 161.0を手動で入れ、`adopt = true`を指定しました。
Firefoxを起動しないまま、mise 2026.11.16とbashで次の操作を順に試しました。
検証では確認を省くため、各コマンドに`--yes`を付けています。

| 実行したコマンド | miseの判定 | Firefox本体のバージョン |
| --- | --- | --- |
| `mise bootstrap packages apply brew-cask:firefox` | インストール済みとして登録 | 161.0 |
| 同じ`apply`をもう一度実行 | `already installed` | 161.0 |
| `mise bootstrap packages upgrade brew-cask:firefox` | `already up to date` | 161.0 |

どの操作の後も、`status`の表示は`161.0.1  installed (auto-updates)`のままでした。
一方、`Info.plist`を次のコマンドで確認すると、いずれも`161.0`と表示されました。

```shell
plutil -extract CFBundleShortVersionString raw /Applications/Firefox.app/Contents/Info.plist
```

Firefoxの実行ファイルのSHA-256も変わっていません。

なぜ、手元のFirefoxは161.0のままなのに、miseは更新不要と判定したのでしょうか。

`adopt = true`でFirefoxを引き継ぐとき、miseは本体を置き換えずに、[caskの定義にあるバージョンをインストール記録に書き込みます](https://github.com/jdx/mise/blob/v2026.11.16/crates/mise-system-packages/src/brew/cask/state.rs#L743-L749)。
今回のcaskは161.0.1だったので、引き継いだ直後から`status`には161.0.1と表示されました。

[mise 2026.11.16の実装](https://github.com/jdx/mise/blob/v2026.11.16/crates/mise-system-packages/src/brew/cask/mod.rs#L113-L152)を確認すると、`upgrade`では本体のバージョンを調べる前に、インストール記録とcaskのバージョンを比較していました。
今回はどちらも161.0.1だったため、miseはこの時点で`already up to date`と判定しました。

では、Firefox自身の自動更新が働くと、`status`の表示も変わるのでしょうか。

Homebrewを入れていない別のVMで、同じようにFirefox 161.0を引き継ぎました。
検証用のプロファイルで[Firefoxが更新を確認する間隔](https://firefox-source-docs.mozilla.org/toolkit/mozapps/update/docs/Concepts.html)（`app.update.interval`）を60秒に設定してから、Firefoxを起動しました。

Firefoxが161.0.1を自動でダウンロードし、再起動すると本体のバージョンも161.0.1に変わりました。
更新履歴には`succeeded`と記録され、実行ファイルのSHA-256も変わりました。

一方、更新の前後で`status`の表示は`161.0.1  installed (auto-updates)`のままでした。
miseのインストール記録（`.mise-cask.toml`）のSHA-256も変わっていません。
[自動更新するアプリケーションでは、miseが記録したバージョンと本体のバージョンは必ずしも一致しません](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew-cask.md#L139-L153)。
実際にどのバージョンを使っているか知りたいときは、アプリケーション側で確認してください。

では、`adopt = true`を使わず、新しいMacにmiseでFirefoxを入れた場合はどうでしょうか。

HomebrewとFirefoxが入っていないVMで、mise 2026.11.16とbashを使って試しました。
まず、`"brew-cask:firefox" = { os = "macos", version = "161.0" }`と指定しました。
`apply`は警告を出し、Firefoxをインストールしませんでした。
そこで`version`の指定を外して、もう一度`apply`を実行しました。

| 確認した項目 | 新しくインストールした場合 | 手動で入れた161.0を引き継いだ場合 |
| --- | --- | --- |
| 直後のFirefox本体 | 161.0.1 | 161.0 |
| `status`に表示されたバージョン | 161.0.1 | 161.0.1 |
| Firefoxを起動せずに`upgrade`を実行した後の本体 | 161.0.1 | 161.0 |

新しく入れたときも、`status`には`installed (auto-updates)`と表示されました。
続けて`apply`、`apply --update`、`upgrade`を順に実行しました。
実行ファイルとインストール記録のSHA-256は、どちらもインストール直後と同じでした。
その後、`version = "161.0"`を再度指定すると、`status`は`version mismatch`になりました。
`apply`と`upgrade`は警告を出して処理をスキップしました。

`version`を外し、先ほどと同じく更新の確認間隔を60秒にしたプロファイルでFirefoxを起動しました。
再起動後も本体は161.0.1のままで、このVMでは新しいバージョンへの自動更新までは確認できませんでした。

[自動更新するアプリケーションの扱い](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew-cask.md#L139-L153)は、`adopt`の有無ではなく、caskの`auto_updates`で決まります。
miseは、自動更新するアプリケーションを`apply`で入れ直しません。
`upgrade`では、インストール記録とcaskのバージョンが異なる場合に本体のバージョンを調べます。
Firefox本体がcaskより古く、Firefoxが起動していなければ、miseが本体を更新します。

:::details Firefoxのバージョン指定（2台のVMでの比較）

同じ設定を使えば、複数のMacでFirefox本体のバージョンもそろうのでしょうか。
Homebrew 7.0.19が入ったVMを2台用意し、それぞれ異なるバージョンのFirefoxを手動で入れました。
どちらのVMでもFirefoxを起動せずに、mise 2026.11.16で`adopt = true`を指定して引き継ぎました。
その後、bashで`mise bootstrap packages apply --update`と`mise bootstrap packages upgrade`を順に実行しました。

| 検証環境 | 引き継ぐ前のFirefox | 実行後の`status`の表示 | 実行後のFirefox（`Info.plist`） |
| --- | --- | --- | --- |
| VM A | 161.0 | 161.0.1 | 161.0 |
| VM B | 161.0.1 | 161.0.1 | 161.0.1 |

どちらのVMでも、引き継いだ直後と比べて`.mise-cask.toml`のSHA-256は変わりませんでした。
`apply --update`や`upgrade`を実行しても、VM Aのインストール記録は本体のバージョンに書き換わりませんでした。

では、両方のMacで使いたいバージョンを設定に書いたらどうでしょうか。

```toml
[bootstrap.packages]
"brew-cask:firefox" = { version = "161.0", adopt = true }
```

どちらのVMでも`status`には`version mismatch`と表示されました。
本体がすでに161.0のVM Aでも同じです。
`apply`と`upgrade`は警告を出して処理をスキップしました。
Firefox本体とインストール記録に変更はありませんでした。

[このバージョンのmiseでは、caskのバージョンを指定してインストールできません](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew-cask.md#L63-L67)。
新規インストールでも、手動で入れたFirefoxを引き継ぐ場合でも、この制約は同じです。
各Macで同じ設定を使っていても、本体のバージョンまでそろうとは限りません。
Firefoxの更新機能で更新した後は、各Macで本体のバージョンを確認してください。

:::

### 設定ファイルは引き続きchezmoiで管理する

ripgrep本体をmiseで管理するようになっても、設定ファイルの`~/.config/ripgrep/config`は引き続きchezmoiで管理できます。
自分はchezmoiを使っていないので、ここでは[公式のQuick start](https://www.chezmoi.io/quick-start/)に沿って、別のMacにも同じ設定ファイルを配置する手順を紹介します。

元のMacでは`chezmoi init`で初期化してから、`chezmoi add ~/.config/ripgrep/config`で今使っているファイルを登録します。
次に、`chezmoi cd`で管理元のGitリポジトリに移り、追加したファイルをコミットして自分のリモートリポジトリにpushします。
すでにこのファイルをchezmoiで管理し、リモートに保存しているなら、元のMacでの作業は不要です。

新しいMacではchezmoiをインストールしてから、自分のdotfilesリポジトリのURLを`chezmoi init`に渡します。
`chezmoi diff`でホームディレクトリに加わる変更を確認し、内容がよければ`chezmoi apply -v`で反映します。
mise側では、`[env]`の`RIPGREP_CONFIG_PATH`にchezmoiで配置したファイルのパスを指定します。
同じファイルをmiseとchezmoiの両方で書き換えないように、`[dotfiles]`には登録しません。

## まとめ

今回は、dotfilesリポジトリの`.config/mise/config.toml`に、Macにインストールするパッケージと設定ファイルの配置先をまとめてみました。
CLIのバージョンは`[tools]`、ライブラリやGUIアプリケーションは`[bootstrap.packages]`、設定ファイルの配置先は`[dotfiles]`に書きます。
新しいMacで`mise bootstrap`を実行するときに、`--config-dir`で`.config/mise`を指定すれば、同じリポジトリからツールと設定ファイルの両方を用意できます。

実際に、Homebrewを入れていない検証用のVMでも、この設定からOpenSSLとFirefoxをインストールし、どちらも起動できました。
Apple Silicon Macで必要なパッケージがmiseの対応範囲に収まれば、Homebrew本体を入れる手順も、別にBrewfileを管理する手間も省けます。
すでにHomebrewを使っている場合でも、今回のようにjqはHomebrewに残して、ripgrepだけをmiseに移せます。

設定ファイルの配置先もリポジトリに書いておけるので、Macを替えるたびに、どのファイルをどこにコピーするのか調べ直す必要はありません。

今回はripgrepの設定ファイルも一緒に配置したので、`rg`を実行するたびに`--smart-case`を付けなくても、同じ条件で検索できました。
後編の「miseでMacの開発環境を更新し、dotfilesの変更履歴を管理する」では、配置した後で検索オプションを追加し、変更を別のMacにも反映してみます。

[^tested]: 前後編を通しての検証日は2026年11月27日・28日、12月1日・2日・4日・5日・6日・7日・8日です（日本時間）。
[^brew-packages]: mise 2026.11.14の[Homebrew formulae](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/packages/brew.md)と[Homebrew casks](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/packages/brew-cask.md)。
[^mac-native]: mise 2026.11.16の[Homebrew formulae](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew.md)と[Bootstrap packages](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/index.md)。
[^existing-cask]: mise 2026.11.16の[インストール済みのアプリケーションを引き継ぐ条件](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew-cask.md#adopt-an-existing-app)と[Homebrewで入れたcaskの扱い](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew-cask.md#casks-installed-by-homebrew)。
[^from]: [Bootstrap from a repository（mise 2026.11.14）](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/from-repository.md)
[^managed]: [Managed dotfiles: Different targets on different machines](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/managed.md#L603-L646)
[^rg]: [ripgrep User Guide: Configuration file](https://github.com/BurntSushi/ripgrep/blob/16.0.0/GUIDE.md#configuration-file)
[^plan]: [Bootstrap: Preview and inspect](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap.md#L219-L239)
[^shell]: [Shell activation and login shell](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/shell.md)
[^finder]: [2026.11.8のリリースノート](https://github.com/jdx/mise/releases/tag/v2026.11.8)、[macOS defaults: Finder](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/macos-defaults.md)
