#Requires -Version 7.0

<#
.SYNOPSIS
    拉取上游 QcClip 的更新，并合并到当前分支（默认 custom）。

.DESCRIPTION
    只操作当前分支：先要求工作区干净，再拉取 upstream，然后按 -Rebase 选择 merge 或 rebase。
    发生冲突时脚本会停止并列出冲突文件，由人工解决，不会自动 abort 或改用其他策略。

.EXAMPLE
    pwsh -File scripts/sync-upstream.ps1

.EXAMPLE
    pwsh -File scripts/sync-upstream.ps1 -FetchOnly

.EXAMPLE
    pwsh -File scripts/sync-upstream.ps1 -Rebase
#>

[CmdletBinding()]
param(
    [string]$Remote = 'upstream',

    [string]$UpstreamBranch = 'main',

    [switch]$FetchOnly,

    [switch]$Rebase
)

$ErrorActionPreference = 'Stop'
$projectRoot = Split-Path -Parent $PSScriptRoot

function Invoke-Git {
    param([string[]]$Arguments, [switch]$AllowFailure)

    $output = & git @Arguments 2>&1
    $exitCode = $LASTEXITCODE
    if ($exitCode -ne 0 -and -not $AllowFailure) {
        $output | ForEach-Object { Write-Host $_ }
        throw "git $($Arguments -join ' ') 执行失败，退出码：$exitCode"
    }
    return [pscustomobject]@{ Output = $output; ExitCode = $exitCode }
}

function Get-CurrentBranch {
    $result = Invoke-Git -Arguments @('symbolic-ref', '--quiet', '--short', 'HEAD') -AllowFailure
    if ($result.ExitCode -ne 0) {
        throw '当前处于分离 HEAD 状态，请先切换到具体分支再同步上游。'
    }
    return ($result.Output | Select-Object -First 1)
}

function Assert-CleanWorktree {
    $result = Invoke-Git -Arguments @('status', '--porcelain', '--untracked-files=normal')
    if ($result.Output) {
        $result.Output | ForEach-Object { Write-Host $_ }
        throw '工作区存在未提交的改动，请先提交或暂存后再同步上游。'
    }
}

function Show-Divergence {
    param([string]$UpstreamRef)

    $result = Invoke-Git -Arguments @('rev-list', '--left-right', '--count', "HEAD...$UpstreamRef")
    $parts = ($result.Output | Select-Object -First 1) -split "`t"
    Write-Host "本地独有提交：$($parts[0])，上游独有提交：$($parts[1])"
}

Push-Location $projectRoot
try {
    $remoteCheck = Invoke-Git -Arguments @('remote', 'get-url', $Remote) -AllowFailure
    if ($remoteCheck.ExitCode -ne 0) {
        if ($Remote -eq 'upstream') {
            throw '远程 upstream 不存在。首次使用请执行：git remote add upstream https://github.com/mosheng1/QcClip.git'
        }
        throw "远程 $Remote 不存在，请先用 git remote add 添加。"
    }
    $upstreamRef = "$Remote/$UpstreamBranch"
    $branch = Get-CurrentBranch
    Write-Host "当前分支：$branch，上游引用：$upstreamRef"

    $fetch = Invoke-Git -Arguments @('fetch', $Remote, '--prune', '--tags')
    $fetch.Output | ForEach-Object { Write-Host $_ }
    Show-Divergence -UpstreamRef $upstreamRef

    if ($FetchOnly) {
        Write-Host '仅拉取，未合并。'
        return
    }

    Assert-CleanWorktree

    if ($branch -eq 'main') {
        $merge = Invoke-Git -Arguments @('merge', '--ff-only', $upstreamRef) -AllowFailure
    } elseif ($Rebase) {
        $merge = Invoke-Git -Arguments @('rebase', $upstreamRef) -AllowFailure
    } else {
        $merge = Invoke-Git -Arguments @('merge', '--no-edit', $upstreamRef) -AllowFailure
    }

    $merge.Output | ForEach-Object { Write-Host $_ }
    if ($merge.ExitCode -ne 0) {
        $conflicts = Invoke-Git -Arguments @('diff', '--name-only', '--diff-filter=U') -AllowFailure
        if ($conflicts.Output) {
            Write-Host '冲突文件：'
            $conflicts.Output | ForEach-Object { Write-Host "  $_" }
            Write-Host '解决冲突并提交后再次运行；如需放弃本次同步：git merge --abort 或 git rebase --abort。'
        }
        throw "同步失败，退出码：$($merge.ExitCode)"
    }

    Write-Host '上游同步完成。'
} finally {
    Pop-Location
}
