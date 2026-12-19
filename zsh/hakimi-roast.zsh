# ~/code/hakimi-pet/zsh/hakimi-roast.zsh
# 哈基米智能终端翻车嘲讽 & 长耗时提醒钩子（支持 zh-CN / zh-TW / en / ja）
# 关闭方式: hakimi-roast off   |   彻底移除: 删除 ~/.config/zsh/functions/hakimi-roast.zsh 软链即可

typeset -g _HAKIMI_ROAST_FLAG="${XDG_STATE_HOME:-$HOME/.local/state}/hakimi-roast.off"
typeset -g _HAKIMI_CONFIG_FILE="${XDG_CONFIG_HOME:-$HOME/.config}/hakimi-pet/config.toml"
typeset -g _HAKIMI_LAST_CMD=""
typeset -g _HAKIMI_CMD_START=0
typeset -g _HAKIMI_FAIL_STREAK=0

_hakimi_get_lang() {
    local spec="${HAKIMI_LANG:-}"
    if [[ -z "$spec" && -r "$_HAKIMI_CONFIG_FILE" ]]; then
        local line
        while IFS= read -r line; do
            if [[ "$line" =~ '^[[:space:]]*language[[:space:]]*=[[:space:]]*"([^"]+)"' ]]; then
                spec="${match[1]}"
                break
            fi
        done < "$_HAKIMI_CONFIG_FILE"
    fi
    [[ -z "$spec" || "$spec" == "auto" ]] && spec="${LC_ALL:-${LC_MESSAGES:-${LANG:-zh-CN}}}"
    spec="${spec:l}"
    spec="${spec//_/-}"
    if [[ "$spec" == zh-tw* || "$spec" == zh-hk* || "$spec" == zh-hant* ]]; then
        print -r -- "zh-TW"
    elif [[ "$spec" == zh* ]]; then
        print -r -- "zh-CN"
    elif [[ "$spec" == ja* ]]; then
        print -r -- "ja"
    elif [[ "$spec" == en* ]]; then
        print -r -- "en"
    else
        print -r -- "zh-CN"
    fi
}

hakimi-roast() {
    local lang="$(_hakimi_get_lang)"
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
    local sock="/tmp/hakimi_pet_${UID}.sock"
    [[ -S "$sock" ]] || return 0
    local msg="$1"
    local mood="${2:-stare}"
    local dur="${3:-6}"
    if (( $+commands[hakimi-pet] )); then
        hakimi-pet say "$msg" "$mood" "$dur" >/dev/null 2>&1 &!
    fi
}

_hakimi_expand_path_arg() {
    local arg="$1"
    arg="${(Q)arg}"
    if [[ "$arg" == "~" ]]; then
        print -r -- "$HOME"
    elif [[ "$arg" == "~/"* ]]; then
        print -r -- "${HOME}/${arg#\~/}"
    else
        print -r -- "$arg"
    fi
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

    local lang="$(_hakimi_get_lang)"

    local -a words
    words=(${(z)cmd})
    while (( ${#words} > 0 )); do
        if [[ "${words[1]}" =~ '^[A-Za-z_][A-Za-z0-9_]*=' ]]; then
            words=("${words[@]:1}")
        elif [[ "${words[1]}" == (time|command|noglob|builtin|nocorrect|exec) ]]; then
            words=("${words[@]:1}")
        elif [[ "${words[1]}" == "env" ]]; then
            words=("${words[@]:1}")
            while (( ${#words} > 0 )) && [[ "${words[1]}" =~ '^(-|[A-Za-z_][A-Za-z0-9_]*=)' ]]; do
                words=("${words[@]:1}")
            done
        else
            break
        fi
    done

    local w1="${(Q)words[1]:-}"
    local w2="${(Q)words[2]:-}"
    local last_arg="${words[-1]:-}"

    if (( exit_code == 0 )); then
        if (( _HAKIMI_FAIL_STREAK > 0 )); then
            _HAKIMI_FAIL_STREAK=0
            local -a praise_pool
            case "$lang" in
                en) praise_pool=("Finally passed! Guess your paws didn't slip this time, nya~" "Barely acceptable — won't laugh this time, nya." "Oh, clean fix! Good human, nya~") ;;
                ja) praise_pool=("やっと通ったにゃ！今回は手が滑らなかったにゃ〜" "まあ合格ラインにゃ、今回だけは笑わないにゃ。" "おっ、手際よく直したにゃ〜") ;;
                zh-TW) praise_pool=("總算跑通了，算你手沒抖，喵~" "勉強及格，這次不笑你了，喵。" "哦？修得還挺俐落，勉強誇你一句，喵~") ;;
                *) praise_pool=("总算跑通了，算你手没抖，喵~" "勉强及格，这次不笑你了，喵。" "哦？修得还挺利索，勉强夸你一句，喵~") ;;
            esac
            local pmsg="${praise_pool[$(( RANDOM % ${#praise_pool[@]} + 1 ))]}"
            local -a pmoods=("peace" "sparkle" "paw")
            _hakimi_poke_pet "$pmsg" "${pmoods[$(( RANDOM % 3 + 1 ))]}" 4
        elif (( elapsed >= 15 )) && [[ -n "$w1" ]] && [[ "$w1" != (vim|nvim|vi|nano|less|more|man|htop|btop|top|ssh|tmux|zellij|watch|ranger|yazi|lazygit|ncdu|alsamixer|codex|claude) ]]; then
            local done_msg
            case "$lang" in
                en) done_msg="⏱️ '${w1}' finished in ${elapsed}s — come check the results, nya!" ;;
                ja) done_msg="⏱️「${w1}」完了にゃ（${elapsed}秒）！結果を見に戻るにゃ！" ;;
                zh-TW) done_msg="⏱️「${w1}」跑完啦（耗時 ${elapsed}s），快回來收菜，喵！" ;;
                *) done_msg="⏱️「${w1}」跑完啦（耗时 ${elapsed}s），快回来收菜，喵！" ;;
            esac
            _hakimi_poke_pet "$done_msg" "sparkle" 6
        fi
        return
    fi

    # 忽略 Ctrl-C (130), Ctrl-Z (148), SIGPIPE (141)
    (( exit_code == 130 || exit_code == 148 || exit_code == 141 )) && return
    (( _HAKIMI_FAIL_STREAK++ ))

    local mood="stare"
    local msg=""

    [[ -z "$w1" ]] && return

    if [[ "$lang" == "en" || "$lang" == "ja" ]]; then
        if (( exit_code == 127 )); then
            mood="laugh"
            if [[ "$lang" == "en" ]]; then
                msg="'${w1}' doesn't exist (exit 127) — did a cat walk across your keyboard, nya?"
            else
                msg="「${w1}」が見つからないにゃ（exit 127）、キーボードに猫の手生えたかにゃ？"
            fi
        elif (( exit_code == 126 || exit_code == 13 )); then
            mood="angry"
            if [[ "$lang" == "en" ]]; then
                msg="Permission denied (exit ${exit_code}) — forgot sudo or chmod +x, nya?"
            else
                msg="権限不足にゃ（exit ${exit_code}）、sudo か chmod +x 忘れたかにゃ？"
            fi
        elif [[ "$w1" == (cargo|rustc) ]]; then
            mood="sweat"
            if [[ "$lang" == "en" ]]; then
                msg="Borrow checker lecturing you again? Fix those lifetimes/types, nya~"
            else
                msg="ボローチェッカーにお説教されたかにゃ？赤文字直そにゃ〜"
            fi
        elif [[ "$w1" == "git" ]]; then
            mood="sweat"
            if [[ "$lang" == "en" ]]; then
                msg="git ${w2} failed (exit ${exit_code}) — check your repo/status before forcing anything, nya!"
            else
                msg="git ${w2} でコケたにゃ（exit ${exit_code}）、状態確認しようにゃ！"
            fi
        else
            mood="stare"
            if [[ "$lang" == "en" ]]; then
                msg="'${w1}' crashed (exit ${exit_code}) — check your args and stderr, nya?"
            else
                msg="「${w1}」が失敗したにゃ（exit ${exit_code}）、引数とエラー出力見るにゃ！"
            fi
        fi

        if (( _HAKIMI_FAIL_STREAK >= 3 )); then
            mood="angry"
            if [[ "$lang" == "en" ]]; then
                msg="${_HAKIMI_FAIL_STREAK} fails in a row! ${msg}"
            else
                msg="${_HAKIMI_FAIL_STREAK}連続失敗にゃ！${msg}"
            fi
        fi

        local prefix="🐾 [Hakimi]"
        [[ "$lang" == "ja" ]] && prefix="🐾 [ハキミ]"
        print -Pr -- "%F{213}${prefix}%f %F{159}${msg//\%/%%}%f"
        local poke_prefix="Terminal oops: "
        [[ "$lang" == "ja" ]] && poke_prefix="端末ミス："
        _hakimi_poke_pet "${poke_prefix}${msg}" "$mood" 7
        return
    fi

    # zh-CN / zh-TW detailed Arch + Dev diagnostics
    if (( exit_code == 127 )); then
        mood="laugh"
        local -a p127=(
            "「${w1}」压根不存在啊，键盘上是长猫爪拼错了吗，喵？"
            "exit 127：系统里没装「${w1}」，先确认拼写或者装一下包吧，喵。"
        )
        msg="${p127[$(( RANDOM % ${#p127[@]} + 1 ))]}"
    elif (( exit_code == 126 || exit_code == 13 )); then
        mood="angry"
        msg="权限不够啊大佬（exit ${exit_code}），忘加 sudo 还是忘 chmod +x 了，喵？"
    elif [[ "$w1" == "pacman" && "$cmd" != *" -Q"* && "$cmd" != *" -Ss"* && "$cmd" != *" -Si"* && "$cmd" != *" -V"* && "$cmd" != *" --help"* ]]; then
        mood="sweat"
        if [[ "$cmd" == *" yay"* || "$cmd" == *" paru"* ]]; then
            mood="laugh"
            msg="没加 sudo 就算了，yay/paru 在 AUR 里，pacman 官方源压根没有啊，喵！"
        else
            msg="忘加 sudo 啦！直接敲 pacman 改系统，Arch 可不认你不是 root，喵。"
        fi
    elif [[ "$w1" == "sudo" && "$w2" == "pacman" ]]; then
        if [[ -f /var/lib/pacman/db.lck ]]; then
            mood="sweat"
            msg="真被 /var/lib/pacman/db.lck 锁住了，检查下后台是不是还有 pacman 在跑，喵。"
        elif [[ "$cmd" == *" yay"* || "$cmd" == *" paru"* ]]; then
            mood="sweat"
            msg="官方源里没有 yay/paru 啦，AUR 助手得走 AUR 或者用已装的 paru，喵！"
        else
            mood="stare"
            msg="pacman 报错了（exit ${exit_code}），瞅瞅是包名拼错、依赖冲突还是源超时了，喵。"
        fi
    elif [[ "$w1" == "sudo" && ( "$w2" == "paru" || "$w2" == "yay" ) ]]; then
        mood="shock"
        msg="别用 sudo 跑 ${w2} 啊！AUR 助手禁止直接 root 构建，去掉 sudo 重来，喵！"
    elif [[ "$w1" == "systemctl" && "$cmd" != *"--user"* && "$w2" == (start|stop|restart|reload|enable|disable|mask|unmask) ]]; then
        mood="sweat"
        msg="改系统服务忘加 sudo 了吧？要是改用户服务记得带 --user，喵。"
    elif [[ "$w1" == "cd" && -n "$w2" ]]; then
        mood="sweat"
        local target="$(_hakimi_expand_path_arg "$w2")"
        if [[ -f "$target" ]]; then
            msg="「${w2}」是个文件不是目录，cd 钻不进去啊，喵！"
        else
            msg="目录「${w2}」压根不存在，路径拼错或者还没建吧，喵？"
        fi
    elif [[ "$w1" == "rm" && "$cmd" != *" -r"* && "$cmd" != *" -R"* && "$cmd" != *" -rf"* ]]; then
        local rm_target="$(_hakimi_expand_path_arg "$last_arg")"
        if [[ -n "$rm_target" && -d "$rm_target" ]]; then
            mood="shock"
            msg="删目录忘加 -r 了吧？不过敲 rm -r 前记得看清路径别删库，喵！"
        else
            mood="stare"
            msg="rm 没删成功（exit ${exit_code}），看看是不是路径不对或者权限不足，喵。"
        fi
    elif [[ ( "$w1" == "pip" || "$w1" == "pip3" ) && "$w2" == "install" && -z "$VIRTUAL_ENV" && -z "$CONDA_DEFAULT_ENV" && "$cmd" != *"--break-system-packages"* ]]; then
        mood="sweat"
        msg="Arch 系统 Python 有 PEP 668 保护，别直接裸 pip install，切个 conda/venv 吧，喵！"
    elif [[ "$w1" == "git" ]]; then
        if ! git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
            mood="sweat"
            msg="这目录压根不是 Git 仓库啊，跑错文件夹了吧，喵？"
        elif [[ "$w2" == "push" ]]; then
            mood="sweat"
            msg="git push 被拒了？先 pull 同步一下，可别随手 force push 啊，喵！"
        elif [[ "$w2" == "commit" ]]; then
            mood="stare"
            msg="git commit 没成，是不是忘了 git add 或者没改动可提交，喵？"
        else
            mood="sweat"
            msg="git ${w2} 报错了（exit ${exit_code}），先看清提示再操作，喵。"
        fi
    elif [[ "$w1" == (cargo|rustc) ]]; then
        mood="sweat"
        msg="借用检查器又来教做人了？顺着红色报错修生命周期或类型吧，喵~"
    elif [[ "$w1" == (docker|podman) ]]; then
        mood="sweat"
        msg="${w1} 翻车了（exit ${exit_code}），看看守护进程开了没、镜像名或者权限对不对，喵。"
    elif [[ "$w1" == "ssh" ]]; then
        mood="sweat"
        msg="ssh 连不上（exit ${exit_code}）？检查下主机地址、端口、代理或者公钥吧，喵。"
    elif [[ "$w1" == (curl|wget) ]]; then
        mood="sweat"
        msg="${w1} 拉取失败（exit ${exit_code}），网络、DNS 或证书闹脾气了吧，喵？"
    elif [[ "$w1" == "niri" ]]; then
        mood="stare"
        msg="niri ${w2} 没成功（exit ${exit_code}），是不是配置文件语法或者子命令敲错了，喵？"
    elif [[ "$w1" == (python|python3|gcc|g++|make|cmake|node|pnpm|npm|bun|uv) ]]; then
        mood="stare"
        msg="${w1} 直接躺平退出了（exit ${exit_code}），快顺着报错栈抓 Bug 吧，喵~"
    else
        mood="stare"
        local -a fallback=(
            "「${w1}」翻车了（exit ${exit_code}），检查下参数和报错输出吧，喵？"
            "哦豁，${w1} 摆烂退出了（exit ${exit_code}），本猫先在角落盯你一眼，喵！"
            "翻车现场喜加一（exit ${exit_code}），手速太快脑子没跟上吧，喵？"
        )
        msg="${fallback[$(( RANDOM % ${#fallback[@]} + 1 ))]}"
    fi

    if (( _HAKIMI_FAIL_STREAK >= 3 )); then
        mood="angry"
        msg="连着翻车 ${_HAKIMI_FAIL_STREAK} 次了！${msg}"
    fi

    print -Pr -- "%F{213}🐾 [哈基米]%f %F{159}${msg//\%/%%}%f"
    _hakimi_poke_pet "终端翻车：${msg}" "$mood" 7
}

autoload -Uz add-zsh-hook
add-zsh-hook preexec _hakimi_preexec
add-zsh-hook precmd _hakimi_precmd
