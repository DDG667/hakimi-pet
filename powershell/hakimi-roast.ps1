# powershell/hakimi-roast.ps1
# 哈基米 Windows PowerShell 终端翻车嘲讽钩子（支持 zh-CN / zh-TW / en / ja）
# 加载方式: 在 $PROFILE 中 `. "path\to\hakimi-roast.ps1"`
# 开关方式: hakimi-roast on | off | status

$script:HakimiStateDir = if ($env:LOCALAPPDATA) { Join-Path $env:LOCALAPPDATA "hakimi-pet" } else { $HOME }
$script:HakimiRoastFlag = Join-Path $script:HakimiStateDir "hakimi-roast.off"
$script:HakimiConfigFile = Join-Path $script:HakimiStateDir "config.toml"
$script:HakimiFailStreak = 0
$script:HakimiLastFailAt = [DateTime]::MinValue
$script:HakimiLastFailCmd = ""
$script:HakimiLastFailCode = 1
$script:HakimiLastFailPwd = ""

function Get-HakimiLang {
    $spec = $env:HAKIMI_LANG
    if ([string]::IsNullOrWhiteSpace($spec) -and (Test-Path $script:HakimiConfigFile)) {
        $line = Get-Content $script:HakimiConfigFile -ErrorAction SilentlyContinue | Where-Object { $_ -match '^\s*language\s*=\s*"([^"]+)"' } | Select-Object -First 1
        if ($line -and $Matches[1]) { $spec = $Matches[1] }
    }
    if ([string]::IsNullOrWhiteSpace($spec) -or $spec -eq "auto") {
        $spec = [System.Globalization.CultureInfo]::CurrentUICulture.Name
    }
    $s = $spec.ToLower().Replace("_", "-")
    if ($s.StartsWith("zh-tw") -or $s.StartsWith("zh-hk") -or $s.StartsWith("zh-hant")) { return "zh-TW" }
    if ($s.StartsWith("zh")) { return "zh-CN" }
    if ($s.StartsWith("ja")) { return "ja" }
    if ($s.StartsWith("en")) { return "en" }
    return "en"
}

function hakimi-roast {
    param([string]$Action = "status")
    $lang = Get-HakimiLang
    switch ($Action) {
        { $_ -in "off", "disable" } {
            New-Item -ItemType Directory -Force -Path $script:HakimiStateDir | Out-Null
            New-Item -ItemType File -Force -Path $script:HakimiRoastFlag | Out-Null
            if ($lang -eq "en") { Write-Host "🐾 [Hakimi] Terminal roasts muted, nya." -ForegroundColor Magenta }
            elseif ($lang -eq "ja") { Write-Host "🐾 [ハキミ] ツッコミは黙るにゃ。" -ForegroundColor Magenta }
            else { Write-Host "🐾 [哈基米] 行行行，本猫闭嘴就是了，喵。" -ForegroundColor Magenta }
        }
        { $_ -in "on", "enable" } {
            Remove-Item -Force -ErrorAction SilentlyContinue $script:HakimiRoastFlag
            if ($lang -eq "en") { Write-Host "🐾 [Hakimi] Terminal roast back online, nya!" -ForegroundColor Magenta }
            elseif ($lang -eq "ja") { Write-Host "🐾 [ハキミ] ツッコミ機能復活にゃ！" -ForegroundColor Magenta }
            else { Write-Host "🐾 [哈基米] 智能嘲讽模块重新上线，敲错命令等着精准挨骂吧，喵！" -ForegroundColor Magenta }
        }
        default {
            if (Test-Path $script:HakimiRoastFlag) {
                Write-Host "🐾 [Hakimi] Roast: paused ($lang)" -ForegroundColor Magenta
            } else {
                Write-Host "🐾 [Hakimi] Roast: active ($lang)" -ForegroundColor Magenta
            }
        }
    }
}

function Invoke-HakimiPoke {
    param(
        [string]$Text,
        [string]$Mood = "stare",
        [int]$Duration = 6,
        [string]$ErrCmd = "",
        [int]$ErrCode = 1,
        [string]$ErrCwd = "",
        [string]$ErrDetail = ""
    )
    $exe = Get-Command hakimi-pet -ErrorAction SilentlyContinue
    if (-not $exe) { return }
    $rawArgs = [System.Collections.Generic.List[string]]::new()
    $rawArgs.Add("say")
    if ($ErrCmd) {
        $rawArgs.Add("--err-cmd"); $rawArgs.Add($ErrCmd)
        $rawArgs.Add("--err-code"); $rawArgs.Add("$ErrCode")
        if ($ErrCwd) { $rawArgs.Add("--err-cwd"); $rawArgs.Add($ErrCwd) }
        if ($ErrDetail) { $rawArgs.Add("--err-detail"); $rawArgs.Add($ErrDetail) }
    }
    $rawArgs.Add("--")
    $rawArgs.Add($Text)
    $rawArgs.Add($Mood)
    $rawArgs.Add("$Duration")
    $quoted = ($rawArgs | ForEach-Object {
        $escaped = $_ -replace '(\\*)"', '$1$1\"'
        $escaped = $escaped -replace '(\\+)$', '$1$1'
        '"' + $escaped + '"'
    }) -join ' '
    Start-Process -FilePath $exe.Source -ArgumentList $quoted -WindowStyle Hidden -ErrorAction SilentlyContinue | Out-Null
}

if (-not $global:_HakimiPromptInstalled) {
    $global:_HakimiOriginalPrompt = $function:prompt
    $global:_HakimiPromptInstalled = $true
}
$script:HakimiLastHistId = -1

function global:prompt {
    $ok = $?
    $code = $LASTEXITCODE
    if (-not (Test-Path $script:HakimiRoastFlag)) {
        $lang = Get-HakimiLang
        $hist = Get-History -Count 1 -ErrorAction SilentlyContinue
        $isNewCmd = $null -ne $hist -and $hist.Id -ne $script:HakimiLastHistId
        if ($isNewCmd) {
            $script:HakimiLastHistId = $hist.Id
        }
        $nativeFailed = $false
        if ($ok -and $isNewCmd -and $null -ne $code -and $code -ne 0) {
            $firstTok = ($hist.CommandLine.Trim() -split '\s+')[0]
            if ($firstTok) {
                $cmdInfo = Get-Command $firstTok -ErrorAction SilentlyContinue
                if ($cmdInfo -and $cmdInfo.CommandType -eq 'Application') {
                    $nativeFailed = $true
                }
            }
        }
        if ($ok -and -not $nativeFailed) {
            if ($isNewCmd -and $script:HakimiFailStreak -gt 0) {
                $script:HakimiFailStreak = 0
                $script:HakimiLastFailAt = [DateTime]::MinValue
                $praise = switch ($lang) {
                    "en" { @("Finally passed, nya~", "Clean fix, good human, nya~") | Get-Random }
                    "ja" { @("やっと通ったにゃ〜", "ナイス修正にゃ〜") | Get-Random }
                    default { @("总算跑通了，算你手没抖，喵~", "勉强及格，这次不笑你了，喵。") | Get-Random }
                }
                $pmood = @("peace", "sparkle", "paw", "shy", "love") | Get-Random
                Invoke-HakimiPoke -Text $praise -Mood $pmood -Duration 4
            }
            $longThresh = 15
            if ($env:HAKIMI_LONG_CMD_SEC -match '^\d+$') { $longThresh = [int]$env:HAKIMI_LONG_CMD_SEC }
            if (-not $isNewCmd -or -not $hist) { }
            elseif ($hist.StartExecutionTime -and $hist.EndExecutionTime) {
                $elapsed = [int]($hist.EndExecutionTime - $hist.StartExecutionTime).TotalSeconds
                $cmdW1 = ($hist.CommandLine.Trim() -split '\s+')[0]
                if ($elapsed -ge $longThresh -and $cmdW1 -and $cmdW1 -notmatch '^(vim|nvim|vi|nano|less|more|ssh|fzf|claude|codex|opencode|omp|aider)$') {
                    $doneText = switch ($lang) {
                        "en" { "⏱️ '$cmdW1' finished in ${elapsed}s, nya!" }
                        "ja" { "⏱️「$cmdW1」完了にゃ（${elapsed}秒）！" }
                        "zh-TW" { "⏱️「$cmdW1」跑完啦（耗時 ${elapsed}s），快回來收菜，喵！" }
                        default { "⏱️「$cmdW1」跑完啦（耗时 ${elapsed}s），快回来收菜，喵！" }
                    }
                    $dmood = @("sparkle", "coffee") | Get-Random
                    Invoke-HakimiPoke -Text $doneText -Mood $dmood -Duration 6
                }
            }
        } elseif ($isNewCmd -and $hist) {
            $cmdLine = $hist.CommandLine.Trim()
            $parts = $cmdLine -split '\s+'
            $w1 = if ($parts.Count -ge 1) { $parts[0] } else { "" }
            if ($w1 -match '^(hakimi-fix|hfix|hakimi-ask|hask)$') {
                if ($global:_HakimiOriginalPrompt) { return & $global:_HakimiOriginalPrompt }
                return "PS $($executionContext.SessionState.Path.CurrentLocation)$('>' * ($nestedPromptLevel + 1)) "
            }
            if ($script:HakimiLastFailAt -ne [DateTime]::MinValue -and (([DateTime]::UtcNow - $script:HakimiLastFailAt).TotalSeconds -gt 120)) {
                $script:HakimiFailStreak = 0
            }
            $script:HakimiFailStreak++
            $script:HakimiLastFailAt = [DateTime]::UtcNow
            $w1Base = [System.IO.Path]::GetFileNameWithoutExtension($w1)
            $isSelfCmd = $w1Base -ieq "hakimi-pet"
            if (-not $isSelfCmd) {
                $script:HakimiLastFailCmd = $cmdLine
                $script:HakimiLastFailCode = if ($null -ne $code) { [int]$code } else { 1 }
                $script:HakimiLastFailPwd = (Get-Location).Path
            }
            $w2 = if ($parts.Count -ge 2) { $parts[1] } else { "" }
            $mood = "stare"
            $msg = if ($lang -eq "en") {
                if ($w1 -eq "cargo" -and $w2 -eq "test") { $mood = "cry"; "cargo test failed — check the red assertions above, nya!" }
                elseif ($w1 -eq "curl" -and $code -eq 6) { $mood = "sweat"; "curl DNS resolution failed (code 6), nya!" }
                elseif ($w1 -eq "curl" -and $code -eq 7) { $mood = "sweat"; "curl connection refused (code 7), nya!" }
                elseif ($w1 -eq "curl" -and $code -eq 28) { $mood = "sweat"; "curl timed out (code 28), nya!" }
                else { "'$w1' failed (code $code) — check your arguments and output, nya?" }
            } elseif ($lang -eq "ja") {
                if ($w1 -eq "cargo" -and $w2 -eq "test") { $mood = "cry"; "cargo test が落ちたにゃ！赤い FAIL を確認してにゃ！" }
                else { "「$w1」が失敗したにゃ（code $code）！" }
            } else {
                switch -Regex ($w1) {
                    '^(cargo|rustc)$' {
                        if ($w1 -eq "cargo" -and $w2 -eq "test") { $mood = @("cry", "think") | Get-Random; "cargo test 没跑过，快揪出那条红掉的断言吧，喵！" }
                        else { $mood = "sweat"; "Rust 编译器又来教做人了？看看红色报错修借用还是类型吧，喵~" }
                    }
                    '^pytest$' { $mood = @("cry", "think") | Get-Random; "pytest 测试挂了，快看看哪条用例没通过，喵！" }
                    '^git$' {
                        if ($w2 -eq "push") { $mood = "sweat"; "git push 被拒了？先 pull 同步一下，别随手 force push 啊，喵！" }
                        elseif ($w2 -eq "commit") { $mood = "think"; "git commit 没成，是不是忘了 git add 或没改动可提交，喵？" }
                        elseif ($w2 -match '^(pull|merge|rebase)$') { $mood = "sweat"; "git $w2 冲突或报错了，解完冲突再继续或 --abort，喵！" }
                        elseif ($w2 -match '^(checkout|switch)$') { $mood = "think"; "git $w2 切不过去，是不是有未提交改动或分支名拼错了，喵？" }
                        else { $mood = "sweat"; "git $w2 报错了，先看清提示再操作，喵。" }
                    }
                    '^(curl|curl\.exe)$' {
                        $mood = "sweat"
                        switch ($code) {
                            6 { "curl 找不到主机（code 6，DNS 解析失败），检查网址或代理吧，喵！" }
                            7 { "curl 连接被拒了（code 7），目标服务没开或端口不对吧，喵！" }
                            22 { "curl 返回 HTTP 4xx/5xx（code 22），检查 URL 或认证信息吧，喵。" }
                            28 { "curl 连接超时了（code 28），检查网络或代理吧，喵。" }
                            { $_ -in 35, 60 } { "curl TLS/SSL 证书或握手报错（code $code），喵！" }
                            default { "curl 请求失败了（code $code），检查网络和参数吧，喵。" }
                        }
                    }
                    '^(winget|scoop|choco)$' { $mood = "sweat"; "$w1 翻车了？检查包名或者管理员权限吧，喵！" }
                    '^(python|python3|node|bun|npm|pnpm|go)$' { $mood = "stare"; "$w1 直接躺平退出了，快顺着报错栈抓 Bug 吧，喵~" }
                    default { $mood = @("stare", "cry", "think") | Get-Random; "「$w1」翻车了（code $code），检查下参数和报错输出吧，喵？" }
                }
            }
            if ($script:HakimiFailStreak -ge 3) {
                $mood = "angry"
                $msg = if ($lang -eq "en") { "$($script:HakimiFailStreak) fails in a row! $msg" }
                       elseif ($lang -eq "ja") { "$($script:HakimiFailStreak)連続失敗にゃ！$msg" }
                       elseif ($lang -eq "zh-TW") { "連著翻車 $($script:HakimiFailStreak) 次了！$msg" }
                       else { "连着翻车 $($script:HakimiFailStreak) 次了！$msg" }
            }
            Write-Host "🐾 [Hakimi] $msg" -ForegroundColor Cyan
            if ($isSelfCmd) {
                Invoke-HakimiPoke -Text $msg -Mood $mood -Duration 10
            } else {
                Invoke-HakimiPoke -Text $msg -Mood $mood -Duration 10 -ErrCmd $script:HakimiLastFailCmd -ErrCode $script:HakimiLastFailCode -ErrCwd $script:HakimiLastFailPwd -ErrDetail $msg
            }
        }
    }
    if ($global:_HakimiOriginalPrompt) {
        & $global:_HakimiOriginalPrompt
    } else {
        "PS $($executionContext.SessionState.Path.CurrentLocation)$('>' * ($nestedPromptLevel + 1)) "
    }
}

function hakimi-fix {
    param([Parameter(ValueFromRemainingArguments = $true)][string[]]$Note)
    $exe = Get-Command hakimi-pet -ErrorAction SilentlyContinue
    if (-not $exe) { Write-Host "🐾 [Hakimi] hakimi-pet not found in PATH." -ForegroundColor Magenta; return }
    if (-not $script:HakimiLastFailCmd -and (-not $Note -or $Note.Count -eq 0)) {
        Write-Host "🐾 [Hakimi] No recent failed command recorded yet, nya~" -ForegroundColor Cyan
        return
    }
    if ([Console]::IsInputRedirected) {
        & $exe.Source diagnose --cmd "" --exit-code 1 --cwd (Get-Location).Path @Note
    } else {
        $pwdArg = if ($script:HakimiLastFailPwd) { $script:HakimiLastFailPwd } else { (Get-Location).Path }
        & $exe.Source diagnose --cmd $script:HakimiLastFailCmd --exit-code $script:HakimiLastFailCode --cwd $pwdArg @Note
    }
}

function hakimi-ask {
    param([Parameter(ValueFromRemainingArguments = $true)][string[]]$Prompt)
    $exe = Get-Command hakimi-pet -ErrorAction SilentlyContinue
    if (-not $exe) { Write-Host "🐾 [Hakimi] hakimi-pet not found in PATH." -ForegroundColor Magenta; return }
    & $exe.Source ask @Prompt
}

if (-not (Get-Alias hfix -ErrorAction SilentlyContinue)) { Set-Alias -Name hfix -Value hakimi-fix }
if (-not (Get-Alias hask -ErrorAction SilentlyContinue)) { Set-Alias -Name hask -Value hakimi-ask }
