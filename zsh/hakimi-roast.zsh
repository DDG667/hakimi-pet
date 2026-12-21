# ~/code/hakimi-pet/zsh/hakimi-roast.zsh
# 哈基米智能终端翻车嘲讽 & 长耗时提醒钩子（支持 zh-CN / zh-TW / en / ja）
# 可选环境变量:
#   HAKIMI_LANG=zh-CN|zh-TW|en|ja|auto
#   HAKIMI_LONG_CMD_SEC=15            # 耗时提醒阈值（秒）
#   HAKIMI_ROAST_IGNORE="make foo"    # 空格分隔的免吐槽命令名
# 关闭方式: hakimi-roast off   |   彻底移除: 删除 ~/.config/zsh/functions/hakimi-roast.zsh 软链即可

zmodload -F zsh/stat b:zstat 2>/dev/null || true

typeset -g _HAKIMI_ROAST_FLAG="${XDG_STATE_HOME:-$HOME/.local/state}/hakimi-roast.off"
typeset -g _HAKIMI_CONFIG_FILE="${XDG_CONFIG_HOME:-$HOME/.config}/hakimi-pet/config.toml"
typeset -g _HAKIMI_LAST_CMD=""
typeset -g _HAKIMI_LAST_FAIL_CMD=""
typeset -g _HAKIMI_LAST_FAIL_CODE=0
typeset -g _HAKIMI_LAST_FAIL_PWD=""
typeset -g _HAKIMI_CMD_START=0
typeset -g _HAKIMI_FAIL_STREAK=0
typeset -g _HAKIMI_LAST_FAIL_TIME=0
typeset -g _HAKIMI_CFG_MTIME=""
typeset -g _HAKIMI_CACHED_LANG=""

_hakimi_normalize_lang() {
    local spec="${1:l}"
    spec="${spec//_/-}"
    if [[ "$spec" == zh-tw* || "$spec" == zh-hk* || "$spec" == zh-hant* ]]; then
        REPLY="zh-TW"
    elif [[ "$spec" == zh* ]]; then
        REPLY="zh-CN"
    elif [[ "$spec" == ja* ]]; then
        REPLY="ja"
    elif [[ "$spec" == en* ]]; then
        REPLY="en"
    else
        REPLY="zh-CN"
    fi
}

# 零 fork 语言解析：结果写入 REPLY
_hakimi_resolve_lang() {
    local spec="${HAKIMI_LANG:-}"
    if [[ -n "$spec" && "$spec" != "auto" ]]; then
        _hakimi_normalize_lang "$spec"
        return
    fi

    if [[ -z "$spec" && -r "$_HAKIMI_CONFIG_FILE" ]]; then
        local -a st
        local mtime=""
        local cfg_spec=""
        if (( $+builtins[zstat] )) && zstat -A st +mtime "$_HAKIMI_CONFIG_FILE" 2>/dev/null; then
            mtime="${st[1]}"
            if [[ -n "$mtime" && "$mtime" == "$_HAKIMI_CFG_MTIME" && -n "$_HAKIMI_CACHED_SPEC" ]]; then
                cfg_spec="$_HAKIMI_CACHED_SPEC"
            fi
        fi

        if [[ -z "$cfg_spec" ]]; then
            local line
            while IFS= read -r line; do
                if [[ "$line" =~ '^[[:space:]]*language[[:space:]]*=[[:space:]]*"([^"]+)"' ]]; then
                    cfg_spec="${match[1]}"
                    break
                fi
            done < "$_HAKIMI_CONFIG_FILE"
            [[ -z "$cfg_spec" ]] && cfg_spec="auto"
            if [[ -n "$mtime" ]]; then
                _HAKIMI_CFG_MTIME="$mtime"
                _HAKIMI_CACHED_SPEC="$cfg_spec"
            fi
        fi
        spec="$cfg_spec"
        [[ -z "$spec" || "$spec" == "auto" ]] && spec="${LC_ALL:-${LC_MESSAGES:-${LANG:-zh-CN}}}"
        _hakimi_normalize_lang "$spec"
        return
    fi

    [[ -z "$spec" || "$spec" == "auto" ]] && spec="${LC_ALL:-${LC_MESSAGES:-${LANG:-zh-CN}}}"
    _hakimi_normalize_lang "$spec"
}

hakimi-roast() {
    _hakimi_resolve_lang
    local lang="$REPLY"
    case "$1" in
        off|disable)
            mkdir -p "${_HAKIMI_ROAST_FLAG:h}"
            : > "$_HAKIMI_ROAST_FLAG"
            case "$lang" in
                en) print -P "%F{141}🐾 [Hakimi]%f Fine, terminal roasts muted, nya." ;;
                ja) print -P "%F{141}🐾 [ハキミ]%f はいはい、ツッコミは黙るにゃ。" ;;
                zh-TW) print -P "%F{141}🐾 [哈基米]%f 行行行，本貓閉嘴就是了，喵。" ;;
                *) print -P "%F{141}🐾 [哈基米]%f 行行行，本猫闭嘴就是了，喵。" ;;
            esac
            ;;
        on|enable)
            rm -f "$_HAKIMI_ROAST_FLAG"
            case "$lang" in
                en) print -P "%F{141}🐾 [Hakimi]%f Roast module back online — watch your typos, nya!" ;;
                ja) print -P "%F{141}🐾 [ハキミ]%f ツッコミ機能復活！ミスったら笑うにゃ！" ;;
                zh-TW) print -P "%F{141}🐾 [哈基米]%f 智能嘲諷模組重新上線，敲錯指令等著挨罵吧，喵！" ;;
                *) print -P "%F{141}🐾 [哈基米]%f 智能嘲讽模块重新上线，敲错命令等着精准挨骂吧，喵！" ;;
            esac
            ;;
        status|"")
            if [[ -f "$_HAKIMI_ROAST_FLAG" ]]; then
                case "$lang" in
                    en) print -P "%F{141}🐾 [Hakimi]%f Terminal roast: paused (run 'hakimi-roast on')" ;;
                    ja) print -P "%F{141}🐾 [ハキミ]%f 端末ツッコミ：停止中（hakimi-roast on で再開）" ;;
                    zh-TW) print -P "%F{141}🐾 [哈基米]%f 終端翻車嘲諷：已暫停（輸入 hakimi-roast on 開啟）" ;;
                    *) print -P "%F{141}🐾 [哈基米]%f 终端翻车嘲讽：已暂停（输入 hakimi-roast on 开启）" ;;
                esac
            else
                case "$lang" in
                    en) print -P "%F{141}🐾 [Hakimi]%f Terminal roast: active (run 'hakimi-roast off' to mute)" ;;
                    ja) print -P "%F{141}🐾 [ハキミ]%f 端末ツッコミ：監視中（hakimi-roast off で停止）" ;;
                    zh-TW) print -P "%F{141}🐾 [哈基米]%f 終端翻車嘲諷：智能監工中（輸入 hakimi-roast off 暫停）" ;;
                    *) print -P "%F{141}🐾 [哈基米]%f 终端翻车嘲讽：智能监工中（输入 hakimi-roast off 暂停）" ;;
                esac
            fi
            ;;
        *)
            echo "Usage: hakimi-roast [on|off|status]"
            ;;
    esac
}

_hakimi_poke_pet() {
    local sock=""
    if [[ -n "${XDG_RUNTIME_DIR:-}" && -S "${XDG_RUNTIME_DIR}/hakimi_pet_${UID}.sock" ]]; then
        sock="${XDG_RUNTIME_DIR}/hakimi_pet_${UID}.sock"
    elif [[ -S "/tmp/hakimi_pet_${UID}.sock" ]]; then
        sock="/tmp/hakimi_pet_${UID}.sock"
    else
        return 0
    fi
    local msg="$1"
    local mood="${2:-stare}"
    local dur="${3:-6}"
    local err_cmd="${4:-}"
    local err_code="${5:-}"
    local err_cwd="${6:-}"
    local err_detail="${7:-}"
    if (( $+commands[hakimi-pet] )); then
        if [[ -n "$err_cmd" ]]; then
            local -a say_args=(
                say
                --err-cmd "$err_cmd"
                --err-code "${err_code:-1}"
                --err-cwd "${err_cwd:-$PWD}"
            )
            [[ -n "$err_detail" ]] && say_args+=(--err-detail "$err_detail")
            say_args+=(-- "$msg" "$mood" "$dur")
            hakimi-pet "${say_args[@]}" >/dev/null 2>&1 &!
        else
            hakimi-pet say -- "$msg" "$mood" "$dur" >/dev/null 2>&1 &!
        fi
    fi
}

# 零 fork 展开单个引号/~ 路径，写入 REPLY（禁用危险通配展开）
_hakimi_expand_path_arg() {
    local arg="${(Q)1}"
    if [[ "$arg" == "~" ]]; then
        REPLY="$HOME"
    elif [[ "$arg" == "~/"* ]]; then
        REPLY="${HOME}/${arg#\~/}"
    else
        REPLY="$arg"
    fi
}

# 零 fork 剥离环境变量与常见包装前缀，修改外部 words 数组并将 raw_cmd 写入 REPLY
_hakimi_strip_prefixes() {
    local raw_cmd=0
    local tok
    while (( ${#words} > 0 )); do
        tok="${(Q)words[1]}"
        if [[ "$tok" =~ '^[A-Za-z_][A-Za-z0-9_]*=' ]]; then
            words=("${words[@]:1}")
        elif [[ "$tok" == (time|noglob|exec|doas|prime-run|gamemoderun|mangohud|proxychains|proxychains4) ]]; then
            words=("${words[@]:1}")
        elif [[ "$tok" == (command|builtin|nocorrect) ]]; then
            raw_cmd=1
            words=("${words[@]:1}")
            [[ "$tok" == "command" && "${words[1]:-}" == "-p" ]] && words=("${words[@]:1}")
        elif [[ "$tok" == "env" ]]; then
            words=("${words[@]:1}")
            while (( ${#words} > 0 )); do
                if [[ "${words[1]}" == (-u|-C|--unset) ]]; then
                    (( ${#words} >= 2 )) && words=("${words[@]:2}") || words=()
                elif [[ "${words[1]}" =~ '^(-|[A-Za-z_][A-Za-z0-9_]*=)' ]]; then
                    words=("${words[@]:1}")
                else
                    break
                fi
            done
        elif [[ "$tok" == "timeout" ]]; then
            words=("${words[@]:1}")
            while (( ${#words} > 0 )) && [[ "${words[1]}" == -* ]]; do
                if [[ "${words[1]}" == (-k|-s|--kill-after|--signal) ]]; then
                    (( ${#words} >= 2 )) && words=("${words[@]:2}") || words=()
                else
                    words=("${words[@]:1}")
                fi
            done
            [[ -n "${words[1]:-}" && "${words[1]}" =~ '^[0-9]+([.][0-9]+)?[smhd]?$' ]] && words=("${words[@]:1}")
        elif [[ "$tok" == (nice|ionice|strace) ]]; then
            words=("${words[@]:1}")
            while (( ${#words} > 0 )) && [[ "${words[1]}" == -* ]]; do
                if [[ "${words[1]}" == (-n|-c|-p|-e|-o|-u|-s|-P) ]]; then
                    (( ${#words} >= 2 )) && words=("${words[@]:2}") || words=()
                else
                    words=("${words[@]:1}")
                fi
            done
        else
            break
        fi
    done
    REPLY="$raw_cmd"
}

# 零 fork exit 127 拼写纠错建议，写入 REPLY（无匹配则置空）
_hakimi_suggest_cmd() {
    local bad="$1"
    REPLY=""
    local cand=""

    local -A common_typos=(
        gti git
        "cd.." "cd .."
        sl ls
        suod sudo
        sduo sudo
        pytohn python
        pyhton python
        carog cargo
        cagro cargo
        paman pacman
        pacamn pacman
        nmp npm
        mkdri mkdir
        grpe grep
        dcoker docker
        chmdo chmod
        clea clear
    )
    if (( $+common_typos[$bad] )); then
        cand="${common_typos[$bad]}"
        if [[ "$cand" == "cd .." ]] || (( $+commands[$cand] || $+builtins[$cand] || $+aliases[$cand] )); then
            REPLY="$cand"
            return
        fi
    fi

    local len=${#bad}
    (( len < 2 || len > 16 )) && return

    local i
    # 1. 相邻字符交换
    for (( i = 1; i < len; i++ )); do
        cand="${bad[1,$((i - 1))]}${bad[$((i + 1))]}${bad[$i]}${bad[$((i + 2)),$len]}"
        if (( $+commands[$cand] || $+builtins[$cand] || $+aliases[$cand] )); then
            REPLY="$cand"
            return
        fi
    done

    # 2. 单字符误敲多删
    for (( i = 1; i <= len; i++ )); do
        cand="${bad[1,$((i - 1))]}${bad[$((i + 1)),$len]}"
        if (( ${#cand} >= 2 )) && (( $+commands[$cand] || $+builtins[$cand] || $+aliases[$cand] )); then
            REPLY="$cand"
            return
        fi
    done
}

_hakimi_format_diag() {
    local lang="$1" diag="$2" exit_code="$3" w1="$4" w2="$5" extra="$6"
    case "$diag" in
        signal_segv)
            case "$lang" in
                en) REPLY="Segmentation fault (SIGSEGV / exit 139) in '${w1}' — check null pointers, FFI, or out-of-bounds memory, nya!" ;;
                ja) REPLY="「${w1}」がセグフォ（SIGSEGV / exit 139）で落ちたにゃ！ポインタやメモリ境界を確認するにゃ！" ;;
                zh-TW) REPLY="「${w1}」發生段錯誤崩潰了（SIGSEGV / exit 139），查查空指標或記憶體越界吧，喵！" ;;
                *) REPLY="「${w1}」发生段错误崩溃了（SIGSEGV / exit 139），查查空指针或内存越界吧，喵！" ;;
            esac ;;
        signal_kill)
            case "$lang" in
                en) REPLY="'${w1}' was killed (SIGKILL / exit 137) — likely OOM-killed or stopped with kill -9, nya!" ;;
                ja) REPLY="「${w1}」が強制終了（SIGKILL / exit 137）されたにゃ！メモリ不足（OOM）かもにゃ…" ;;
                zh-TW) REPLY="「${w1}」被系統強制殺掉了（SIGKILL / exit 137），八成是記憶體爆了觸發 OOM 或被 kill -9，喵！" ;;
                *) REPLY="「${w1}」被系统强制杀掉了（SIGKILL / exit 137），八成是内存爆了触发 OOM 或被 kill -9，喵！" ;;
            esac ;;
        signal_abrt)
            case "$lang" in
                en) REPLY="'${w1}' aborted (SIGABRT / exit 134) — check failed assertions or uncaught panics, nya!" ;;
                ja) REPLY="「${w1}」が異常終了（SIGABRT / exit 134）したにゃ！アサーション失敗やパニックを確認するにゃ！" ;;
                zh-TW) REPLY="「${w1}」異常中止了（SIGABRT / exit 134），檢查斷言失敗或未捕獲的 panic/異常吧，喵！" ;;
                *) REPLY="「${w1}」异常中止了（SIGABRT / exit 134），检查断言失败或未捕获的 panic/异常吧，喵！" ;;
            esac ;;
        timeout_124)
            case "$lang" in
                en) REPLY="'${w1}' timed out (exit 124) — waited until timeout cut it off, nya~" ;;
                ja) REPLY="「${w1}」がタイムアウト（exit 124）したにゃ…時間切れにゃ〜" ;;
                zh-TW) REPLY="「${w1}」超時被 timeout 掐斷了（exit 124），看看是不是卡死或網路太慢，喵~" ;;
                *) REPLY="「${w1}」超时被 timeout 掐断了（exit 124），看看是不是卡死或网络太慢，喵~" ;;
            esac ;;
        cmd_127)
            local hint=""
            if [[ -n "$extra" ]]; then
                case "$lang" in
                    en) hint=" Did you mean '${extra}'?" ;;
                    ja) hint=" もしかして「${extra}」かにゃ？" ;;
                    zh-TW) hint=" 是不是想敲「${extra}」？" ;;
                    *) hint=" 是不是想敲「${extra}」？" ;;
                esac
            fi
            case "$lang" in
                en) REPLY="'${w1}' not found (exit 127) — did a cat walk across your keyboard, nya?${hint}" ;;
                ja) REPLY="「${w1}」が見つからないにゃ（exit 127）、キーボードに猫の手生えたかにゃ？${hint}" ;;
                zh-TW) REPLY="「${w1}」壓根不存在啊（exit 127），鍵盤上長貓爪拼錯了嗎，喵？${hint}" ;;
                *) REPLY="「${w1}」压根不存在啊（exit 127），键盘上长猫爪拼错了吗，喵？${hint}" ;;
            esac ;;
        perm_denied)
            case "$lang" in
                en) REPLY="Permission denied (exit ${exit_code}) on '${w1}' — forgot sudo or chmod +x, nya?" ;;
                ja) REPLY="権限不足にゃ（exit ${exit_code}）、sudo か chmod +x 忘れたかにゃ？" ;;
                zh-TW) REPLY="權限不夠啊大佬（exit ${exit_code}），忘加 sudo 還是忘 chmod +x 了，喵？" ;;
                *) REPLY="权限不够啊大佬（exit ${exit_code}），忘加 sudo 还是忘 chmod +x 了，喵？" ;;
            esac ;;
        pacman_nosudo_aur)
            case "$lang" in
                en) REPLY="No sudo AND yay/paru live in AUR — pacman's official repos don't have them, nya!" ;;
                ja) REPLY="sudo 無しなうえ yay/paru は AUR 専売にゃ！pacman 公式リポにはないにゃ！" ;;
                zh-TW) REPLY="沒加 sudo 就算了，yay/paru 在 AUR 裡，pacman 官方源壓根沒有啊，喵！" ;;
                *) REPLY="没加 sudo 就算了，yay/paru 在 AUR 里，pacman 官方源压根没有啊，喵！" ;;
            esac ;;
        pacman_nosudo)
            case "$lang" in
                en) REPLY="Forgot sudo before pacman — Arch won't let non-root modify system packages, nya." ;;
                ja) REPLY="pacman に sudo 付け忘れてるにゃ！root 権限が必要にゃ。" ;;
                zh-TW) REPLY="忘加 sudo 啦！直接敲 pacman 改系統，Arch 可不認你不是 root，喵。" ;;
                *) REPLY="忘加 sudo 啦！直接敲 pacman 改系统，Arch 可不认你不是 root，喵。" ;;
            esac ;;
        pacman_locked)
            case "$lang" in
                en) REPLY="/var/lib/pacman/db.lck is locked! Check if another pacman/paru process is running, nya." ;;
                ja) REPLY="/var/lib/pacman/db.lck がロック中にゃ！裏で pacman が動いてないか確認するにゃ。" ;;
                zh-TW) REPLY="被 /var/lib/pacman/db.lck 鎖住了！檢查下後台是不是還有 pacman 在跑，喵。" ;;
                *) REPLY="真被 /var/lib/pacman/db.lck 锁住了！检查下后台是不是还有 pacman 在跑，喵。" ;;
            esac ;;
        pacman_aur_in_official)
            case "$lang" in
                en) REPLY="Official pacman repos don't carry yay/paru — use your installed AUR helper, nya!" ;;
                ja) REPLY="公式リポに yay/paru は無いにゃ、AUR ヘルパーを使うにゃ！" ;;
                zh-TW) REPLY="官方源裡沒有 yay/paru 啦，AUR 助手得走 AUR 或直接用 paru/yay，喵！" ;;
                *) REPLY="官方源里没有 yay/paru 啦，AUR 助手得走 AUR 或者直接用 paru/yay，喵！" ;;
            esac ;;
        pacman_err)
            case "$lang" in
                en) REPLY="pacman failed (exit ${exit_code}) — check package name, dependency conflicts, or mirror status, nya." ;;
                ja) REPLY="pacman エラーにゃ（exit ${exit_code}）— パッケージ名や依存関係を確認してにゃ。" ;;
                zh-TW) REPLY="pacman 報錯了（exit ${exit_code}），瞅瞅是包名拼錯、依賴衝突還是鏡像源超時了，喵。" ;;
                *) REPLY="pacman 报错了（exit ${exit_code}），瞅瞅是包名拼错、依赖冲突还是镜像源超时了，喵。" ;;
            esac ;;
        sudo_aur_helper)
            case "$lang" in
                en) REPLY="Never run ${extra} with sudo! AUR helpers refuse root makepkg — drop sudo and retry, nya!" ;;
                ja) REPLY="sudo 付きで ${extra} を動かさないでにゃ！root ビルド禁止にゃ、sudo を外して再実行にゃ！" ;;
                zh-TW) REPLY="別用 sudo 跑 ${extra} 啊！AUR 助手禁止直接 root 建置，去掉 sudo 重來，喵！" ;;
                *) REPLY="别用 sudo 跑 ${extra} 啊！AUR 助手禁止直接 root 构建，去掉 sudo 重来，喵！" ;;
            esac ;;
        aur_helper_err)
            case "$lang" in
                en) REPLY="${w1} failed (exit ${exit_code}) — check PKGBUILD, PGP keys, or network/proxy, nya." ;;
                ja) REPLY="${w1} が失敗したにゃ（exit ${exit_code}）— PKGBUILD・PGP鍵・通信を確認してにゃ。" ;;
                zh-TW) REPLY="${w1} 翻車了（exit ${exit_code}），檢查下 PKGBUILD 建置、PGP 金鑰或網路代理吧，喵。" ;;
                *) REPLY="${w1} 翻车了（exit ${exit_code}），检查下 PKGBUILD 构建、PGP 密钥或网络代理吧，喵。" ;;
            esac ;;
        systemctl_nosudo)
            case "$lang" in
                en) REPLY="systemctl ${w2} needs sudo (or pass --user for user services), nya." ;;
                ja) REPLY="systemctl ${w2} には sudo（ユーザーサービスなら --user）が必要にゃ。" ;;
                zh-TW) REPLY="改系統服務忘加 sudo 了吧？要是改使用者服務記得帶 --user，喵。" ;;
                *) REPLY="改系统服务忘加 sudo 了吧？要是改用户服务记得带 --user，喵。" ;;
            esac ;;
        systemctl_err)
            local jcmd="journalctl -xeu ${extra}"
            [[ -z "$extra" ]] && jcmd="journalctl -xe"
            case "$lang" in
                en) REPLY="systemctl ${w2} failed (exit ${exit_code}) — inspect logs via '${jcmd}', nya." ;;
                ja) REPLY="systemctl ${w2} 失敗にゃ（exit ${exit_code}）— '${jcmd}' でログ見るにゃ！" ;;
                zh-TW) REPLY="systemctl ${w2} 失敗了（exit ${exit_code}），快跑「${jcmd}」看看報什麼錯，喵！" ;;
                *) REPLY="systemctl ${w2} 失败了（exit ${exit_code}），快跑「${jcmd}」看看报什么错，喵！" ;;
            esac ;;
        cd_file)
            case "$lang" in
                en) REPLY="'${w2}' is a file, not a directory — can't cd into it, nya!" ;;
                ja) REPLY="「${w2}」はファイルでディレクトリじゃないにゃ、cd できないにゃ！" ;;
                zh-TW) REPLY="「${w2}」是個檔案不是目錄，cd 鑽不進去啊，喵！" ;;
                *) REPLY="「${w2}」是个文件不是目录，cd 钻不进去啊，喵！" ;;
            esac ;;
        cd_missing)
            case "$lang" in
                en) REPLY="Directory '${w2}' doesn't exist — typo or not created yet, nya?" ;;
                ja) REPLY="ディレクトリ「${w2}」が存在しないにゃ、スペルミスかにゃ？" ;;
                zh-TW) REPLY="目錄「${w2}」壓根不存在，路徑拼錯或還沒建吧，喵？" ;;
                *) REPLY="目录「${w2}」压根不存在，路径拼错或者还没建吧，喵？" ;;
            esac ;;
        rm_dir)
            case "$lang" in
                en) REPLY="Forgot -r when removing a directory? Double-check the path before running rm -r, nya!" ;;
                ja) REPLY="ディレクトリ削除に -r 付け忘れかにゃ？パスをよく確認してから消すにゃ！" ;;
                zh-TW) REPLY="刪目錄忘加 -r 了吧？不過敲 rm -r 前記得看清路徑別刪庫，喵！" ;;
                *) REPLY="删目录忘加 -r 了吧？不过敲 rm -r 前记得看清路径别删库，喵！" ;;
            esac ;;
        rm_err)
            case "$lang" in
                en) REPLY="rm failed (exit ${exit_code}) — check path or write permissions, nya." ;;
                ja) REPLY="rm 失敗にゃ（exit ${exit_code}）— パスや権限を確認してにゃ。" ;;
                zh-TW) REPLY="rm 沒刪成功（exit ${exit_code}），看看是不是路徑不對或權限不足，喵。" ;;
                *) REPLY="rm 没删成功（exit ${exit_code}），看看是不是路径不对或者权限不足，喵。" ;;
            esac ;;
        pip_pep668)
            case "$lang" in
                en) REPLY="PEP 668 protects system Python on Arch! Activate a venv/conda env instead of bare pip install, nya!" ;;
                ja) REPLY="Arch のシステム Python は PEP 668 で保護されてるにゃ！venv か conda を使ってにゃ！" ;;
                zh-TW) REPLY="Arch 系統 Python 有 PEP 668 保護，別直接裸 pip install，切個 venv/conda 吧，喵！" ;;
                *) REPLY="Arch 系统 Python 有 PEP 668 保护，别直接裸 pip install，切个 venv/conda 吧，喵！" ;;
            esac ;;
        git_not_repo)
            case "$lang" in
                en) REPLY="Not inside a Git repository — wrong directory, nya?" ;;
                ja) REPLY="ここは Git リポジトリじゃないにゃ！フォルダ間違えてないかにゃ？" ;;
                zh-TW) REPLY="這目錄壓根不是 Git 倉庫啊，跑錯資料夾了吧，喵？" ;;
                *) REPLY="这目录压根不是 Git 仓库啊，跑错文件夹了吧，喵？" ;;
            esac ;;
        git_conflict)
            case "$lang" in
                en) REPLY="Git conflict in progress (${w2})! Resolve conflict markers and stage, or run 'git ${extra} --abort', nya!" ;;
                ja) REPLY="Git コンフリクト発生中（${w2}）にゃ！解消して add するか 'git ${extra} --abort' で戻すにゃ！" ;;
                zh-TW) REPLY="Git 衝突啦（${w2}）！解完衝突記得 git add，想反悔就跑 git ${extra} --abort，喵！" ;;
                *) REPLY="Git 冲突啦（${w2}）！解完冲突记得 git add，想反悔就跑 git ${extra} --abort，喵！" ;;
            esac ;;
        git_push)
            case "$lang" in
                en) REPLY="git push rejected? Pull/rebase first instead of blindly force-pushing, nya!" ;;
                ja) REPLY="git push が弾かれたにゃ？安易に force push せずまず pull するにゃ！" ;;
                zh-TW) REPLY="git push 被拒了？先 pull 同步一下，可別隨手 force push 啊，喵！" ;;
                *) REPLY="git push 被拒了？先 pull 同步一下，可别随手 force push 啊，喵！" ;;
            esac ;;
        git_commit)
            case "$lang" in
                en) REPLY="git commit didn't go through — forgot 'git add' or nothing staged to commit, nya?" ;;
                ja) REPLY="git commit 失敗にゃ — git add 忘れか変更なしじゃないかにゃ？" ;;
                zh-TW) REPLY="git commit 沒成，是不是忘了 git add 或沒改動可提交，喵？" ;;
                *) REPLY="git commit 没成，是不是忘了 git add 或者没改动可提交，喵？" ;;
            esac ;;
        git_checkout)
            case "$lang" in
                en) REPLY="git ${w2} failed — dirty working tree blocking switch or typo in branch name, nya?" ;;
                ja) REPLY="git ${w2} 失敗にゃ — 未コミットの変更が邪魔してるかブランチ名違いかにゃ？" ;;
                zh-TW) REPLY="git ${w2} 切不過去，是不是工作區有未提交改動擋路，或分支名拼錯了，喵？" ;;
                *) REPLY="git ${w2} 切不过去，是不是工作区有未提交改动挡路，或分支名拼错了，喵？" ;;
            esac ;;
        git_clone)
            case "$lang" in
                en) REPLY="git clone failed (exit ${exit_code}) — check repo URL, proxy, or SSH keys, nya." ;;
                ja) REPLY="git clone 失敗にゃ（exit ${exit_code}）— URL・プロキシ・SSH鍵を確認してにゃ。" ;;
                zh-TW) REPLY="git clone 失敗了（exit ${exit_code}），檢查下倉庫位址、代理或 SSH 公鑰吧，喵。" ;;
                *) REPLY="git clone 失败了（exit ${exit_code}），检查下仓库地址、代理或 SSH 公钥吧，喵。" ;;
            esac ;;
        git_err)
            case "$lang" in
                en) REPLY="git ${w2} failed (exit ${exit_code}) — read the hint carefully before retrying, nya." ;;
                ja) REPLY="git ${w2} でコケたにゃ（exit ${exit_code}）、状態確認しようにゃ！" ;;
                zh-TW) REPLY="git ${w2} 報錯了（exit ${exit_code}），先看清提示再操作，喵。" ;;
                *) REPLY="git ${w2} 报错了（exit ${exit_code}），先看清提示再操作，喵。" ;;
            esac ;;
        test_fail)
            case "$lang" in
                en) REPLY="Tests failed in '${w1}' (exit ${exit_code}) — check the red assertions above, nya!" ;;
                ja) REPLY="テストが落ちたにゃ（${w1} / exit ${exit_code}）、赤い FAIL を直そにゃ！" ;;
                zh-TW) REPLY="單元測試沒跑過（${w1} / exit ${exit_code}），快抓出那條紅掉的斷言，喵！" ;;
                *) REPLY="单元测试没跑过（${w1} / exit ${exit_code}），快揪出那条红掉的断言，喵！" ;;
            esac ;;
        cargo_err)
            case "$lang" in
                en) REPLY="Rust borrow checker lecturing you again? Fix those lifetimes or types, nya~" ;;
                ja) REPLY="ボローチェッカーにお説教されたかにゃ？赤文字直そにゃ〜" ;;
                zh-TW) REPLY="借用檢查器又來教做人了？順著紅色報錯修生命週期或型別吧，喵~" ;;
                *) REPLY="借用检查器又来教做人了？顺着红色报错修生命周期或类型吧，喵~" ;;
            esac ;;
        docker_no_daemon)
            case "$lang" in
                en) REPLY="Docker daemon isn't running! Start it with 'sudo systemctl start docker', nya." ;;
                ja) REPLY="Docker デーモンが止まってるにゃ！'sudo systemctl start docker' で起動してにゃ。" ;;
                zh-TW) REPLY="Docker 守護進程還沒開呢！先跑「sudo systemctl start docker」吧，喵。" ;;
                *) REPLY="Docker 守护进程还没开呢！先跑「sudo systemctl start docker」吧，喵。" ;;
            esac ;;
        docker_perm)
            case "$lang" in
                en) REPLY="No write permission to /var/run/docker.sock — add your user to the 'docker' group or use sudo, nya." ;;
                ja) REPLY="docker.sock の権限がないにゃ — docker グループに追加するか sudo を使うにゃ。" ;;
                zh-TW) REPLY="沒權限連 docker.sock，忘了把目前使用者加進 docker 群組或忘了加 sudo 吧，喵？" ;;
                *) REPLY="没权限连 docker.sock，忘了把当前用户加进 docker 组或者忘了加 sudo 吧，喵？" ;;
            esac ;;
        docker_err)
            case "$lang" in
                en) REPLY="${w1} failed (exit ${exit_code}) — check daemon, image name, or args, nya." ;;
                ja) REPLY="${w1} エラーにゃ（exit ${exit_code}）、イメージ名やオプション確認にゃ。" ;;
                zh-TW) REPLY="${w1} 翻車了（exit ${exit_code}），看看映象檔名、參數或容器狀態對不對，喵。" ;;
                *) REPLY="${w1} 翻车了（exit ${exit_code}），看看镜像名、参数或容器状态对不对，喵。" ;;
            esac ;;
        ssh_255)
            case "$lang" in
                en) REPLY="${w1} failed to connect (exit 255) — check host, port, proxy, or SSH key/known_hosts, nya!" ;;
                ja) REPLY="${w1} に接続できないにゃ（exit 255）— ホスト・ポート・プロキシ・鍵を確認にゃ！" ;;
                zh-TW) REPLY="${w1} 根本沒連上（exit 255），檢查主機位址、連接埠、代理或 SSH 金鑰吧，喵！" ;;
                *) REPLY="${w1} 根本没连上（exit 255），检查主机地址、端口、代理或 SSH 公钥吧，喵！" ;;
            esac ;;
        ssh_remote)
            case "$lang" in
                en) REPLY="${w1} remote command or transfer failed (exit ${exit_code}), nya." ;;
                ja) REPLY="${w1} のリモートコマンドか転送が失敗したにゃ（exit ${exit_code}）。" ;;
                zh-TW) REPLY="${w1} 連上了但遠端指令或傳輸失敗（exit ${exit_code}），看看報錯吧，喵。" ;;
                *) REPLY="${w1} 连上了但远端命令或传输失败（exit ${exit_code}），看看报错吧，喵。" ;;
            esac ;;
        curl_dns)
            case "$lang" in
                en) REPLY="curl couldn't resolve host (exit 6) — check domain spelling, DNS, or VPN/proxy, nya!" ;;
                ja) REPLY="curl の DNS 解決に失敗したにゃ（exit 6）— URL かネットワーク確認にゃ！" ;;
                zh-TW) REPLY="curl 找不到主機（exit 6，DNS 解析失敗），檢查網址拼寫或開代理了沒，喵！" ;;
                *) REPLY="curl 找不到主机（exit 6，DNS 解析失败），检查网址拼写或代理吧，喵！" ;;
            esac ;;
        curl_conn)
            case "$lang" in
                en) REPLY="curl failed to connect (exit 7) — target port closed or service isn't listening, nya!" ;;
                ja) REPLY="curl 接続拒否にゃ（exit 7）— ポート閉じているかサービス停止中にゃ！" ;;
                zh-TW) REPLY="curl 連線被拒了（exit 7），目標服務沒開或連接埠不對吧，喵！" ;;
                *) REPLY="curl 连接被拒了（exit 7），目标服务没开或者端口不对吧，喵！" ;;
            esac ;;
        curl_http)
            case "$lang" in
                en) REPLY="curl got an HTTP 4xx/5xx error (exit 22) — check URL path, auth token, or server status, nya." ;;
                ja) REPLY="curl HTTP エラーにゃ（exit 22）— URL や認証トークンを確認してにゃ。" ;;
                zh-TW) REPLY="curl 回傳了 HTTP 4xx/5xx 錯誤（exit 22），檢查網址路徑、Token 或伺服器狀態吧，喵。" ;;
                *) REPLY="curl 返回了 HTTP 4xx/5xx 错误（exit 22），检查网址路径、Token 或服务端状态吧，喵。" ;;
            esac ;;
        curl_timeout)
            case "$lang" in
                en) REPLY="curl timed out (exit 28) — network too slow or firewall/proxy blocking, nya." ;;
                ja) REPLY="curl タイムアウトにゃ（exit 28）— 回線かプロキシが詰まってるにゃ。" ;;
                zh-TW) REPLY="curl 連線超時了（exit 28），網路卡住或需要掛代理了吧，喵？" ;;
                *) REPLY="curl 连接超时了（exit 28），网络卡住或需要挂代理了吧，喵？" ;;
            esac ;;
        curl_tls)
            case "$lang" in
                en) REPLY="curl TLS/SSL handshake or cert verification failed (exit ${exit_code}), nya!" ;;
                ja) REPLY="curl の TLS/SSL 証明書エラーにゃ（exit ${exit_code}）！" ;;
                zh-TW) REPLY="curl 的 TLS/SSL 憑證或交握翻車了（exit ${exit_code}），檢查時間、憑證或代理吧，喵！" ;;
                *) REPLY="curl 的 TLS/SSL 证书或握手翻车了（exit ${exit_code}），检查系统时间、证书或代理吧，喵！" ;;
            esac ;;
        net_err)
            case "$lang" in
                en) REPLY="${w1} transfer failed (exit ${exit_code}) — network, URL, or proxy acting up, nya?" ;;
                ja) REPLY="${w1} ダウンロード失敗にゃ（exit ${exit_code}）、通信環境を確認にゃ！" ;;
                zh-TW) REPLY="${w1} 拉取失敗（exit ${exit_code}），網路、DNS 或憑證鬧脾氣了吧，喵？" ;;
                *) REPLY="${w1} 拉取失败（exit ${exit_code}），网络、DNS 或证书闹脾气了吧，喵？" ;;
            esac ;;
        gh_err)
            case "$lang" in
                en) REPLY="gh ${w2} failed (exit ${exit_code}) — check 'gh auth status' or target repo/PR state, nya." ;;
                ja) REPLY="gh ${w2} 失敗にゃ（exit ${exit_code}）— 'gh auth status' や対象を確認にゃ。" ;;
                zh-TW) REPLY="GitHub CLI（gh ${w2}）報錯了（exit ${exit_code}），查查授權狀態、Tag 或 PR 狀態吧，喵。" ;;
                *) REPLY="GitHub CLI（gh ${w2}）报错了（exit ${exit_code}），查查登录态、Tag 或 PR 状态吧，喵。" ;;
            esac ;;
        niri_err)
            case "$lang" in
                en) REPLY="niri ${w2} failed (exit ${exit_code}) — check config.kdl syntax or subcommand, nya?" ;;
                ja) REPLY="niri ${w2} 失敗にゃ（exit ${exit_code}）— config.kdl の構文見直してにゃ！" ;;
                zh-TW) REPLY="niri ${w2} 沒成功（exit ${exit_code}），是不是設定檔語法或子指令敲錯了，喵？" ;;
                *) REPLY="niri ${w2} 没成功（exit ${exit_code}），是不是配置文件语法或者子命令敲错了，喵？" ;;
            esac ;;
        runtime_err)
            case "$lang" in
                en) REPLY="${w1} exited with code ${exit_code} — trace the stack above and squash that bug, nya~" ;;
                ja) REPLY="${w1} がエラー終了（exit ${exit_code}）にゃ、スタックトレース確認しようにゃ〜" ;;
                zh-TW) REPLY="${w1} 直接躺平退出了（exit ${exit_code}），快順著報錯棧抓 Bug 吧，喵~" ;;
                *) REPLY="${w1} 直接躺平退出了（exit ${exit_code}），快顺着报错栈抓 Bug 吧，喵~" ;;
            esac ;;
        *)
            local -a fallback
            case "$lang" in
                en) fallback=(
                    "'${w1}' crashed (exit ${exit_code}) — check your args and stderr, nya?"
                    "Oops, '${w1}' gave up (exit ${exit_code}) — staring at you from the corner, nya!"
                ) ;;
                ja) fallback=(
                    "「${w1}」が失敗したにゃ（exit ${exit_code}）、引数とエラー出力見るにゃ！"
                    "おっと、${w1} がコケたにゃ（exit ${exit_code}）、隅っこからじーっと見てるにゃ！"
                ) ;;
                zh-TW) fallback=(
                    "「${w1}」翻車了（exit ${exit_code}），檢查下參數與報錯輸出吧，喵？"
                    "哦豁，${w1} 擺爛退出了（exit ${exit_code}），本貓先在角落盯你一眼，喵！"
                    "翻車現場喜加一（exit ${exit_code}），手速太快腦子沒跟上吧，喵？"
                ) ;;
                *) fallback=(
                    "「${w1}」翻车了（exit ${exit_code}），检查下参数和报错输出吧，喵？"
                    "哦豁，${w1} 摆烂退出了（exit ${exit_code}），本猫先在角落盯你一眼，喵！"
                    "翻车现场喜加一（exit ${exit_code}），手速太快脑子没跟上吧，喵？"
                ) ;;
            esac
            REPLY="${fallback[$(( RANDOM % ${#fallback[@]} + 1 ))]}"
            ;;
    esac
}

_hakimi_preexec() {
    _HAKIMI_LAST_CMD="$1"
    _HAKIMI_CMD_START=$SECONDS
}

_hakimi_precmd() {
    local exit_code=$?
    local cmd="$_HAKIMI_LAST_CMD"
    local elapsed=$(( SECONDS - _HAKIMI_CMD_START ))
    _HAKIMI_LAST_CMD=""

    [[ -z "$cmd" ]] && return
    [[ -f "$_HAKIMI_ROAST_FLAG" ]] && return

    _hakimi_resolve_lang
    local lang="$REPLY"

    local -a words
    words=(${(z)cmd})

    # 1. 复合命令边界：管道取末尾，常见 setup + &&/; 若首段目录存在则切入末尾主命令
    local pipe_idx=0 sep_idx=0 _wi=1
    for tok in "${words[@]}"; do
        if [[ "$tok" == "|" || "$tok" == "|&" ]]; then
            pipe_idx=$_wi
        elif [[ "$tok" == "&&" || "$tok" == ";" ]]; then
            sep_idx=$_wi
        fi
        (( _wi++ ))
    done
    if (( pipe_idx > 0 && pipe_idx < ${#words} )); then
        words=("${words[@]:$pipe_idx}")
    elif (( sep_idx > 1 && sep_idx < ${#words} )); then
        local head_w="${(Q)words[1]}"
        if [[ "$head_w" == (export|unset|mkdir|source|.) ]]; then
            words=("${words[@]:$sep_idx}")
        elif [[ "$head_w" == "cd" ]]; then
            if [[ "${words[2]}" == "&&" || "${words[2]}" == ";" ]]; then
                words=("${words[@]:$sep_idx}")
            else
                _hakimi_expand_path_arg "${words[2]}"
                [[ -d "$REPLY" ]] && words=("${words[@]:$sep_idx}")
            fi
        fi
    fi

    # 2. 剥离包装前缀，并展开 1 层自定义 alias
    _hakimi_strip_prefixes
    local raw_cmd="$REPLY"
    local w1="${(Q)words[1]:-}"
    if (( ! raw_cmd )) && [[ -n "$w1" ]] && (( $+aliases[$w1] )); then
        local -a alias_words=(${(z)aliases[$w1]})
        if (( ${#alias_words} > 0 )); then
            words=("${alias_words[@]}" "${words[@]:1}")
            _hakimi_strip_prefixes
            w1="${(Q)words[1]:-}"
        fi
    fi

    [[ -z "$w1" ]] && return

    local w2="${(Q)words[2]:-}"
    local w3="${(Q)words[3]:-}"
    local last_arg="${words[-1]:-}"

    # 3. 成功返回处理：消错夸奖 & 长耗时提醒
    if (( exit_code == 0 )); then
        if (( _HAKIMI_FAIL_STREAK > 0 )); then
            _HAKIMI_FAIL_STREAK=0
            _HAKIMI_LAST_FAIL_TIME=0
            local -a praise_pool
            case "$lang" in
                en) praise_pool=("Finally passed! Guess your paws didn't slip this time, nya~" "Barely acceptable — won't laugh this time, nya." "Oh, clean fix! Good human, nya~") ;;
                ja) praise_pool=("やっと通ったにゃ！今回は手が滑らなかったにゃ〜" "まあ合格ラインにゃ、今回だけは笑わないにゃ。" "おっ、手際よく直したにゃ〜") ;;
                zh-TW) praise_pool=("總算跑通了，算你手沒抖，喵~" "勉強及格，這次不笑你了，喵。" "哦？修得還挺俐落，勉強誇你一句，喵~") ;;
                *) praise_pool=("总算跑通了，算你手没抖，喵~" "勉强及格，这次不笑你了，喵。" "哦？修得还挺利索，勉强夸你一句，喵~") ;;
            esac
            local pmsg="${praise_pool[$(( RANDOM % ${#praise_pool[@]} + 1 ))]}"
            local -a pmoods=("peace" "sparkle" "paw" "shy" "love")
            _hakimi_poke_pet "$pmsg" "${pmoods[$(( RANDOM % ${#pmoods[@]} + 1 ))]}" 4
        else
            local long_thresh=${HAKIMI_LONG_CMD_SEC:-15}
            [[ "$long_thresh" =~ '^[0-9]+$' ]] || long_thresh=15
            if (( elapsed >= long_thresh )) && [[ "$w1" != (vim|nvim|vi|nano|less|more|man|htop|btop|top|ssh|tmux|zellij|watch|ranger|yazi|lazygit|ncdu|alsamixer|codex|claude|opencode|omp|gemini|aider|fzf|tig|k9s|mc|mysql|psql|sqlite3) ]]; then
                local done_msg
                case "$lang" in
                    en) done_msg="⏱️ '${w1}' finished in ${elapsed}s — come check the results, nya!" ;;
                    ja) done_msg="⏱️「${w1}」完了にゃ（${elapsed}秒）！結果を見に戻るにゃ！" ;;
                    zh-TW) done_msg="⏱️「${w1}」跑完啦（耗時 ${elapsed}s），快回來收菜，喵！" ;;
                    *) done_msg="⏱️「${w1}」跑完啦（耗时 ${elapsed}s），快回来收菜，喵！" ;;
                esac
                local -a dmoods=("sparkle" "coffee")
                _hakimi_poke_pet "$done_msg" "${dmoods[$(( RANDOM % ${#dmoods[@]} + 1 ))]}" 6
            fi
        fi
        return
    fi

    # 4. 防误报过滤：Ctrl-C/Z、SIGPIPE、正常无匹配的 grep/rg/diff、条件测试、用户忽略列表
    (( exit_code == 130 || exit_code == 148 || exit_code == 141 )) && return
    (( exit_code == 1 )) && [[ "$w1" == (grep|egrep|fgrep|rg|diff|cmp) ]] && return
    [[ "$w1" == "test" || "$w1" == "[" || "$w1" == "[[" || "$w1" == "false" ]] && return
    [[ "$w1" == (hakimi-fix|hfix|hakimi-ask|hask) ]] && return
    if [[ -n "${HAKIMI_ROAST_IGNORE:-}" ]]; then
        local -a ignored=(${=HAKIMI_ROAST_IGNORE})
        (( ${ignored[(Ie)$w1]} )) && return
    fi

    # 记录最近一次真实失败命令，供 hakimi-fix / hfix 按需调用 LLM 排错（常规失败保持零延迟本地诊断）
    local w1_base="${w1:t}"
    local is_self_cmd=0
    if [[ "$w1_base" == "hakimi-pet" || "$w1_base" == "hakimi-pet.exe" ]]; then
        is_self_cmd=1
    else
        _HAKIMI_LAST_FAIL_CMD="$cmd"
        _HAKIMI_LAST_FAIL_CODE=$exit_code
        _HAKIMI_LAST_FAIL_PWD="$PWD"
    fi

    # 超过 120s 未再失败自动清零连错计数
    (( _HAKIMI_LAST_FAIL_TIME > 0 && SECONDS - _HAKIMI_LAST_FAIL_TIME > 120 )) && _HAKIMI_FAIL_STREAK=0
    (( _HAKIMI_FAIL_STREAK++ ))
    _HAKIMI_LAST_FAIL_TIME=$SECONDS

    # 当 w1 == sudo 时跳过参数找到真正的子命令 w2 与参数 w3
    if [[ "$w1" == "sudo" ]]; then
        local si=2
        while (( si <= ${#words} )); do
            local st="${(Q)words[$si]}"
            if [[ "$st" == (-u|-g|-C|-p|-r|-t) ]]; then
                (( si += 2 ))
            elif [[ "$st" == -* ]]; then
                (( si++ ))
            else
                break
            fi
        done
        w2="${(Q)words[$si]:-}"
        w3="${(Q)words[$((si + 1))]:-}"
    fi

    # 5. 统一诊断分派
    local mood="stare" diag="fallback" extra=""
    if (( exit_code == 127 )); then
        mood="laugh"
        diag="cmd_127"
        _hakimi_suggest_cmd "$w1"
        extra="$REPLY"
    elif (( exit_code == 139 )); then
        mood="shock"
        diag="signal_segv"
    elif (( exit_code == 137 )); then
        mood="shock"
        diag="signal_kill"
    elif (( exit_code == 134 )); then
        mood="cry"
        diag="signal_abrt"
    elif (( exit_code == 124 )); then
        mood="yawn"
        diag="timeout_124"
    elif (( exit_code == 126 || exit_code == 13 )); then
        mood="angry"
        diag="perm_denied"
    elif [[ "$w1" == "pacman" && "$cmd" != *" -Q"* && "$cmd" != *" -Ss"* && "$cmd" != *" -Si"* && "$cmd" != *" -V"* && "$cmd" != *" --help"* ]]; then
        if [[ "$cmd" == *" yay"* || "$cmd" == *" paru"* ]]; then
            mood="laugh"; diag="pacman_nosudo_aur"
        else
            mood="sweat"; diag="pacman_nosudo"
        fi
    elif [[ "$w1" == "sudo" && "$w2" == "pacman" ]]; then
        if [[ -f /var/lib/pacman/db.lck ]]; then
            mood="sweat"; diag="pacman_locked"
        elif [[ "$cmd" == *" yay"* || "$cmd" == *" paru"* ]]; then
            mood="sweat"; diag="pacman_aur_in_official"
        else
            mood="stare"; diag="pacman_err"
        fi
    elif [[ "$w1" == "sudo" && ( "$w2" == "paru" || "$w2" == "yay" ) ]]; then
        mood="shock"; diag="sudo_aur_helper"; extra="$w2"
    elif [[ "$w1" == (paru|yay) ]]; then
        if [[ -f /var/lib/pacman/db.lck ]]; then
            mood="sweat"; diag="pacman_locked"
        else
            mood="sweat"; diag="aur_helper_err"
        fi
    elif [[ "$w1" == "systemctl" || ( "$w1" == "sudo" && "$w2" == "systemctl" ) ]]; then
        local sc_verb="$w2" sc_unit="$w3" is_user=0 has_sudo=0
        [[ "$w1" == "sudo" ]] && { has_sudo=1; sc_verb="$w3"; }
        local _idx=1
        for tok in "${words[@]}"; do
            [[ "$tok" == "--user" ]] && is_user=1
            if (( _idx > 1 )) && [[ "$tok" != -* && "$tok" != "systemctl" && "$tok" != "sudo" ]]; then
                if [[ "$tok" == (start|stop|restart|reload|enable|disable|mask|unmask|status|cat) ]]; then
                    sc_verb="$tok"
                    sc_unit=""
                elif [[ -z "$sc_unit" && -n "$sc_verb" ]]; then
                    sc_unit="${(Q)tok}"
                fi
            fi
            (( _idx++ ))
        done
        if (( ! has_sudo && ! is_user )) && [[ "$sc_verb" == (start|stop|restart|reload|enable|disable|mask|unmask) ]]; then
            mood="sweat"; diag="systemctl_nosudo"; w2="$sc_verb"
        else
            mood="sweat"; diag="systemctl_err"; w2="$sc_verb"
            if [[ -n "$sc_unit" ]]; then
                (( is_user )) && extra="--user -xeu ${sc_unit}" || extra="$sc_unit"
            fi
        fi
    elif [[ "$w1" == "cd" && -n "$w2" ]]; then
        mood="sweat"
        _hakimi_expand_path_arg "$w2"
        if [[ -f "$REPLY" ]]; then
            diag="cd_file"
        else
            diag="cd_missing"
        fi
    elif [[ "$w1" == "rm" ]]; then
        local rm_has_recursive=0
        local _rm_tok
        for _rm_tok in "${words[@]:1}"; do
            _rm_tok="${(Q)_rm_tok}"
            [[ "$_rm_tok" == "--" ]] && break
            if [[ "$_rm_tok" == "--recursive" || "$_rm_tok" =~ '^-[a-zA-Z]*[rR][a-zA-Z]*$' ]]; then
                rm_has_recursive=1
                break
            fi
        done
        _hakimi_expand_path_arg "$last_arg"
        if (( ! rm_has_recursive )) && [[ -n "$REPLY" && -d "$REPLY" ]]; then
            mood="shock"; diag="rm_dir"
        else
            mood="stare"; diag="rm_err"
        fi
    elif [[ ( "$w1" == "pip" || "$w1" == "pip3" ) && "$w2" == "install" && -z "$VIRTUAL_ENV" && -z "$CONDA_DEFAULT_ENV" && "$cmd" != *"--break-system-packages"* ]]; then
        mood="sweat"; diag="pip_pep668"
    elif [[ "$w1" == "git" ]]; then
        local git_dir=""
        if ! git_dir="$(git rev-parse --git-dir 2>/dev/null)"; then
            mood="sweat"; diag="git_not_repo"
        elif [[ "$w2" == (pull|merge|rebase|cherry-pick) ]] && [[ -f "${git_dir}/MERGE_HEAD" || -d "${git_dir}/rebase-merge" || -d "${git_dir}/rebase-apply" || -f "${git_dir}/CHERRY_PICK_HEAD" ]]; then
            mood="shock"; diag="git_conflict"
            if [[ -f "${git_dir}/MERGE_HEAD" ]]; then
                extra="merge"
            elif [[ -f "${git_dir}/CHERRY_PICK_HEAD" ]]; then
                extra="cherry-pick"
            else
                extra="rebase"
            fi
        elif [[ "$w2" == "push" ]]; then
            mood="sweat"; diag="git_push"
        elif [[ "$w2" == "commit" ]]; then
            mood="think"; diag="git_commit"
        elif [[ "$w2" == (checkout|switch) ]]; then
            mood="think"; diag="git_checkout"
        elif [[ "$w2" == "clone" ]]; then
            mood="sweat"; diag="git_clone"
        else
            mood="sweat"; diag="git_err"
        fi
    elif [[ ( "$w1" == "cargo" && "$w2" == "test" ) || ( "$w1" == "go" && "$w2" == "test" ) || "$w1" == (pytest|vitest|jest) ]]; then
        local -a tmoods=("cry" "think")
        mood="${tmoods[$(( RANDOM % ${#tmoods[@]} + 1 ))]}"
        diag="test_fail"
    elif [[ "$w1" == (cargo|rustc) ]]; then
        mood="sweat"; diag="cargo_err"
    elif [[ "$w1" == (docker|podman) ]]; then
        if [[ "$w1" == "docker" && ! -S /var/run/docker.sock ]]; then
            mood="sweat"; diag="docker_no_daemon"
        elif [[ "$w1" == "docker" && ! -w /var/run/docker.sock ]]; then
            mood="sweat"; diag="docker_perm"
        else
            mood="sweat"; diag="docker_err"
        fi
    elif [[ "$w1" == (ssh|scp|rsync) ]]; then
        if (( exit_code == 255 )); then
            mood="sweat"; diag="ssh_255"
        else
            mood="think"; diag="ssh_remote"
        fi
    elif [[ "$w1" == "curl" ]]; then
        mood="sweat"
        case "$exit_code" in
            6) diag="curl_dns" ;;
            7) diag="curl_conn" ;;
            22) diag="curl_http" ;;
            28) diag="curl_timeout" ;;
            35|60) diag="curl_tls" ;;
            *) diag="net_err" ;;
        esac
    elif [[ "$w1" == "wget" ]]; then
        mood="sweat"; diag="net_err"
    elif [[ "$w1" == "gh" ]]; then
        mood="sweat"; diag="gh_err"
    elif [[ "$w1" == "niri" ]]; then
        mood="stare"; diag="niri_err"
    elif [[ "$w1" == (python|python3|go|zig|gcc|g++|make|cmake|just|node|pnpm|npm|bun|uv|ffmpeg) ]]; then
        mood="stare"; diag="runtime_err"
    else
        local -a fmoods=("stare" "cry" "think")
        mood="${fmoods[$(( RANDOM % ${#fmoods[@]} + 1 ))]}"
        diag="fallback"
    fi

    _hakimi_format_diag "$lang" "$diag" "$exit_code" "$w1" "$w2" "$extra"
    local msg="$REPLY"

    if (( _HAKIMI_FAIL_STREAK >= 3 )); then
        mood="angry"
        case "$lang" in
            en) msg="${_HAKIMI_FAIL_STREAK} fails in a row! ${msg}" ;;
            ja) msg="${_HAKIMI_FAIL_STREAK}連続失敗にゃ！${msg}" ;;
            zh-TW) msg="連著翻車 ${_HAKIMI_FAIL_STREAK} 次了！${msg}" ;;
            *) msg="连着翻车 ${_HAKIMI_FAIL_STREAK} 次了！${msg}" ;;
        esac
    fi

    local prefix="🐾 [哈基米]" poke_prefix="终端翻车："
    case "$lang" in
        en) prefix="🐾 [Hakimi]"; poke_prefix="Terminal oops: " ;;
        ja) prefix="🐾 [ハキミ]"; poke_prefix="端末ミス：" ;;
        zh-TW) prefix="🐾 [哈基米]"; poke_prefix="終端翻車：" ;;
    esac

    print -Pr -- "%F{213}${prefix}%f %F{159}${msg//\%/%%}%f"
    if (( is_self_cmd )); then
        _hakimi_poke_pet "${poke_prefix}${msg}" "$mood" 10 "" 1 "" ""
    else
        _hakimi_poke_pet "${poke_prefix}${msg}" "$mood" 10 \
            "${_HAKIMI_LAST_FAIL_CMD:-}" \
            "${_HAKIMI_LAST_FAIL_CODE:-1}" \
            "${_HAKIMI_LAST_FAIL_PWD:-$PWD}" \
            "$msg"
    fi
}

# 按需 AI 排错：针对最近一条失败命令（或管道传入报错日志）请求 LLM
hakimi-fix() {
    _hakimi_resolve_lang
    local lang="$REPLY"
    if (( ! $+commands[hakimi-pet] )); then
        print -P "%F{213}🐾 [Hakimi]%f hakimi-pet not found in PATH."
        return 1
    fi
    if [[ -t 0 && -z "$_HAKIMI_LAST_FAIL_CMD" && $# -eq 0 ]]; then
        case "$lang" in
            en) print -P "%F{141}🐾 [Hakimi]%f No recent failed command recorded yet, nya~" ;;
            ja) print -P "%F{141}🐾 [ハキミ]%f まだ直近の失敗コマンドがないにゃ〜" ;;
            zh-TW) print -P "%F{141}🐾 [哈基米]%f 最近還沒有記錄到翻車指令喔，喵~" ;;
            *) print -P "%F{141}🐾 [哈基米]%f 最近还没有记录到翻车命令哦，喵~" ;;
        esac
        return 0
    fi
    if [[ ! -t 0 ]]; then
        command hakimi-pet diagnose \
            --cmd "" \
            --exit-code 1 \
            --cwd "$PWD" \
            "$@"
    else
        command hakimi-pet diagnose \
            --cmd "${_HAKIMI_LAST_FAIL_CMD}" \
            --exit-code "${_HAKIMI_LAST_FAIL_CODE:-1}" \
            --cwd "${_HAKIMI_LAST_FAIL_PWD:-$PWD}" \
            "$@"
    fi
}

# 按需向哈基米 AI 提问
hakimi-ask() {
    if (( ! $+commands[hakimi-pet] )); then
        print -P "%F{213}🐾 [Hakimi]%f hakimi-pet not found in PATH."
        return 1
    fi
    command hakimi-pet ask "$@"
}

(( ! $+commands[hfix] && ! $+functions[hfix] && ! $+aliases[hfix] )) && alias hfix='hakimi-fix'
(( ! $+commands[hask] && ! $+functions[hask] && ! $+aliases[hask] )) && alias hask='hakimi-ask'

autoload -Uz add-zsh-hook
add-zsh-hook preexec _hakimi_preexec
add-zsh-hook precmd _hakimi_precmd
