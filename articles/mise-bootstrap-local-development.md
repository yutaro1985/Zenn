---
title: "mise bootstrapとdotfilesでMacの開発環境を一元管理する"
emoji: "🧰"
type: "tech"
topics: ["mise", "macos", "dotfiles", "bash", "zsh"]
published: false
---

## はじめに

チーム開発編ではリポジトリをcloneしてプロジェクトのツールをそろえ、テストを実行するところまでを扱いました。
今回はプロジェクトの外で使うツールや、自分のMacに置く設定ファイルが対象です。
シェルやCLIの設定ファイル（dotfiles）と同じリポジトリに、miseの設定ファイルも置きます。
新しいMacでは`mise bootstrap`にそのリポジトリを指定して、パッケージのインストールと設定ファイルの配置をまとめて行えます。

これまでMacで開発用のツールをそろえるには、パッケージマネージャーの[Homebrew](https://brew.sh/ja/)がほぼ必須でした。
miseのアップデートで、Homebrew本体を入れなくても、Homebrewのパッケージをmiseで管理できるようになりました。
そこで、Apple Silicon MacにHomebrewのない仮想マシン（VM）を用意し、dotfilesリポジトリの設定からOpenSSLとFirefoxを入れてみました[^tested]。

設定ファイルの例には、ファイルの中身を検索するripgrep（`rg`）を使います。
本体を同じバージョンにそろえても、検索オプションを書いた`ripgreprc`は別に用意する必要があります。
後半ではこのファイルを新しいMacに配置し、元のリポジトリで検索オプションを変えたときに、その変更を手元に反映するところまで試します。

## Homebrewやdotfiles管理ツールとmiseをどう使い分けるか

Homebrewで入れたいパッケージは[Brewfile](https://docs.brew.sh/Brew-Bundle-and-Brewfile)というファイルに書いておけます。
別のMacでも、同じBrewfileを使って`brew bundle`を実行すれば、パッケージをまとめて入れられます。
Homebrewで使うインストール定義のうち、CLIやライブラリ向けのものをformula、GUIアプリケーションなどに使うものをcaskと呼びます。
設定ファイルにもGNU Stowやchezmoiのような管理ツールがあり、すでに使っているなら、手でファイルをコピーする必要はありません。

今の手順のどこをmiseに任せられるのでしょうか。
次の表で、パッケージのインストールと設定ファイルの配置について、miseに移す場合と今のツールを使い続ける場合を比べます。

| 今の作業 | miseに移すなら | 今のツールを使い続ける場合 |
| --- | --- | --- |
| HomebrewでCLIを入れる | `[tools]`にバージョンを書く。プロジェクトごとに異なるバージョンも選べる | 移さないCLIはBrewfileに残し、`brew bundle`で入れる |
| HomebrewでMac全体にライブラリやGUIアプリケーションを入れる | Apple Silicon Macなら、対応するformulaやcaskを`[bootstrap.packages]`に書いてmiseで入れられる[^brew-packages] | Homebrewで入れたcaskの更新・削除は引き続きHomebrewで行う。`brew services`のサービス起動もmiseは引き継がない |
| [GNU Stow](https://www.gnu.org/software/stow/manual/stow.html)で設定ファイルにリンクを張る | 1ファイルなら`[dotfiles]`の[`mode = "symlink"`](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/managed.md#L52-L66)でリンクを作れる | ほかのリンクはStowのままでよい。どちらでもリンクを通して編集すれば元のファイルが変わる |
| [chezmoi](https://www.chezmoi.io/user-guide/manage-machine-to-machine-differences/#use-templates)で設定ファイルを配る | 内容が固定なら`mode = "copy"`で配置できる。Goテンプレートをmiseで使うには[Teraのテンプレート](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/managed.md#L231-L240)に書き直す | 端末ごとに内容を変えるGoテンプレートは、引き続き`chezmoi apply`で配れる |

以下ではまず、パッケージをmiseだけでそろえる場合を見ていきます。
続いて、すでにHomebrewやchezmoiを使っている場合に、一部だけをmiseに任せる例を紹介します。
GNU Stowとの比較には公式マニュアルを使いました。

### Homebrewを入れずにMacのパッケージをそろえる

新しいMacをセットアップするなら、バージョンを選びたいCLIは`[tools]`に、Mac全体で使うライブラリやGUIアプリケーションは`[bootstrap.packages]`に書けます。
たとえば、検索用のripgrep、JSONを読むためのjq、ビルドに使うOpenSSL、ブラウザのFirefoxを入れるとします。
4つとも、dotfilesリポジトリの`.config/mise/config.toml`にまとめられます。

```toml
[tools]
ripgrep = "16.0.0"
jq = "1.8.2"

[bootstrap.packages]
"brew:openssl@3" = { os = "macos" }
"brew-cask:firefox" = { os = "macos" }
```

`brew:`と`brew-cask:`という名前ですが、miseが使うのはHomebrewのパッケージ定義や配布物で、`brew`コマンドではありません。
Apple Silicon Macでは、mise自身がformulaを`/opt/homebrew`に、Firefoxを`/Applications`に配置します。
Homebrew本体は不要ですが、`/opt/homebrew`を新しく作るには`sudo`が必要です。
Intel Macでは`brew:`を使えません。
また、`brew services`で起動していたサービスを使うには、起動方法を別に用意します[^mac-native]。

OpenSSLとFirefoxを入れるために、追加のソフトウェアを含まない[Cirrus LabsのmacOSイメージ（vanilla）](https://github.com/cirruslabs/macos-image-templates#macos-packer-templates-for-tart)からVMを作りました。
このVMで使ったのはmacOS 26.6.2（arm64）と[mise 2026.11.16](https://github.com/jdx/mise/releases/tag/v2026.11.16)です。
VM内で`command -v brew`を実行すると、出力はありませんでした。
`/opt/homebrew`と`/Applications/Firefox.app`が存在しないことも確認しました。
新しいMacで試す場合は、先に[公式の手順](https://github.com/jdx/mise/blob/v2026.11.16/docs/installing-mise.md#L30-L42)でmiseを入れ、Gitも使えるようにしておきます。
VMではAppleの開発ツールを追加せず、[GitHub Desktopが配布するGit](https://github.com/desktop/dugite-native/releases/tag/v2.56.1)を使いました。

まずはdotfilesリポジトリをcloneし、そこにある設定をmiseのグローバル設定として読み込みます。
`DOTFILES_REPO`には自分のリポジトリのURLを指定しますが、検証では同じ構成のローカルGitリポジトリのパスを渡しました。
以下は`~/.dotfiles`と`~/.config/mise`がまだないMacで実行する例です。

```shell
mise bootstrap --from "$DOTFILES_REPO" --from-dir ~/.dotfiles --config-dir .config/mise --only dotfiles
mise bootstrap packages status
mise bootstrap packages apply --dry-run
```

`--only dotfiles`ではまだパッケージは入りません。
VMで`status`を実行すると、OpenSSLとFirefoxはどちらも`missing`でした。
続くdry-runでは、miseが`/opt/homebrew`を作ってOpenSSLの依存パッケージ`ca-certificates`を入れることと、Firefoxをどこに置くかを確認できました。

:::message alert
普段のMacでは、すでにFirefoxがあるのに`missing`と表示されました。
`brew-cask:`の場合、[miseはcaskのインストール記録を調べます](https://github.com/jdx/mise/blob/v2026.11.16/crates/mise-system-packages/src/brew/cask/state.rs#L581-L666)。
miseとHomebrewのどちらにも記録がなければ、`/Applications/Firefox.app`があっても`missing`です。
このまま上の設定で`apply`を実行すると、miseは警告を出してFirefoxを置き換えます。
今のFirefoxを置き換えずにmiseで管理するには、`apply`の前に`"brew-cask:firefox" = { os = "macos", adopt = true }`と指定します[^existing-cask]。

手動で入れたアプリケーションがあるMacでは、先に設定やデータをバックアップしてください。
本体を置き換えると、[画面収録などの権限をmacOSで設定し直す場合があります](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew-cask.md#L155-L162)。
:::

Firefoxが入っていないVMで`apply`を実行し、もう一度`status`を確認しました。

```shell
mise bootstrap packages apply
mise bootstrap packages status
```

今度はどちらも`installed`です。

```text
brew       openssl@3  3.5.9  installed
brew-cask  firefox    161.0  installed (auto-updates)
```

このVMの`/usr/bin/openssl`が返すバージョンは、インストール前後ともLibreSSL 3.3.6です。
そこで、miseが配置したOpenSSLとFirefoxの実行ファイルを直接指定しました。

```shell
/opt/homebrew/opt/openssl@3/bin/openssl version
/Applications/Firefox.app/Contents/MacOS/firefox --version
```

```text
OpenSSL 3.5.9 29 Sep 2026 (Library: OpenSSL 3.5.9 29 Sep 2026)
Mozilla Firefox 161.0
```

インストールしたのはzshでの1回だけです。
bashとzshの両方で上のコマンドを実行し、同じバージョンを確認しました。
このOpenSSLでSHA-256も計算できました。
インストール後のVMには`/opt/homebrew`がありますが、`/opt/homebrew/bin/brew`はありません。
`command -v brew`の出力も空のままでした。
このVMではHomebrew本体を入れずに、dotfilesリポジトリの設定からOpenSSLとFirefoxをインストールできました。

:::details adoptの指定で何が変わるか（手動で入れたアプリケーションの場合）

普段のMacでは`apply`を実行せず、Homebrew 7.0.12が入った別のVMを用意しました。
検証環境はmacOS 26.6.2（arm64）、mise 2026.11.16、bashです。

自動更新の有無で違いがあるかを調べるため、Firefoxとパスワード管理アプリケーションのKeePassXCを使いました。
Homebrewのcaskで`auto_updates: true`を指定しているのは、このうちFirefoxだけです。
それぞれの配布元から入手したFirefox 161.0とKeePassXC 2.7.12を`/Applications`にコピーし、この状態のVMを複製しました。
各VMでFirefoxの検証用プロファイルにブックマークを1件登録し、ホームページも変更しました。

最初はどちらのアプリケーションも`mise bootstrap packages status`で`missing`と表示されました。
そこで、一方のVMでは`adopt`を指定せず、もう一方ではそれぞれのcaskに`adopt = true`を指定しました。
次の表は`mise bootstrap packages apply`にcaskを1つずつ指定し、実行後のバージョンを各アプリケーションの`Info.plist`で確認した結果です。

| 手動で入れたアプリケーション | `adopt`の指定なし | `adopt = true` |
| --- | --- | --- |
| Firefox 161.0 | 警告が出て161.0.1に置き換わった | 161.0のままmiseで管理できた |
| KeePassXC 2.7.12 | 警告が出て2.8.0に置き換わった | 内容が一致せず、終了コード1で停止した。2.7.12が残った |

Firefoxの`status`はどちらも`161.0.1  installed (auto-updates)`でした。
`status`の表示だけでは、アプリケーション本体を置き換えたかどうかは分かりません。
一方、KeePassXCを引き継げなかったVMでは、`status`は`missing`のままで、実行ファイルのSHA-256も変わりませんでした。
自動更新しないアプリケーションは、ダウンロードしたものと手元のものが一致しないと、`adopt = true`でも引き継げません[^existing-cask]。

**アプリケーション本体を置き換えると、設定も消えるのか**

Firefoxは[ブックマークや設定を本体とは別のプロファイルに保存します](https://support.mozilla.org/ja/kb/profiles-where-firefox-stores-user-data)。
それぞれのVMで、`apply`の前と同じプロファイルを指定してFirefoxをヘッドレスモードで再起動しました。
どちらも`places.sqlite`に登録したブックマークが1件残り、`prefs.js`のホームページ設定も元のままでした。
今回確認したのはFirefoxのこの2項目だけです。

:::

miseの[shims](https://github.com/jdx/mise/blob/v2026.11.16/docs/dev-tools/shims.md#L5-L12)は、コマンドを実行したディレクトリに応じて、`[tools]`で指定したバージョンの実行ファイルを呼び出します。
一方、miseは`brew:`で入れたコマンドにはshimsを作りません。
`/opt/homebrew/bin`にリンクを作るformulaなら、このディレクトリを`PATH`に加えるとコマンド名だけで実行できます。
今回の[`openssl@3`は`/opt/homebrew/bin`にリンクを作らない](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew.md#L172-L176)ので、上の例では実行ファイルを直接指定しました。

残りのripgrepとjqは`[tools]`に書いたので、dotfilesを展開した後に`mise bootstrap --only tools`で入れられます。
CLIを入れる手順は普段のMac（macOS 27.2.1、arm64）でmise 2026.11.16を使って試しました。
こちらではHomebrewを削除せずに`brew`を`PATH`から外し、miseの設定、ツール、キャッシュ、状態の保存先を一時ディレクトリに分けました。
bashとzshのどちらでも、`mise exec -- jq --version`の出力は`jq-1.8.2`でした。
jqを更新したいときは、`[tools]`のバージョンを書き換えて`mise install`を実行します。
formulaやcaskの更新には`mise bootstrap packages upgrade`を使います。
Firefoxのように自動更新するcaskは、起動中には置き換えません[^existing-cask]。

設定から行を削っても、インストール済みのformulaやcaskは残ります。
formulaを削除するときは、まず`mise bootstrap packages prune --manager brew --dry-run`で候補を確認してください[^mac-native]。
Homebrewで入れたformulaも削除候補になります。
[`prune`が見るのは](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew.md#L235-L244)、現在の設定と、miseが追跡している信頼済みの設定です。
リンク済みのformulaのうち、どの設定にも宣言がなく、宣言済みのformulaやcaskが必要としないものが候補に入ります。
Brewfileに書いてあるだけでは、削除候補から外れません。

caskの削除候補は`--manager brew-cask`で別に確認できます。
`--manager brew-cask`で`prune`を実行しても、Homebrewが管理するcaskは削除しません。

:::details Homebrewを使っているMacからの移行（formulaとcask）

元のMacで`mise bootstrap packages import --manager brew --dry-run`を実行すると、取り込み候補のformulaを確認できます。
`import`は明示的にインストールしたformulaをもとにmiseの設定を作ります。
Brewfileを読み込んで変換するわけではありません。
jqのように`[tools]`へ移すCLIを除き、Mac全体で引き続き使うものだけを`brew:`に残します。

caskはインポートの対象外です。
Homebrewでインストールしたcaskは、`brew-cask:`に書いてもHomebrewが更新・削除を担います。
同じMacで管理元まで変えるなら、必要なデータをバックアップし、対象のcaskをHomebrewで個別に削除します。
その後、`mise bootstrap packages apply brew-cask:firefox`のように、対象を指定してmiseで入れ直します。

一方、Homebrewとmiseは[同じ`/opt/homebrew`にformulaをインストールします](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew.md#L206-L216)。
Homebrewで入れたformulaをmiseで更新したり、逆にmiseで入れたformulaをHomebrewで削除したりできます。
移行の際に`/opt/homebrew`をディレクトリごと削除しないでください。

Homebrew 7.0.12が入ったVM（macOS 26.6.2、arm64）で、両者を併用したときのリンク先とインストール状況を調べました。
検証にはmise 2026.11.16とbashを使いました。

| VMで試したこと | 結果 |
| --- | --- |
| Homebrewで入れたyqを`mise bootstrap packages upgrade brew:yq`で更新 | `brew list --versions yq`には4.54.2と4.54.3の両方が表示され、`/opt/homebrew/bin/yq`のリンク先は4.54.3に切り替わった |
| `/opt/homebrew/bin/rg`に別のファイルへのリンクを作り、`mise bootstrap packages apply brew:ripgrep`を実行 | miseはリンクを上書きせず、終了コード1で停止した。この時点で依存先のpcre2はインストール済みだった |
| 検証用のリンクを退避して同じ`apply`を再実行 | `rg --version`と`brew list --versions ripgrep`の両方で16.0.0を確認できた |
| miseで入れたripgrepを`brew uninstall ripgrep`で削除 | `/opt/homebrew/bin/rg`のリンクが消え、`mise bootstrap packages status`でもripgrepが`missing`になった |

このように、`apply`が途中で止まっても、実行前の状態に戻るとは限りません。
リンクが競合したら、まずはエラーに出たパスのリンク先を確認してください。

:::

Mac App Storeから入れたいソフトウェアがあれば、[数値IDを指定する`mas:`](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/mas.md)も使えます。
通常のbootstrapは`packages`を`tools`より先に処理します。
そのため、`mas`も`[tools]`で用意する場合は、初回だけ`mise bootstrap --only tools`で`mas`を先に入れてください。
App Storeへのサインインや有料ソフトウェアの購入は別途必要です。
Homebrewにcaskがないアプリケーションは、[`macos-app:`](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/macos-app.md#L53-L74)で配布元を直接指定して入れることもできます。
その場合はバージョン、ダウンロードURL、SHA-256のチェックサム、アーカイブ内のアプリケーション名（`Example.app`など）を指定します。

### 一部のパッケージのみをmiseに移す

今度はHomebrewで入れた2つのCLIのうち1つだけをmiseに切り替えてみます。
この移行には普段のMacを使いました。
Homebrewのバージョンは7.0.12-62-gb090520、miseは2026.11.14です。
`brew bundle --file`で選べるのはBrewfileだけで、インストール先は変わりません。
そこで一時ディレクトリに検証用のHomebrewと空のCellar（formulaのインストール先）を用意し、miseの設定とインストール先も分けました。
手元で試す場合は、普段のHomebrewやmiseを変更しないよう、検証用のmacOS仮想マシンなどを使ってください。

最初のBrewfileには検索に使うripgrepと、JSONを読むのに使うjqの両方を書きました。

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

Brewfileに残っていたのは`jq`だけでした。
`mise exec`で起動するコマンドの場所を調べると、`rg`はmiseのインストール先にあり、`jq`は検証用Homebrewの`bin`に残っていました。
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
移行後も`brew list --versions ripgrep`は`ripgrep 16.0.0`を返しました。
Brewfileから行を削っても、インストール済みのパッケージは残ります。
今回切り替えたのは、`mise exec`の中で使う`rg`だけです。

次に、Brewfileに残したjqがmiseの`prune`で削除候補になるかどうかも確かめました。
Homebrew 7.0.12が入ったVM（macOS 26.6.2、arm64）で、`brew "jq"`だけを書いたBrewfileを使って`brew bundle`を実行しました。
使ったのはmise 2026.11.16とbashです。
Brewfileはそのままにして、`[bootstrap.packages]`だけを変え、次のコマンドの出力を比べました。

```shell
mise bootstrap packages prune --manager brew --dry-run
```

`brew:openssl@3`だけを書いた場合、jqだけでなく、[jqが使うライブラリのoniguruma](https://formulae.brew.sh/formula/jq)も削除候補に入りました。

```text
remove brew:jq@1.8.2
remove brew:oniguruma@6.9.10
```

`"brew:jq" = { os = "macos" }`を追加すると、onigurumaを個別に指定しなくても、両方とも候補から外れました。
`prune`では候補の確認にとどめ、実際には削除していません。

### 設定ファイルをchezmoiに残す場合

ripgrep本体をmiseに移しても、`~/.config/ripgrep/config`は引き続きchezmoiで配れます。
筆者はchezmoiを使っていないので、ここでは[公式のQuick start](https://www.chezmoi.io/quick-start/)に沿って、このファイルを配る手順を紹介します。

元のMacでは`chezmoi init`で初期化してから、`chezmoi add ~/.config/ripgrep/config`で今使っているファイルを登録します。
次に、`chezmoi cd`で管理元のGitリポジトリに移り、追加したファイルをコミットして自分のリモートリポジトリにpushします。
すでにこのファイルをchezmoiで管理し、リモートに保存しているなら、元のMacでの作業は不要です。

新しいMacではchezmoiをインストールしてから、自分のdotfilesリポジトリのURLを`chezmoi init`に渡します。
`chezmoi diff`でホームディレクトリに加わる変更を確認し、内容がよければ`chezmoi apply -v`で反映します。
miseの`[env]`では、`RIPGREP_CONFIG_PATH`にchezmoiが配置したファイルのパスを指定するだけです。
同じファイルを両方のツールで書き換えないよう、miseの`[dotfiles]`には登録しません。

## `mise bootstrap`の`--adopt`と`--from`の違い

ここからは、設定ファイルの配置もmiseに任せます。
mise専用のGitリポジトリなら、ルートに`config.toml`を置き、`mise bootstrap --adopt`で取り込みます。
clone先がそのままmiseのグローバル設定になります。
たとえば、普段使うCLIのバージョンをここで指定しておき、特定のプロジェクトだけ別のバージョンを`mise.toml`に書けます。

チームの設定だけを適用するときや、変更履歴からファイルを復元するときは、使うリポジトリと操作が変わります。
どのリポジトリでどのオプションを使うか、次の表にまとめました[^from]。

| リポジトリに置くもの | 初回の操作 | Macに残るものと更新方法 |
| --- | --- | --- |
| **個人のグローバル設定**（今回の例）。ルートに`config.toml`を置く | `mise bootstrap --adopt <リポジトリ>` | グローバル設定のディレクトリ（通常は`~/.config/mise`）がGitの作業ツリーになり、`mise bootstrap --update`で更新できる |
| dotfilesリポジトリの一部に置いた個人の設定 | `mise bootstrap --from <リポジトリ> --from-dir ~/.dotfiles --config-dir .config/mise` | `~/.config/mise`からclone先の`.config/mise`にリンクを張る。リポジトリ全体は`~/.dotfiles`に残る |
| チームの端末に適用する`mise.toml`や設定ファイル | `mise bootstrap --from <リポジトリ>` | デフォルトでは`$MISE_DATA_DIR/bootstrap-repo`の作業ツリーを再利用する。個人のグローバル設定は置き換えず、チームの設定と個人の設定を両方読み込む |
| 追跡中のdotfilesの変更履歴 | `mise bootstrap --adopt <リポジトリ>` | 履歴から対象のファイルを復元する。グローバル設定を丸ごと置き換える操作ではない。以後の同期は後述の`mise dotfiles sync`と`mise dotfiles pull`で行う |

個人のグローバル設定も、dotfilesの変更履歴も、取り込むときのコマンドは同じ`mise bootstrap --adopt`です。
では、miseはどうやって両者を見分けるのでしょうか。

`mise dotfiles origin set`で履歴を共有すると、共有先のブランチに[`.mise-history/format.toml`](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/from-repository.md#L42-L45)ができます。
`--adopt`はこのファイルがあれば追跡中のファイルを復元し、なければグローバル設定として取り込みます。

古い導入例に出てくる`mise bootstrap --from-git`は[2026.10.0で廃止になりました](https://github.com/jdx/mise/releases/tag/v2026.10.0)。
その手順を今のコマンドで試すなら、名前の似た`--from`ではなく`--adopt`を使います。

取り込むのは、自分で内容を確認したリポジトリだけにしてください。
`--adopt`と`--from`のどちらでも、設定に従ってmiseがツールを入れたり、hookを実行したりします。
`mise bootstrap`に`--dry-run`を付けると、ツールはインストールせず、hookも実行予定のコマンドを表示するだけです。
ただし、`[bootstrap.files]`で`template = true`を指定したファイルは、手元のファイルと内容を比べるためにテンプレートを展開します。
このテンプレートに`exec()`があれば、`--dry-run`でもそのコマンドを実行します。
一方、`[dotfiles]`のテンプレートは`--dry-run`では展開しません[^plan]。

個人のグローバル設定を`--adopt`で取り込めるのは、宛先が存在しない場合、空の場合、または同じoriginのGit作業ツリーがある場合です。
普段の設定に影響しないよう、検証ではclone先と設定ファイルの配置先を一時ディレクトリに分けました。

### dotfilesリポジトリから新しいMacに設定を展開する

OpenSSLとFirefoxを入れたときに使ったdotfilesリポジトリには、ripgrepの設定ファイルも置いています。
`--from-dir`でclone先を決め、リポジトリ内のどのディレクトリをmiseのグローバル設定にするかを[`--config-dir`](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/from-repository.md#L179-L225)で指定します。

```text
dotfiles/
├── .zshrc
└── .config/
    ├── mise/config.toml
    └── ripgrep/config
```

パッケージの例で使った`[tools]`と`[bootstrap.packages]`を`.config/mise/config.toml`に書きます。
同じファイルに、ripgrepが読む設定ファイルのパスと、そこにリンクを張るための設定を追記します。

```toml
[env]
RIPGREP_CONFIG_PATH = "{{ xdg_config_home }}/ripgrep/config"

[dotfiles.ripgrep]
source = "../ripgrep/config"
mode = "symlink"
variants = [{ default = true, target = "{{ xdg_config_home }}/ripgrep/config" }]
```

`source`は`config.toml`からの相対パスです。
この例ではリポジトリの`.config/ripgrep/config`に検索オプションの`--smart-case`を1行だけ書き、配置先からこのファイルにリンクを張ります。

新しいMacで`mise`と`git`を使えるようにしたら、`DOTFILES_REPO`に自分のリポジトリのURLを指定します。
以下は`~/.dotfiles`がまだなく、`~/.config/mise`も存在しないか空の環境で始める例です。
すでに自分の設定があるMacでは、そのディレクトリを上書きしないでください。

```shell
mise bootstrap --from "$DOTFILES_REPO" --from-dir ~/.dotfiles --config-dir .config/mise --only dotfiles
mise config get --global tools.ripgrep
cat ~/.config/ripgrep/config
```

```text
16.0.0
--smart-case
```

1行目の`16.0.0`はmiseが読み込んだripgrepのバージョン指定、2行目の`--smart-case`は配置先から読んだ検索オプションです。
検証にはリモートURLの代わりにローカルのGitリポジトリを使いました。
bashとzshのどちらでも、miseのグローバル設定はclone先の`.config/mise`へのリンクになりました。
ripgrepの設定ファイルが指すのは、同じリポジトリの`.config/ripgrep/config`です。
同じリポジトリにある`.zshrc`は`[dotfiles]`に書いていないので、リポジトリをcloneしてもホームディレクトリには配置しません。

グローバル設定がこのリポジトリを指していれば、パッケージを入れるときにclone先へ移動する必要はありません。
OpenSSLとFirefoxを入れたVMでも、ホームディレクトリで`mise config get --global bootstrap.packages`を実行すると両方の定義を確認できました。
そのまま同じディレクトリで`mise bootstrap packages apply`を実行しました。

次回からリポジトリのURLを指定し直す必要はありません。
元のリポジトリで、ripgrepの設定に`--line-number`を追記してコミットしました。
検索結果に行番号を付けるオプションです。
その変更を取り込むMacで次のコマンドを実行しました。

```shell
mise bootstrap --update --only dotfiles
cat ~/.config/ripgrep/config
```

```text
--smart-case
--line-number
```

Gitが新しいコミットまでfast-forwardしたので、配置先のリンクを通して`--line-number`も読めるようになりました。

## ツールと設定ファイルを同じリポジトリで管理する

ここからはmise専用のリポジトリを使い、リンクを張る代わりに設定ファイルをコピーします。
次のMacに入れたいツールのバージョンと設定ファイルのコピー先を`config.toml`に書き、コピー元のファイルは`files/`に置きます。

```text
origin/
├── config.toml
└── files/
    └── ripgreprc
```

dotfilesの登録と配置、リポジトリからの更新、履歴の共有には[mise 2026.11.14](https://github.com/jdx/mise/releases/tag/v2026.11.14)を使いました。
いずれもmacOS 27.2.1（arm64）付属のbash 3.2.57（`/bin/bash`）とzsh 5.9（`/bin/zsh`）の両方で試しています。
手元で試す場合は、まず下の手順で検証用のbashかzshを起動してください。
以降のコマンドはどちらのシェルでも同じです。

:::details macOSで検証環境を用意する手順（bash・zsh共通）

Macにmise、Git、JSONの表示に使うjqを用意します。
まず、いま開いているbashかzshで次の関数を定義します。
`start_lab`を呼ぶたびに一時ディレクトリを作り、そこで起動したシェルにだけ検証用の設定を渡します。

```bash
start_lab() (
    set -e
    lab=$(mktemp -d /private/tmp/mise-local-dev.XXXXXXXX)
    mkdir -p "$lab/bin" "$lab/origin/files" "$lab/new/check"
    ln -s "$(/usr/bin/which mise)" "$lab/bin/mise"
    ln -s "$(/usr/bin/which jq)" "$lab/bin/jq"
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

zshなら`start_lab /bin/zsh -f`、bashなら`start_lab /bin/bash --noprofile --norc`で起動します。
起動したシェルで`echo "$LAB"`を実行すると、今回使う一時ディレクトリの場所が分かります。
`mise config ls`で普段の設定が一覧にないことを確認してから進めます。
Finderの設定やログインシェルはこのシェルでも普段の環境と共通です。
実際に適用する項目は`--only`で限定します。
検証が終わったら`exit`で元のシェルに戻れます。

:::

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

`[tools]`で入れるのはripgrep本体です。
mise 2026.11.14のregistryでは、`ripgrep`の最初の候補は`aqua:BurntSushi/ripgrep`でした。
`[dotfiles.ripgrep]`では、`source`にコピー元、`target`に配置先を指定します[^managed]。
`source`は`config.toml`からの相対パスです。
配置先に使っている`xdg_config_home`は環境変数`XDG_CONFIG_HOME`が指すディレクトリです。
macOSでこの環境変数を設定していなければ、`~/.config`を使います。

ファイルをコピーしても、ripgrepがその場所を自動で探すわけではありません。
`rg`がコピー先のファイルを読むよう、`[env]`で環境変数`RIPGREP_CONFIG_PATH`にそのパスを指定します[^rg]。
最初に試す検索オプションは`--smart-case`だけです。
小文字の`mise`を検索して、大文字で始まる`Mise`も見つかれば、この設定が効いています。

```shell
printf '%s\n' '--smart-case' > "$LAB/origin/files/ripgreprc"
git -C "$LAB/origin" init -b main
git -C "$LAB/origin" add config.toml files/ripgreprc
git -C "$LAB/origin" -c user.name=Example -c user.email=reader@example.invalid commit -m "Set up ripgrep"
```

設定ファイルを登録する、配置する、履歴を残すといった操作を個別に試すには[`mise dotfiles`](https://github.com/jdx/mise/blob/v2026.11.16/docs/cli/dotfiles.md)を使います。
公式の使用例に出てくる`mise dot`は`mise dotfiles`の短縮名です。

:::details mise dotfiles addで既存の設定を登録する手順（元のMac）

上の例では配りたい設定を最初から`files/ripgreprc`に書きました。
今のMacで使っているファイルを取り込むなら、代わりに[`mise dotfiles add`](https://github.com/jdx/mise/blob/v2026.11.16/docs/cli/dotfiles/add.md)を使えます。
以下は上の手順とは別に、すでに`ripgrep/config`がある環境で試した例です。
bashとzshでは次のように配置先を指定できます。
`XDG_CONFIG_HOME`を設定していないMacでは`~/.config`を使います。

```bash
config_dir="${XDG_CONFIG_HOME:-$HOME/.config}"
mkdir -p "$config_dir/mise"
cd "$config_dir/mise"
mise dotfiles add --mode copy --source files/ripgreprc --no-apply --dry-run "$config_dir/ripgrep/config"
mise dotfiles add --mode copy --source files/ripgreprc --no-apply "$config_dir/ripgrep/config"
```

1回目は`--dry-run`を付けて、登録予定の内容だけを確認します。
2回目の実行で、miseは今使っているファイルを`files/ripgreprc`にコピーし、グローバル設定の`config.toml`に`[dotfiles]`の項目を追加しました。
`--no-apply`を付けているので、登録した内容を元のファイルに書き戻すことはありません。
今回は一時ディレクトリの絶対パスが配置先に入ったため、別のMacに持っていくには、先の例のように`{{ xdg_config_home }}`を使う指定に直します。
設定ファイルに認証情報などがないか確認してから、`config.toml`とコピー元のファイルを一緒にGitで管理します。

:::

## 新しいMacにツールを入れ、dotfilesを配置する

ここからは検証用のシェルで、新しいMacのセットアップを試します。
実際のセットアップでは自分の設定リポジトリのURLを使いますが、ここでは手元のリポジトリの絶対パスを`--adopt`に渡します。

```shell
cd "$LAB/new/check"
mise bootstrap --adopt "$LAB/origin" --only tools --dry-run
```

初回はまだclone先がないので、dry-runには`git clone`の予定しか出ません。
そこで、まず`--only tools`で設定リポジトリを取り込み、ツールを使えるようにします。
`--only tools`ではdotfilesを配置しません。

前半の例とは別に、`rg`が入っていない環境で初回のインストールを試しました。
macOS 26.6.2（arm64）のVMにmise 2026.11.14を用意し、bashとzshでそれぞれ空のインストール先とキャッシュを使いました。

```shell
mise bootstrap --adopt "$LAB/origin" --only tools
mise exec -- rg --version | head -n 1
```

```text
ripgrep 16.0.0 (rev 669cb4c755)
```

bashとzshのどちらでも、miseは`[tools]`に書いたripgrep 16.0.0をインストールしました。

### dotfilesの差分を見てから配置する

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

`missing`は配置先にファイルがないという意味です。
差分を確認したら、`mise dotfiles apply`にコピー先を指定して、このファイルだけを配置します。

普段のシェルで`apply`を実行すると、今使っている設定ファイルを上書きする可能性があります。
次のコマンドは`start_lab`で起動した検証用のシェルで実行してください。

```shell
mise dotfiles apply "$config_dir/ripgrep/config"
mise dotfiles status --json | jq -r '.files[].state'
cat "$config_dir/ripgrep/config"
```

`status`の結果は`applied`に変わり、コピー先を`cat`で読むと`--smart-case`の1行が入っていました。

VMのbashとzshで、`XDG_CONFIG_HOME`の設定によってコピー先がどう変わるかも確認しました。
どちらのシェルでも、設定した場合は`$XDG_CONFIG_HOME/ripgrep/config`、未設定の場合は`~/.config/ripgrep/config`にコピーされました。

今回はファイルを置く前に差分を見るため、ツールの導入とdotfilesの配置を分けました。
同じ設定をまとめて適用するなら、初回の`mise bootstrap --adopt`に`--only dotfiles,tools`を指定できます。

最後に、配置した設定で`rg`の検索結果が変わるか試します。
今のシェルの起動ファイルは変えていないので、`mise exec`から`rg`を呼びます。
検索するのは3行の`tools.txt`で、`mise`を含む行を`matches.txt`に保存します。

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
プロジェクトで共有したいツールのバージョンは、これまでどおりプロジェクト側の`mise.toml`に書けます。
個人の検索設定をチームのリポジトリに入れる必要はありません。

### bash・zshの起動ファイルとFinderの設定を`--dry-run`で確認する

Finderやシェルの設定まで確認したいときは、`mise bootstrap plan`と`--dry-run`の違いに注意が必要です。
`plan`はOSパッケージやGitリポジトリなどを対象とし、dotfiles、ツール、シェルの起動設定、Finderの設定は数えません[^plan]。
実際に`plan`の結果は`0`件でしたが、`--dry-run`では、miseがどの起動ファイルを編集し、Finderのどの設定を変更するのかが分かりました。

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
miseは`~/.bash_profile`と`~/.zprofile`に、shimsを`PATH`に加える設定を書きます。
`~/.bashrc`と`~/.zshrc`に書くのは、シェルの環境変数も切り替える`mise activate`の設定です[^shell]。
bashのログインシェルは`~/.bashrc`を自動では読みません。
`~/.bash_profile`から`~/.bashrc`を読み込んでいない場合、この設定で有効になるのはshimsだけです。

では、shimsだけでも先ほどの`rg`は設定ファイルを読むのでしょうか。
普段の起動ファイルを読み込まないbashとzshで、`mise activate`に`--shims`を付けた場合と付けない場合を比べました。
どちらもmise 2026.11.14に`mise link`でripgrep 16.0.0を登録し、設定ファイルには`--smart-case`だけを書きました。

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

shimsだけでも`rg`は設定ファイルを読みました。
[shimが`rg`を起動するときに環境変数を渡す](https://github.com/jdx/mise/blob/v2026.11.14/docs/dev-tools/shims.md#L227-L245)ので、呼び出し元のシェルで`printenv`を実行しても値は出ません。
一方、`mise activate`を使うと、シェルからも設定ファイルのパスを参照できます。

Finderの`show_pathbar`はウィンドウにパスバーを表示する設定です。
mise 2026.11.8から記述先が`[bootstrap.settings.macos.finder]`になりました[^finder]。
2026.11.7以前のmiseはこの新しい書き方を読みません。
複数のMacで設定を共有する場合は、先に各マシンのバージョンを確認してください。

シェルの起動ファイルを開いて設定を追記したり、Finderの設定を変えるたびに`defaults write`を打ったりする代わりに、変更内容を設定リポジトリに残せます。
今回はどちらも`--dry-run`で予定を確認するまでにとどめ、起動ファイルやFinderの設定は変えていません。

:::details fishの起動設定（筆者の環境）

fish 3.7.1では`[bootstrap.mise_shell_activate]`に`fish = "auto"`を指定して試しました。
`--dry-run`で編集予定になったのは`~/.config/fish/config.fish`です。
この設定では対話シェルならmiseをactivateし、それ以外ではshimsを使います[^shell]。

:::

## 設定リポジトリの変更を手元のファイルに反映する

先ほどの`matches.txt`に残っているのは、一致した行の内容だけです。
後から`tools.txt`の該当箇所を開けるように、検索結果に元のファイルの行番号も残したいとします。
ripgrepはターミナルに直接表示するときは行番号を付けますが、ファイルに出力するときはデフォルトでは付けません[^rg-lines]。

そこで、元のリポジトリの`files/ripgreprc`に`--line-number`を追加します。
同じ検索で`matches.txt`に行番号が付けば、手元の`rg`が新しい設定を読んだと分かります。

```shell
printf '%s\n' '--line-number' >> "$LAB/origin/files/ripgreprc"
git -C "$LAB/origin" add files/ripgreprc
git -C "$LAB/origin" -c user.name=Example -c user.email=reader@example.invalid commit -m "Show line numbers"
mise bootstrap --only dotfiles
mise exec -- rg mise tools.txt > matches.txt
cat matches.txt
```

結果はまだ`Mise`と`mise`の2行で、行番号は付きません。
`mise bootstrap --only dotfiles`をもう一度実行しても、miseはMacにある作業ツリーをそのまま使います。
元のリポジトリに追加したコミットはまだ取り込んでいません。

次は`--update`を付けます。
非対話実行の挙動を確かめるため、この1回は標準入力を`/dev/null`につなぎ、出力をログへ保存します。

```bash
mise bootstrap --update --only dotfiles </dev/null >"$LAB/update.log" 2>&1
echo "$?"
```

終了コードは`1`でした。
それでも`git -C "$XDG_CONFIG_HOME/mise" log -1 --format=%s`で最新のコミットを調べると、`Show line numbers`を取り込んでいました。
Gitの更新は済んでいて、miseが止まったのはその後の設定ファイルのコピーでした。
この例では上書き前の内容を元に戻せる履歴がなく、非対話で実行したので上書きの確認にも答えられません。
ここで、コピー先の内容と更新後の設定を比べてみます。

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

差分は`--line-number`の1行だけでした。
この内容を確認してから、検証用のコピー先を1ファイルだけ指定して上書きします。

```shell
mise dotfiles apply --yes "$XDG_CONFIG_HOME/ripgrep/config"
mise exec -- rg mise tools.txt > matches.txt
cat matches.txt
```

```text
2:Mise
3:mise
```

`2:Mise`と`3:mise`の数字は`tools.txt`で一致した行の番号です。
コピー先を更新して初めて、同じ検索コマンドの出力が変わりました。

もう一度`mise bootstrap --only dotfiles`を実行すると、miseはすべて配置済みと表示し、コピー先の更新時刻も変わりませんでした。
Gitの更新後も検索結果が変わらないときは、`mise dotfiles diff`を使うと、コピー先にまだ反映していない変更が分かります。

では、スクリプトから一度にコピー先まで更新したい場合はどうでしょうか。
`mode = "copy"`の設定を1つだけ用意し、更新前の状態から`--yes`の有無で結果がどう変わるかを、別々の一時ディレクトリで試しました。

```shell
mise bootstrap --update --only dotfiles --yes </dev/null
```

bashとzshのどちらでも、`--yes`を付けないと先ほどと同じく終了コードは`1`で、コピー先には`--smart-case`だけが残りました。
`--yes`を付けると終了コードは`0`になり、コピー先にも`--line-number`が加わりました。

`--only dotfiles`で絞り込めるのは処理の種類で、ファイル名ではありません。
差分を見てから1ファイルだけ上書きしたいときは、先ほどのように`mise dotfiles apply --yes`にファイル名を指定します。

ここで更新したのは設定リポジトリです。
パッケージのバージョンを上げたいときや、mise本体を更新したいときには別のオプションを使います[^update]。

| 更新したいもの | 操作 | この例との違い |
| --- | --- | --- |
| 設定リポジトリ | `mise bootstrap --update` | 今回は設定の作業ツリーをfast-forwardした。パッケージや`[bootstrap.repos]`も適用する場合は、パッケージ情報の再取得やGitリポジトリの更新も行う |
| 導入済みのパッケージや開発ツール | `mise bootstrap --upgrade` | パッケージの固定値やツールの指定範囲を守って更新する。設定リポジトリの新しいコミットを取ってくるオプションではない |
| mise本体 | `mise bootstrap --self-update` | mise本体を更新してから、新しいmiseでbootstrapを実行し直す。Homebrewなどで導入した本体は、そのパッケージマネージャーで更新する |

今回は`--upgrade`と`--self-update`は実行していません。

## dotfilesの変更履歴を共有する

新しいMacの初期設定だけなら、ここまでの手順でツールと設定ファイルがそろいます。
では、その後でどちらのMacからも設定を編集したい場合はどうでしょうか。
先ほどコピーしたファイルを例に、設定ファイルを「配置する」ことと、編集履歴を「追跡する」ことの違いを見てみます。

```shell
mise dotfiles status --json | jq -r '.files[].state'
mise dotfiles files --json "$XDG_CONFIG_HOME/ripgrep" | jq -r '.[].status'
```

```text
applied
untracked
```

`status`の`applied`は、コピー先の内容が設定どおりだという意味です。
同じファイルでも、履歴の追跡状況を`files`で調べると`untracked`と出ます。
コピー先を直接編集しても、miseは変更をコピー元に書き戻しません。
`mode = "copy"`だけでは編集履歴も残りません。

両方のMacでファイルを直接編集したいなら、`mode = "track"`でそのファイルの履歴を残せます。
ここでは履歴用に別のリポジトリを用意しましたが、設定と履歴を同じリモートの別ブランチに置くこともできます。
以下の例では、同じ箇所を別々に編集するとどちらの変更が手元に残るのかも確かめました。

:::details dotfilesの履歴を共有し、競合を解消する手順（環境A・B）

同じMacの中に環境AとBを作り、設定・データ・キャッシュ・状態の4つの保存先をそれぞれ分けて試しました。
まず、先ほどの検証用のbashかzshで次のコマンドを実行します。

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

AとBには、それぞれ自分の`files`ディレクトリを追跡し、`*.log`は履歴から除く設定を書きました。
`history.git`は履歴の受け渡しに使うローカルのbareリポジトリで、前半で使った設定リポジトリとは別です。
自動保存用のサービスは使わず、ファイルの保存、履歴の同期、手元のファイルへの反映をそれぞれ手動で試します。

**追跡した設定ファイルを別の環境で復元する**

履歴に何が入るかは、リポジトリを共有する前に`mise dotfiles files`で確認できます[^history]。

```shell
mise dotfiles files --json "$XDG_CONFIG_HOME/mise/files" | jq -r '.[] | [(.path | split("/") | last), .status] | join(": ")'
```

```text
ripgreprc: tracked
test.log: excluded
```

Aでファイルの現在の内容を保存し、履歴用のリポジトリに接続します。
`--sync manual`を指定しても、`origin set`は接続時に一度、過去に保存した内容も含めて履歴を同期します。
今のファイルから消した機密情報が履歴に残っていないか、接続する前に確認してください[^sync]。

```shell
mise dotfiles save
mise dotfiles origin set --sync manual "$LAB/history.git"
```

次はBで`--adopt`を使います。
ここで取り込むのはAが同期した履歴です。
設定リポジトリの初回のdry-runではcloneの予定しか出ませんでしたが、今回は復元するファイルまで確認できました。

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

BにはAで保存した`ripgreprc`だけがあり、除外した`test.log`はありませんでした。
Aのグローバル設定全体をBにコピーしたわけではありません。
AとBの`config.toml`は別々に用意し、履歴に残したのは`files`の中身だけです。

**両方の環境で同じ箇所を編集したとき**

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

```shell
use_machine hist-a
mise dotfiles sync
use_machine hist-b
mise dotfiles sync
mise dotfiles pull
```

Bで`sync`を実行すると競合の警告が1件出ましたが、終了コードは`0`でした。
続く`pull`は終了コード`1`で止まり、Bのファイルには`--hidden`が残っていました。
`sync`が成功しても、それだけではAの変更はBのファイルに入りません。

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

今回は行番号を表示したいので、このファイルだけは`--take-remote`でAの変更を取り込みます。

```shell
mise dotfiles pull --take-remote "$XDG_CONFIG_HOME/mise/files/ripgreprc"
cat "$XDG_CONFIG_HOME/mise/files/ripgreprc"
```

`cat`の出力はAと同じになりました。

```text
--smart-case
--line-number
```

この`pull`で変わったのはBで直接編集していたファイルです。
前半の例のように`copy`で別の場所にも配るなら、ここで更新したファイルがコピー元です。
コピー先にも変更を反映するには、続けて`mise dotfiles apply`を実行します[^sync]。

検証に使ったのは公開しても差し支えない設定だけです。
miseには`encrypt = true`のファイルをageで暗号化してから履歴に保存する機能もあります。
受取人の公開鍵は`[history.encryption]`の`recipients`に指定します。
暗号化できるのは履歴に保存する内容で、ファイル名や手元にあるファイルの中身は隠せません。
後から暗号化を有効にしても、それ以前に保存した平文は履歴に残ります。
今回は暗号化を試していないので、設定手順は[暗号化の公式ドキュメント](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/encryption.md)を参照してください。

:::

:::details Gitのリモートを1つにまとめる場合（設定と履歴でブランチを分ける）

[同じリモートを使う方法](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/sync.md#L346-L385)も、mise 2026.11.14でbashとzshの両方から試しました。
リモートリポジトリを1つにまとめても、手元では設定と履歴を別々の場所に保存します。
今回の検証では、リモートのブランチと手元の保存先は次のように対応しています。

| 管理するもの | リモートのブランチ | 検証環境での保存先 |
| --- | --- | --- |
| `config.toml`などのグローバル設定 | `main` | `$XDG_CONFIG_HOME/mise`（作業ツリー） |
| miseが保存した`ripgreprc`の変更履歴 | `mise-history` | `$XDG_STATE_HOME/mise/history/repo.git`（履歴用のbareリポジトリ） |

ブランチを分けても公開範囲は変わりません。
過去に保存した内容も送るので、履歴の共有には非公開リポジトリを使ってください。

検証用に環境AとBを作り直し、`SETUP_REPO`にローカルのbareリポジトリのパスを指定しました。
先ほどと同じく、`main`に置いた`config.toml`の`[settings]`に`history.sync = "manual"`を指定します。
まず、両方の環境でこの設定を取り込みます。

```shell
mise bootstrap --adopt "$SETUP_REPO" --only dotfiles
```

各環境の`conf.d/tracking.local.toml`に、先ほどの`[dotfiles]`と同じように`files`を追跡し、`*.log`を除外する設定を書きます。
`files/`と`conf.d/*.local.toml`は`.gitignore`に追加し、`main`の管理対象から外しました。

Aの`files`に`ripgreprc`と`test.log`を置き、`mise dotfiles save`を実行します。
`mise dotfiles status`の`Local history`に表示されたパスを`LOCAL_HISTORY`に指定します。
設定用の`main`と履歴には共通のコミットがないので、miseは両者を同期できません。
そこで、先にGitで履歴用のブランチを作ってから、miseの同期先に指定します。

```shell
git --git-dir "$LOCAL_HISTORY" push "$SETUP_REPO" refs/heads/main:refs/heads/mise-history
mise dotfiles origin set --branch mise-history --sync manual "$SETUP_REPO"
```

`refs/heads/main`は`LOCAL_HISTORY`にある履歴用リポジトリのブランチです。
Bでは`?ref=`で復元元のブランチを指定します。
このとき、設定の作業ツリーは`main`のままです。
`mise-history`には`.mise-history/format.toml`があるので、miseは[履歴用のリポジトリに変更履歴を取り込み、追跡中のファイルを復元します](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/from-repository.md#L142-L161)。

```shell
mise bootstrap --adopt "$SETUP_REPO?ref=mise-history" --only dotfiles
```

Bに`ripgreprc`が復元され、除外した`test.log`はありませんでした。
その後、Aで`--line-number`を追加して`save`と`sync`を実行しました。
Bでは`sync`の後もファイルは元のままで、`pull`を実行すると`--line-number`が加わりました。
この間、`main`のコミットもAとBの`config.toml`も変わりませんでした。

:::

## Mac全体の設定はどこに書くか

ここまでの例では個人のCLIと設定ファイルを扱いましたが、bootstrapにはログインシェルやログイン時に起動する処理を設定する項目もあります。
次の表に、用途ごとに`config.toml`のどこに書くか、Macの何が変わるかをまとめました。

| 用途 | 記述先 | 適用先 |
| --- | --- | --- |
| 個人で使うCLIやランタイム | グローバル設定の`[tools]` | 今回のripgrepがこの例。プロジェクトで別のバージョンを使うなら、そのプロジェクトの`mise.toml`に書く |
| OSパッケージやデスクトップアプリケーション | [`[bootstrap.packages]`](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/packages/index.md) | 対応するHomebrewのformulaやcaskは、miseが`brew`コマンドを呼ばずに直接インストールする。`[tools]`と違い、ディレクトリを移動しても使うバージョンは切り替わらない |
| 個人用の別のGitリポジトリ | [`[bootstrap.repos]`](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/repos.md) | dotfilesを適用する前に指定した場所へcloneする。そのリポジトリのファイルをコピー元にも使える |
| ログインシェル | [`[bootstrap.user]`](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/shell.md) | ユーザーのログインシェルを変える。起動したシェルでmiseを使えるようにする`[bootstrap.mise_shell_activate]`とは別 |
| ログイン時などに起動する処理 | [`[bootstrap.macos.launchd.agents]`](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/launchd.md) | ユーザーのLaunchAgentを配置して読み込む。Finderの設定が移った後も、こちらは`bootstrap.macos`の下に書く |

miseの実験的な機能を切り替える設定が`experimental`です。
検証用のVMで`mise settings get experimental`を実行すると、`false`と表示されました。
Finderの設定は[mise本体が扱う](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/settings-plugins.md#L57-L59)ため、`experimental`を有効にする必要はありません。
一方、外部プラグインでアプリケーションを設定する[bootstrap settings plugins](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/settings-plugins.md#L6-L16)は実験的な機能です。
こちらを使うには、`[settings]`に`experimental = true`を書くか、環境変数`MISE_EXPERIMENTAL`に`1`を指定します。

## まとめ

dotfilesリポジトリの`.config/mise/config.toml`に、Macに入れるパッケージと設定ファイルの配置先をまとめました。
CLIのバージョンは`[tools]`、ライブラリやGUIアプリケーションは`[bootstrap.packages]`、設定ファイルの配置先は`[dotfiles]`に書きます。
新しいMacでは`mise bootstrap`の`--config-dir`でリポジトリ内のmiseの設定を読み込めます。

HomebrewのないmacOSのVMでは、dotfilesリポジトリからこの設定を読み込んでOpenSSLとFirefoxをインストールし、両方の実行ファイルを起動できました。
Apple Silicon Macで必要なパッケージがmiseの対応範囲に収まれば、Homebrew本体を入れる手順も、別にBrewfileを管理する手間も省けます。
一度にすべて移す必要もありません。
実際に、Homebrewで入れたjqを残したまま、検索に使うripgrepだけをmiseに切り替えられました。

設定ファイルの配置先もリポジトリに残るので、次のMacでコピー先を調べ直す必要はありません。
配置前に何が変わるかを見たいときは、`mise dotfiles diff`で確かめ、`mise dotfiles apply`にファイル名を渡して反映できます。
設定リポジトリの変更を`--update`で取り込んだ後も、コピー先に反映できたかどうかを`mise dotfiles diff`で確認できます。

[^tested]: この記事の検証日は2026年11月27日・28日、12月1日・2日・4日・5日・6日です（日本時間）。
[^brew-packages]: mise 2026.11.14の[Homebrew formulae](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/packages/brew.md)と[Homebrew casks](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/packages/brew-cask.md)。
[^mac-native]: mise 2026.11.16の[Homebrew formulae](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew.md)と[Bootstrap packages](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/index.md)。
[^existing-cask]: mise 2026.11.16の[インストール済みのアプリケーションを引き継ぐ条件](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew-cask.md#adopt-an-existing-app)と[Homebrewで入れたcaskの扱い](https://github.com/jdx/mise/blob/v2026.11.16/docs/bootstrap/packages/brew-cask.md#casks-installed-by-homebrew)。
[^from]: [Bootstrap from a repository（mise 2026.11.14）](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/from-repository.md)
[^managed]: [Managed dotfiles: target variants](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/managed.md#L638)
[^rg]: [ripgrep User Guide: Configuration file](https://github.com/BurntSushi/ripgrep/blob/16.0.0/GUIDE.md#configuration-file)
[^rg-lines]: [ripgrep 16.0.0の`--line-number`と`--no-line-number`のヘルプ](https://github.com/BurntSushi/ripgrep/blob/16.0.0/crates/core/flags/defs.rs#L3924-L3984)
[^plan]: [Bootstrap: Preview and inspect](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap.md#L219-L239)
[^shell]: [Shell activation and login shell](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/shell.md)
[^finder]: [2026.11.8のリリースノート](https://github.com/jdx/mise/releases/tag/v2026.11.8)、[macOS defaults: Finder](https://github.com/jdx/mise/blob/v2026.11.14/docs/bootstrap/macos-defaults.md)
[^update]: [mise bootstrap のオプション](https://github.com/jdx/mise/blob/v2026.11.14/docs/cli/bootstrap.md)、[mise self-update の対象](https://github.com/jdx/mise/blob/v2026.11.14/docs/cli/self-update.md)
[^history]: [Dotfiles history: Exclude files from one directory](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/history.md#L585)
[^sync]: [Sync across machines](https://github.com/jdx/mise/blob/v2026.11.14/docs/dotfiles/sync.md)
