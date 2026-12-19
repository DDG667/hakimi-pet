# powershell/hakimi-roast.ps1
# 哈基米 Windows PowerShell 终端翻车嘲讽钩子（支持 zh-CN / zh-TW / en / ja）
# 加载方式: 在 $PROFILE 中 `. "path\to\hakimi-roast.ps1"`
# 开关方式: hakimi-roast on | off | status

$script:HakimiStateDir = if ($env:LOCALAPPDATA) { Join-Path $env:LOCALAPPDATA "hakimi-pet" } else { $HOME }
$script:HakimiRoastFlag = Join-Path $script:HakimiStateDir "hakimi-roast.off"
$script:HakimiConfigFile = Join-Path $script:HakimiStateDir "config.toml"
$script:HakimiFailStreak = 0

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
    return "zh-CN"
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
    param([string]$Text, [string]$Mood = "stare", [int]$Duration = 6)
    $exe = Get-Command hakimi-pet -ErrorAction SilentlyContinue
    if (-not $exe) { return }
    Start-Process -FilePath $exe.Source -ArgumentList @("say", $Text, $Mood, "$Duration") -WindowStyle Hidden -ErrorAction SilentlyContinue | Out-Null
}

$script:OriginalHakimiPrompt = $function:prompt

function global:prompt {
    $ok = $?
    $code = $LASTEXITCODE
    if (-not (Test-Path $script:HakimiRoastFlag)) {
        $lang = Get-HakimiLang
        $hist = Get-History -Count 1 -ErrorAction SilentlyContinue
        if ($ok -and ($null -eq $code -or $code -eq 0)) {
            if ($script:HakimiFailStreak -gt 0) {
                $script:HakimiFailStreak = 0
                $praise = switch ($lang) {
                    "en" { @("Finally passed, nya~", "Clean fix, good human, nya~") | Get-Random }
                    "ja" { @("やっと通ったにゃ〜", "ナイス修正にゃ〜") | Get-Random }
                    default { @("总算跑通了，算你手没抖，喵~", "勉强及格，这次不笑你了，喵。") | Get-Random }
                }
                $pmood = @("peace", "sparkle", "paw") | Get-Random
                Invoke-HakimiPoke -Text $praise -Mood $pmood -Duration 4
            } elseif ($hist -and $hist.StartExecutionTime -and $hist.EndExecutionTime) {
                $elapsed = [int]($hist.EndExecutionTime - $hist.StartExecutionTime).TotalSeconds
                $cmdW1 = ($hist.CommandLine.Trim() -split '\s+')[0]
                if ($elapsed -ge 15 -and $cmdW1 -and $cmdW1 -notmatch '^(vim|nvim|vi|nano|less|more|ssh)$') {
                    $doneText = switch ($lang) {
                        "en" { "⏱️ '$cmdW1' finished in ${elapsed}s, nya!" }
                        "ja" { "⏱️「$cmdW1」完了にゃ（${elapsed}秒）！" }
                        default { "⏱️「$cmdW1」跑完啦（耗时 ${elapsed}s），快回来收菜，喵！" }
                    }
                    Invoke-HakimiPoke -Text $doneText -Mood "sparkle" -Duration 6
                }
            }
        } elseif ($hist) {
            $script:HakimiFailStreak++
            $cmdLine = $hist.CommandLine.Trim()
            $parts = $cmdLine -split '\s+'
            $w1 = if ($parts.Count -ge 1) { $parts[0] } else { "" }
            $w2 = if ($parts.Count -ge 2) { $parts[1] } else { "" }
            $mood = "stare"
            $msg = if ($lang -eq "en") {
                "'$w1' failed (code $code) — check your arguments and output, nya?"
            } elseif ($lang -eq "ja") {
                "「$w1」が失敗したにゃ（code $code）！"
            } else {
                switch -Regex ($w1) {
                    '^(cargo|rustc)$' { $mood = "sweat"; "Rust 编译器又来教做人了？看看红色报错修借用还是类型吧，喵~" }
                    '^git$' {
                        if ($w2 -eq "push") { $mood = "sweat"; "git push 被拒了？先 pull 同步一下，别随手 force push 啊，喵！" }
                        elseif ($w2 -eq "commit") { $mood = "stare"; "git commit 没成，是不是忘了 git add 或没改动可提交，喵？" }
                        else { $mood = "sweat"; "git $w2 报错了，先看清提示再操作，喵。" }
                    }
                    '^(winget|scoop|choco)$' { $mood = "sweat"; "$w1 翻车了？检查包名或者管理员权限吧，喵！" }
                    '^(python|python3|node|bun|npm|pnpm)$' { $mood = "stare"; "$w1 直接躺平退出了，快顺着报错栈抓 Bug 吧，喵~" }
                    default { "「$w1」翻车了（code $code），检查下参数和报错输出吧，喵？" }
                }
            }
            if ($script:HakimiFailStreak -ge 3) {
                $mood = "angry"
                $msg = if ($lang -eq "en") { "$($script:HakimiFailStreak) fails in a row! $msg" }
                       elseif ($lang -eq "ja") { "$($script:HakimiFailStreak)連続失敗にゃ！$msg" }
                       else { "连着翻车 $($script:HakimiFailStreak) 次了！$msg" }
            }
            Write-Host "🐾 [Hakimi] $msg" -ForegroundColor Cyan
            Invoke-HakimiPoke -Text $msg -Mood $mood -Duration 7
        }
    }
    if ($script:OriginalHakimiPrompt) {
        & $script:OriginalHakimiPrompt
    } else {
        "PS $($executionContext.SessionState.Path.CurrentLocation)$('>' * ($nestedPromptLevel + 1)) "
    }
}
