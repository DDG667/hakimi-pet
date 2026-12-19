# ~/code/hakimi-pet/zsh/hakimi-roast.zsh
# 哈基米终端翻车嘲讽钩子（与桌面宠实时联动）
# 关闭方式: hakimi-roast off   |   彻底移除: 删除 ~/.config/zsh/functions/hakimi-roast.zsh 软链即可

typeset -g _HAKIMI_ROAST_FLAG="${XDG_STATE_HOME:-$HOME/.local/state}/hakimi-roast.off"
typeset -g _HAKIMI_LAST_CMD=""
typeset -g _HAKIMI_FAIL_STREAK=0

hakimi-roast() {
    case "$1" in
        off|disable)
            mkdir -p "${_HAKIMI_ROAST_FLAG:h}"
            : > "$_HAKIMI_ROAST_FLAG"
            print -P "%F{141}🐾 [哈基米]%f 行行行，本猫闭嘴就是了，喵。"
            ;;
        on|enable)
            rm -f "$_HAKIMI_ROAST_FLAG"
            print -P "%F{141}🐾 [哈基米]%f 嘲讽模块重新上线，敲错命令等着挨骂吧，喵！"
            ;;
        status|"")
            if [[ -f "$_HAKIMI_ROAST_FLAG" ]]; then
                print -P "%F{141}🐾 [哈基米]%f 终端翻车嘲讽：已暂停（输入 hakimi-roast on 开启）"
            else
                print -P "%F{141}🐾 [哈基米]%f 终端翻车嘲讽：监工中（输入 hakimi-roast off 暂停）"
            fi
            ;;
        *)
            echo "用法: hakimi-roast [on|off|status]"
            ;;
    esac
}

_hakimi_poke_pet() {
    local sock="/tmp/hakimi_pet_${UID}.sock"
    [[ -S "$sock" ]] || return 0
    local msg="$1"
    local mood="${2:-stare}"
    local dur="${3:-6}"
    (
        python3 - "$sock" "$msg" "$mood" "$dur" << 'EOF' >/dev/null 2>&1
import json, socket, sys
try:
    s = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    s.settimeout(0.25)
    s.connect(sys.argv[1])
    s.sendall(json.dumps({"text": sys.argv[2], "mood": sys.argv[3], "duration": int(sys.argv[4])}).encode("utf-8"))
    s.close()
except Exception:
    pass
EOF
    ) &!
}

_hakimi_preexec() {
    _HAKIMI_LAST_CMD="$1"
}

_hakimi_precmd() {
    local exit_code=$?
    local cmd="$_HAKIMI_LAST_CMD"
    _HAKIMI_LAST_CMD=""

    [[ -z "$cmd" ]] && return
    [[ -f "$_HAKIMI_ROAST_FLAG" ]] && return

    if (( exit_code == 0 )); then
        if (( _HAKIMI_FAIL_STREAK > 0 )); then
            _HAKIMI_FAIL_STREAK=0
            local -a praise_pool=(
                "总算跑通了，算你手没抖，喵~"
                "勉强及格，这次不笑你了，喵。"
                "哦？居然修好了，挺能耐嘛，喵~"
            )
            local pmsg="${praise_pool[$(( RANDOM % ${#praise_pool[@]} + 1 ))]}"
            _hakimi_poke_pet "$pmsg" "sparkle" 4
        fi
        return
    fi

    # 忽略 Ctrl-C (130), Ctrl-Z (148), SIGPIPE (141)
    (( exit_code == 130 || exit_code == 148 || exit_code == 141 )) && return
    (( _HAKIMI_FAIL_STREAK++ ))

    local first_word="${cmd%% *}"
    local mood="stare"
    local -a pool

    if (( _HAKIMI_FAIL_STREAK >= 3 )); then
        mood="angry"
        pool=(
            "连着翻车 ${_HAKIMI_FAIL_STREAK} 次了啊喂！先把报错读完再敲行不行，喵！"
            "三连炸了！本猫头上都要冒青筋了，冷静点看日志啊，喵！"
        )
    elif (( exit_code == 127 )); then
        mood="sweat"
        pool=(
            "「${first_word}」是啥？你键盘上是长猫爪了吗，拼错了吧，喵？"
            "exit 127：命令压根不存在，Arch 仓库里都没这玩意儿，喵。"
            "手滑打错字还这么理直气壮，${first_word} 找不到啦，喵！"
        )
    elif (( exit_code == 126 || exit_code == 13 )); then
        mood="angry"
        pool=(
            "权限不够啊大佬，忘加 sudo 还是忘 chmod +x 了，喵？"
            "被系统拒之门外了呢，要不要本猫帮你敲个 sudo，喵？"
        )
    elif [[ "$first_word" == "git" ]]; then
        mood="sweat"
        pool=(
            "Git 又炸了？先别慌，千万别随手 force push 啊，喵！"
            "git 报错了，是不是又在神奇分支上写冲突了，喵？"
        )
    elif [[ "$first_word" == (pacman|paru|yay|sudo) ]]; then
        mood="sweat"
        pool=(
            "滚挂警告？包管理报错了，先看清楚输出别乱按 Y 啊，喵！"
            "Arch 滚车翻了？仔细瞅瞅是不是代理或者锁文件卡住了，喵。"
        )
    elif [[ "$first_word" == (python|python3|cargo|gcc|g++|make|cmake|rustc) ]]; then
        mood="stare"
        pool=(
            "编译/运行直接躺平了（exit ${exit_code}），快去抓 Bug 吧，喵~"
            "代码炸得挺干脆啊，本猫在屏幕角落看着你修，喵！"
        )
    else
        mood="stare"
        pool=(
            "命令翻车了（exit ${exit_code}），要不要再检查一遍参数，喵？"
            "哦豁，${first_word} 直接摆烂退出了，本猫先笑一声，喵！"
            "翻车现场喜加一（exit ${exit_code}），手速太快脑子没跟上吧，喵？"
            "报错啦！盯——（exit ${exit_code}），赶紧修好给本猫看，喵。"
        )
    fi

    local msg="${pool[$(( RANDOM % ${#pool[@]} + 1 ))]}"
    print -P "%F{213}🐾 [哈基米]%f %F{159}${msg}%f"
    _hakimi_poke_pet "终端翻车：${msg}" "$mood" 7
}

autoload -Uz add-zsh-hook
add-zsh-hook preexec _hakimi_preexec
add-zsh-hook precmd _hakimi_precmd
