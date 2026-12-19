# ~/code/hakimi-pet/zsh/hakimi-roast.zsh
# 哈基米智能终端翻车嘲讽钩子（结合命令语义 + 真实系统状态，与桌宠实时联动）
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
            print -P "%F{141}🐾 [哈基米]%f 智能嘲讽模块重新上线，敲错命令等着精准挨骂吧，喵！"
            ;;
        status|"")
            if [[ -f "$_HAKIMI_ROAST_FLAG" ]]; then
                print -P "%F{141}🐾 [哈基米]%f 终端翻车嘲讽：已暂停（输入 hakimi-roast on 开启）"
            else
                print -P "%F{141}🐾 [哈基米]%f 终端翻车嘲讽：智能监工中（输入 hakimi-roast off 暂停）"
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
                "哦？修得还挺利索，勉强夸你一句，喵~"
            )
            local pmsg="${praise_pool[$(( RANDOM % ${#praise_pool[@]} + 1 ))]}"
            local -a pmoods=("peace" "sparkle" "paw"); _hakimi_poke_pet "$pmsg" "${pmoods[$(( RANDOM % 3 + 1 ))]}" 4
        fi
        return
    fi

    # 忽略 Ctrl-C (130), Ctrl-Z (148), SIGPIPE (141)
    (( exit_code == 130 || exit_code == 148 || exit_code == 141 )) && return
    (( _HAKIMI_FAIL_STREAK++ ))

    # 拆分命令行词元（zsh 原生词法拆分，0 外部开销）
    local -a words
    words=(${(z)cmd})
    local w1="${words[1]}"
    local w2="${words[2]}"
    local last_arg="${words[-1]}"
    local mood="stare"
    local msg=""

    # 1. 命令不存在 (exit 127)
    if (( exit_code == 127 )); then
        mood="laugh"
        local -a p127=(
            "「${w1}」压根不存在啊，键盘上是长猫爪拼错了吗，喵？"
            "exit 127：系统里没装「${w1}」，先确认拼写或者装一下包吧，喵。"
        )
        msg="${p127[$(( RANDOM % ${#p127[@]} + 1 ))]}"

    # 2. 权限拒绝 (exit 126 / 13)
    elif (( exit_code == 126 || exit_code == 13 )); then
        mood="angry"
        msg="权限不够啊大佬（exit ${exit_code}），忘加 sudo 还是忘 chmod +x 了，喵？"

    # 3. pacman 没加 sudo 直接写操作
    elif [[ "$w1" == "pacman" && "$cmd" != *" -Q"* && "$cmd" != *" -Ss"* && "$cmd" != *" -Si"* && "$cmd" != *" -V"* && "$cmd" != *" --help"* ]]; then
        mood="sweat"
        if [[ "$cmd" == *" yay"* || "$cmd" == *" paru"* ]]; then
            mood="laugh"
            msg="没加 sudo 就算了，yay/paru 在 AUR 里，pacman 官方源压根没有啊，喵！"
        else
            msg="忘加 sudo 啦！直接敲 pacman 改系统，Arch 可不认你不是 root，喵。"
        fi

    # 4. sudo pacman 报错：按真实锁文件 / AUR 包名区分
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

    # 5. sudo paru / sudo yay（Arch 经典禁忌）
    elif [[ "$w1" == "sudo" && ( "$w2" == "paru" || "$w2" == "yay" ) ]]; then
        mood="shock"
        msg="别用 sudo 跑 ${w2} 啊！AUR 助手禁止直接 root 构建，去掉 sudo 重来，喵！"

    # 6. systemctl 忘加 sudo / --user
    elif [[ "$w1" == "systemctl" && "$cmd" != *"--user"* && "$w2" == (start|stop|restart|reload|enable|disable|mask|unmask) ]]; then
        mood="sweat"
        msg="改系统服务忘加 sudo 了吧？要是改用户服务记得带 --user，喵。"

    # 7. cd 失败：精准区分文件 vs 目录不存在
    elif [[ "$w1" == "cd" && -n "$w2" ]]; then
        mood="sweat"
        local target="${~w2}"
        if [[ -f "$target" ]]; then
            msg="「${w2}」是个文件不是目录，cd 钻不进去啊，喵！"
        else
            msg="目录「${w2}」压根不存在，路径拼错或者还没建吧，喵？"
        fi

    # 8. rm 删目录忘加 -r
    elif [[ "$w1" == "rm" && "$cmd" != *" -r"* && "$cmd" != *" -R"* && "$cmd" != *" -rf"* && -d "${~last_arg}" ]]; then
        mood="shock"
        msg="删目录忘加 -r 了吧？不过敲 rm -r 前记得看清路径别删库，喵！"

    # 9. Arch 下全局 pip install 撞 PEP 668
    elif [[ ( "$w1" == "pip" || "$w1" == "pip3" ) && "$w2" == "install" && -z "$VIRTUAL_ENV" && -z "$CONDA_DEFAULT_ENV" && "$cmd" != *"--break-system-packages"* ]]; then
        mood="sweat"
        msg="Arch 系统 Python 有 PEP 668 保护，别直接裸 pip install，切个 conda/venv 吧，喵！"

    # 10. git 精准诊断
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

    # 11. 编译/脚本运行报错
    elif [[ "$w1" == (python|python3|cargo|gcc|g++|make|cmake|rustc|node|pnpm|npm) ]]; then
        mood="stare"
        msg="${w1} 直接躺平退出了（exit ${exit_code}），快顺着报错栈抓 Bug 吧，喵~"

    # 12. 兜底吐槽
    else
        mood="stare"
        local -a fallback=(
            "「${w1}」翻车了（exit ${exit_code}），检查下参数和报错输出吧，喵？"
            "哦豁，${w1} 摆烂退出了（exit ${exit_code}），本猫先在角落盯你一眼，喵！"
            "翻车现场喜加一（exit ${exit_code}），手速太快脑子没跟上吧，喵？"
        )
        msg="${fallback[$(( RANDOM % ${#fallback[@]} + 1 ))]}"
    fi

    # 连续翻车 >= 3 次升级为暴怒表情
    if (( _HAKIMI_FAIL_STREAK >= 3 )); then
        mood="angry"
        msg="连着翻车 ${_HAKIMI_FAIL_STREAK} 次了！${msg}"
    fi

    print -P "%F{213}🐾 [哈基米]%f %F{159}${msg}%f"
    _hakimi_poke_pet "终端翻车：${msg}" "$mood" 7
}

autoload -Uz add-zsh-hook
add-zsh-hook preexec _hakimi_preexec
add-zsh-hook precmd _hakimi_precmd
