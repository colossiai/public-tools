# 用 git 命令查看 Merge Request 的提交列表

MR 的 Commits 列表，就是「源分支有、目标分支没有」的提交。用 `git log` 的双点范围即可得到同样的结果。

## 基本用法

```bash
git fetch origin
git log --oneline origin/<target-branch>..origin/<source-branch>
```

- `<source-branch>`：MR 的源分支（要合并的功能分支）
- `<target-branch>`：MR 的目标分支（合入的分支）

源分支上的合并提交会显示，但它从目标分支带进来的提交不会显示，因为这些提交已在目标分支上。

## 常用变体

| 目的 | 命令 |
|------|------|
| 显示哈希、作者、相对时间、标题 | `git log --format='%h %an %ar %s' origin/<target-branch>..origin/<source-branch>` |
| 排除合并提交 | `git log --oneline --no-merges origin/<target-branch>..origin/<source-branch>` |
| 统计提交数 | `git rev-list --count origin/<target-branch>..origin/<source-branch>` |
| 查看改动文件列表（对应 Changes 页） | `git diff --stat origin/<target-branch>...origin/<source-branch>` |

## 双点与三点的区别

- `git log A..B`：B 可达、A 不可达的提交，对应 MR 的 Commits 页。
- `git diff A...B`：从 A 与 B 的分叉点到 B 的差异，对应 MR 的 Changes 页。

## 注意事项

- 先执行 `git fetch`，否则本地的 `origin/*` 引用可能落后于远端。
- 源分支尚未推送时，把 `origin/<source-branch>` 换成 `HEAD` 或本地分支名。
