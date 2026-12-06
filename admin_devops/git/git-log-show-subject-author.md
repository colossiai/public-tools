# git log: show subject with author

`--oneline` doesn't show the author, so use `--format` (or `--pretty`) with a custom template.

## Basic: short hash, author, subject

```bash
git log --format='%h %an %s'
```

## With colors and branch/tag names, like `--oneline`

```bash
git log --format='%C(yellow)%h%C(reset) %C(blue)%an%C(reset)%C(auto)%d%C(reset) %s'
```

## With a relative date

```bash
git log --format='%h %<(15,trunc)%an %ad %s' --date=relative
```

Here `%<(15,trunc)` pads or truncates the author name to 15 characters, which keeps the columns lined up.

## Useful placeholders

| Placeholder | Meaning |
|---|---|
| `%h` / `%H` | Short / full hash |
| `%an` / `%ae` | Author name / email |
| `%cn` / `%ce` | Committer name / email |
| `%ad` / `%ar` | Author date / relative date |
| `%s` | Subject |
| `%d` | Ref names (branches, tags) |

## Filter by author

```bash
git log --format='%h %an %s' --author='<name>'
```

## Save it as an alias

```bash

git config --global alias.lg "log --format='%C(yellow)%h%C(reset) %C(green)%cs%C(reset) %C(blue)%an%C(reset)%C(auto)%d%C(reset) %s'"

# then:
git lg -20
```

Show the author and committer side by side, which is useful for checking commit authorship:

```bash
git lg --format='%h %an | %cn %s'
```
