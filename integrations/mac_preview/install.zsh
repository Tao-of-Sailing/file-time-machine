#!/bin/zsh -f
set -eu
umask 077
export PATH=/usr/bin:/bin:/usr/sbin:/sbin:/opt/homebrew/bin:/usr/local/bin

fail() {
  print -u2 -- "$1"
  exit 1
}

[[ "$(/usr/bin/uname -m)" == arm64 ]] || fail '此体验包需要以原生模式运行的 Apple 芯片 Mac。'
# The signed app runs this embedded script in its own Contents/Resources.
app="${PWD:A:h:h}"
case "$app" in
  "$HOME/Applications/文件时光机.app") hook='"$HOME/Applications/文件时光机.app/Contents/MacOS/ftm-review" --hook' ;;
  /Applications/文件时光机.app) hook='"/Applications/文件时光机.app/Contents/MacOS/ftm-review" --hook' ;;
  *) fail '请先将文件时光机.app 放入 ~/Applications 或 /Applications，保留原名，再重新打开。' ;;
esac
exe="$app/Contents/MacOS/ftm-review"
[[ -x "$exe" && -f "$exe" && -z "$(/usr/bin/find "$app" -type l -print -quit)" ]] ||
  fail '应用不完整或包含链接，请停止安装。'
/usr/bin/codesign --verify --strict "$app" || fail '应用签名校验失败，请停止安装。'
/usr/bin/shasum -a 256 -c ./校验清单.sha256 >/dev/null || fail '插件资源校验失败，请停止安装。'
[[ "${1:-}" != verify ]] || exit 0

# Codex creates its default directory on the first run, but rejects an explicit
# CODEX_HOME that does not exist. Never fall back from a custom profile.
if [[ "${CODEX_HOME:-}" == "$HOME/.codex" && ! -e "$HOME/.codex" && ! -L "$HOME/.codex" ]]; then
  unset CODEX_HOME
fi

plutil=/usr/bin/plutil
manifest=./plugin/.codex-plugin/plugin.json
name=file-time-machine
market_name=file-time-machine-local
if [[ "${1:-}" == disconnect || "${1:-}" == unregister ]]; then
  cli=
  for area in /Applications "$HOME/Applications"; do
    for host in ChatGPT Codex; do
      resources="$area/$host.app/Contents/Resources"
      for candidate in "$resources/codex-cli/CodexCLI.app/Contents/MacOS/codex" "$resources/codex"; do
        if [[ -f "$candidate" && -x "$candidate" ]]; then
          cli="$candidate"
          break 3
        fi
      done
    done
  done
  [[ -n "$cli" ]] || cli="$(command -v codex || true)"
  [[ -n "$cli" ]] || fail '请先在 Codex 的插件管理中移除文件时光机，再返回检查连接。'
  if [[ "$1" == unregister ]]; then
    "$cli" plugin marketplace remove "$market_name" 2>/dev/null || fail 'Codex 未能移除文件时光机的本地市场。请核对后重试。'
  else
    "$cli" plugin remove "$name@$market_name" 2>/dev/null || fail 'Codex 未能解除接入。请在 Codex 插件管理中移除文件时光机，再返回检查连接。'
  fi
  exit 0
fi
[[ "$("$plutil" -extract name raw -expect string -- "$manifest")" == "$name" ]] || fail '插件标识无效。'
version="$("$plutil" -extract version raw -expect string -- "$manifest")"
[[ "$version" =~ '^[0-9]+\.[0-9]+\.[0-9]+(-[a-zA-Z0-9.-]+)?$' ]] || fail '插件版本格式无效。'
base="$HOME/Library/Application Support/FileTimeMachinePlugin"
market="$base/marketplace"
target="$market/plugins/$name-$version"
index_dir="$market/.agents/plugins"
index="$index_dir/marketplace.json"
for item in "$base" "$market" "$market/plugins" "$target" "$market/.agents" "$index_dir" "$index"; do
  [[ ! -L "$item" && "$item" == "${item:A}" ]] || fail '插件安装路径包含符号链接。'
done
/bin/mkdir -p -m 700 -- "$market/plugins" "$index_dir"
work="$(/usr/bin/mktemp -d "$base/.preview-install.XXXXXX")"
trap '/usr/bin/find "$work" -depth -delete' EXIT
/bin/cp -pR ./plugin "$work/plugin"
# Codex's companion process must start in the selected chat project, with a stable executable path.
"$plutil" -replace mcpServers.history.command -string "$exe" -- "$work/plugin/.mcp.json"
for event in UserPromptSubmit Stop Interrupt; do
  "$plutil" -replace "hooks.$event.0.hooks.0.command" -string "$hook" -- "$work/plugin/hooks/hooks.json"
done
if [[ -e "$target" && "${1:-}" != repair ]]; then
  [[ -d "$target" && -z "$(/usr/bin/find "$target" -type l -print -quit)" ]] ||
    fail '已有版本目录不符。原安装保留。'
  # plutil can reorder JSON keys between calls.
  for config in .mcp.json hooks/hooks.json; do
    "$plutil" -convert xml1 -o "$work/installed.xml" -- "$target/$config"
    "$plutil" -convert xml1 -o "$work/staged.xml" -- "$work/plugin/$config"
    /usr/bin/cmp -s "$work/installed.xml" "$work/staged.xml" ||
      fail '本机已有不同内容的同版本。原安装保留。'
    /bin/cp -- "$target/$config" "$work/plugin/$config"
  done
  /usr/bin/diff -qr -- "$work/plugin" "$target" >/dev/null || fail '本机已有不同内容的同版本。原安装保留。'
fi

/bin/cp -- ./marketplace.json "$work/new-index.json"
"$plutil" -replace plugins.0.source.path -string "./plugins/$name-$version" -- "$work/new-index.json"
if [[ -e "$index" ]]; then
  [[ -f "$index" && "$("$plutil" -extract name raw -expect string -- "$index")" == "$market_name" ]] ||
    fail '插件市场目录已被其他市场使用。'
  /bin/cp -- "$index" "$work/index.json"
  entry="$("$plutil" -extract plugins.0 json -o - -- "$work/new-index.json")"
  count="$("$plutil" -extract plugins raw -expect array -- "$work/index.json")"
  slot=
  for ((i=0; i<count; i++)); do
    if [[ "$("$plutil" -extract "plugins.$i.name" raw -expect string -- "$work/index.json")" == "$name" ]]; then
      slot="$i"
      break
    fi
  done
  if [[ -n "$slot" ]]; then
    "$plutil" -replace "plugins.$slot.source.path" -string "./plugins/$name-$version" -- "$work/index.json"
  else
    "$plutil" -insert "plugins.$count" -json "$entry" -- "$work/index.json"
  fi
else
  /bin/mv -- "$work/new-index.json" "$work/index.json"
fi
# Repair is permitted only after Rust verifies both registered locations.
# Move originals aside before publishing. A failed publication restores them.
cache="${CODEX_HOME:-$HOME/.codex}/plugins/cache/$market_name/$name/$version"
backup=
published=0
staged=0
rollback() {
  if [[ "$published" == 0 && -n "$backup" ]]; then
    [[ "$staged" == 0 ]] || /bin/mv -- "$target" "$backup/unpublished"
    if [[ -d "$backup/registered" ]]; then
      /bin/mv -- "$backup/registered" "$target"
    fi
    [[ ! -d "$backup/cached" ]] || /bin/mv -- "$backup/cached" "$cache"
  fi
  /usr/bin/find "$work" -depth -delete
}
trap rollback EXIT
if [[ "${1:-}" == repair ]]; then
  for item in "$target" "$cache"; do
    [[ ! -L "$item" && "$item" == "${item:A}" ]] || fail '安装位置含有链接，未执行修复。'
    if [[ -e "$item" ]]; then
      [[ -d "$item" && -z "$(/usr/bin/find "$item" -type l -print -quit)" ]] || fail '安装目录异常，未执行修复。'
    fi
  done
  backup=$(/usr/bin/mktemp -d "$base/.repair-$version.XXXXXX")
  [[ ! -e "$index" ]] || /bin/cp -p -- "$index" "$backup/marketplace.json"
  [[ ! -e "$target" ]] || /bin/mv -- "$target" "$backup/registered"
  [[ ! -e "$cache" ]] || /bin/mv -- "$cache" "$backup/cached"
fi
if [[ ! -e "$target" ]]; then
  /bin/mv -- "$work/plugin" "$target"
  staged=1
fi
/bin/mv -- "$work/index.json" "$index"
published=1
print -- "已准备安装源，请在 Codex 中确认安装。"
