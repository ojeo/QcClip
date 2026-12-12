# Fork 分支与上游同步

本仓库是 [mosheng1/QcClip](https://github.com/mosheng1/QcClip) 的 fork（origin 指向 fork 自身）。上游持续发布新版本，自有功能在 `custom` 分支上开发，避免与上游提交混在一起。

## 远程与分支

| 名称 | 地址 | 作用 |
| --- | --- | --- |
| `origin` | fork 仓库 | 推送自己的提交与标签 |
| `upstream` | `https://github.com/mosheng1/QcClip.git` | 只读，拉取上游更新 |

| 分支 | 跟踪 | 作用 |
| --- | --- | --- |
| `main` | `origin/main` | 上游镜像，只快进，不直接提交 |
| `custom` | 无（本地开发分支） | 定制功能，日常开发在这里 |

`custom` 从 `main` 建立，仓库已设置 `remote.pushDefault=origin`，推送默认发往 fork，不需要每次写 `<remote>`。远端目前还没有这个分支，首次推送需要显式建立跟踪：

```powershell
git push -u origin custom
```

建立跟踪之前 `git status --branch` 只显示 `## custom`，不会有 `ahead`/`behind` 计数；推送成功后显示 `## custom...origin/custom`。

## 已写入的本地配置

- `remote.upstream.url`：上游地址
- `remote.upstream.fetch`：`+refs/heads/*:refs/remotes/upstream/*`，可看到上游全部分支
- `remote.upstream.prune`：拉取时清理上游已删除的分支
- `remote.pushDefault=origin`：默认推送到 fork，不会误推到上游
- `branch.custom.description`：分支用途说明

## 同步上游

```powershell
# 完整流程：拉取上游并合并到当前分支
pwsh -File scripts/sync-upstream.ps1

# 只拉取，不合并
pwsh -File scripts/sync-upstream.ps1 -FetchOnly

# 用 rebase 把本地提交放到上游最新提交之后
pwsh -File scripts/sync-upstream.ps1 -Rebase
```

脚本只操作当前分支，合并前要求工作区干净，冲突时停止并保留冲突文件，由人工解决。

手工等同操作：

```powershell
git fetch upstream --prune
git switch custom
git merge upstream/main
```

## 更新 main 镜像

`main` 只做快进，不产生本地提交，也不包含本仓库新增的脚本和文档，所以 `scripts/sync-upstream.ps1` 不在 `main` 上，这条路径用 git 命令手工完成：

```powershell
git switch main
git merge --ff-only upstream/main
git push origin main
git switch custom
```

同步脚本只在 `custom` 上运行。

## 冲突处理

定制功能与上游改动落在同一处时，冲突按“上游优先、定制靠后”的原则处理：先在上游逻辑上接受改动，再把自己的功能以最小改动补回，确认 `cargo fmt --check` 与构建通过后提交。冲突解决后的提交使用 `merge` 前缀，例如 `merge: 同步上游至 <上游提交短号>`。

## 提交与发布

- 提交前缀遵循仓库根目录 `AGENTS.md` 的规范，提交前运行 `cargo fmt`。
- 上游的 `ci.yml` 已加入 `custom` 分支，推送后会执行 rustfmt 检查。
- 发布标签打在 `custom` 上，`release.yml` 仍按标签触发构建。
- 上游 `.github/workflows/sync-gitee-releases.yml` 含 `github.repository == 'mosheng1/QcClip'` 判断，在 fork 中不会执行。
