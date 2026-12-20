# bench/session-resume.sh — 計測の再開で、前のセッションの終わりを求める（source して使う）。各フォルダの session.sh・rows-session.sh が共用する。
# resume_last_end <events.log> <始める試行の番号>: 間隔を数える起点の epoch 秒を出す。
# - LAST_END が正の整数ならそれを使う。空か 0 なら、events.log の最後の SESSION_OK / SESSION_DISCARD の時刻を使う
# - 最初の試行から始め、events.log に終わったセッションも無ければ 0（間隔を空けない）
# - 失敗（戻り値 1、出力なし）: LAST_END が数でない、再開なのに終わったセッションが無い、最後のセッションが途中で切れている（SESSION_START だけ）、時刻を読めない
# resume_has_build <出力ディレクトリ>: 前のセッションを引き継いでよければ 0。確かめたビルド（build-sha.txt）が無いのに、START_ATTEMPT が 1 でないか、採ったラン（raw/valid.list）が残っていれば 1。
# resume_good <events.log> <始める試行の番号>: それより前の試行で採ったセッション（SESSION_OK）の番号を、1 行に 1 つ出す。
# shellcheck shell=bash
resume_has_build() {
  [ -s "$1/build-sha.txt" ] || { [ "${START_ATTEMPT:-1}" = 1 ] && [ ! -e "$1/raw/valid.list" ]; }
}
resume_good() {
  awk -v s="$2" '$3=="SESSION_OK" && $4 ~ /^attempt=[0-9]+$/ {n=substr($4, 9)+0; if (n < s) print n}' "$1" | sort -un
}
resume_last_end() {
  local at
  case "${LAST_END:-0}" in
    *[!0-9]*) return 1 ;;
    0) ;;
    *) echo "${LAST_END}"; return 0 ;;
  esac
  [ -f "$1" ] || return 1
  at="$(awk '$3=="SESSION_START" {t="open"} $3=="SESSION_OK" || $3=="SESSION_DISCARD" {t=$1 "T" $2} END{print t}' "$1")" || return 1
  if [ -z "${at}" ] && [ "$2" = 1 ]; then echo 0; return 0; fi
  [[ "${at}" =~ ^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}$ ]] || return 1
  node -e 'const t = Date.parse(process.argv[1]); if (!(t > 0)) process.exit(1); console.log(t / 1000)' "${at}" || return 1
}
