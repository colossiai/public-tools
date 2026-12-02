# Using Multiple GitHub Accounts over SSH

Notes from a Claude Code Q&A session on running two GitHub accounts (A and B) on one machine.

## Contents

- [Quick reference](#quick-reference)
- [1. How do I distinguish the accounts in daily use?](#1-how-do-i-distinguish-the-accounts-in-daily-use)
- [2. What is the `orgA` part in `github-A:orgA`?](#2-what-is-the-orga-part-in-github-aorga)
- [3. Issue: `Could not resolve hostname`](#3-issue-could-not-resolve-hostname)
- [4. Issue: both hosts authenticate as the same user](#4-issue-both-hosts-authenticate-as-the-same-user)
- [5. Do I need to change the remote URL of already-cloned repos?](#5-do-i-need-to-change-the-remote-url-of-already-cloned-repos)
- [6. What happens if I leave the old URLs unchanged?](#6-what-happens-if-i-leave-the-old-urls-unchanged)
- [7. Do I also need to set `user.name` per repo?](#7-do-i-also-need-to-set-username-per-repo)

## Quick reference

Final working `~/.ssh/config`:

```ssh-config
# github (aaa)
Host github-aaa
  HostName github.com
  User git
  IdentitiesOnly yes
  PreferredAuthentications publickey
  IdentityFile /Users/<myusername>/mykeys/aaa

# github (bbb)
Host github-bbb
  HostName github.com
  User git
  IdentitiesOnly yes
  PreferredAuthentications publickey
  IdentityFile /Users/<myusername>/mykeys/aaa-bbb
```

| Directive | Why it is needed |
| --- | --- |
| `HostName github.com` | The alias (`github-aaa`) is not a real DNS name; this is the real address. |
| `User git` | GitHub SSH always logs in as `git`; otherwise SSH uses your local username. |
| `IdentitiesOnly yes` | Use only the listed `IdentityFile`, ignoring other keys loaded in the agent. |
| `IdentityFile ...` | The private key belonging to that account. |

Per-repo checklist:

```bash
git remote set-url origin git@github-aaa:<owner>/<repo>.git   # pick the right alias
git config user.name  "Your Name"                             # identity for this repo
git config user.email "you@example.com"
ssh -T git@github-aaa                                         # verify: "Hi aaa!"
```

---

## 1. How do I distinguish the accounts in daily use?

Configure a different SSH host alias per account in `~/.ssh/config`, and use the alias instead of `github.com`.

```ssh-config
Host github-A
    HostName github.com
    User git
    IdentityFile ~/.ssh/id_ed25519_A

Host github-B
    HostName github.com
    User git
    IdentityFile ~/.ssh/id_ed25519_B
```

Then use the alias wherever you would use `github.com`:

```bash
# Clone
git clone git@github-A:orgA/repo.git
git clone git@github-B:orgB/repo.git

# Set remote on an existing repo
git remote set-url origin git@github-A:orgA/repo.git

# Test which account a host resolves to
ssh -T git@github-A   # Hi userA!
ssh -T git@github-B   # Hi userB!
```

**Key point:** replace `github.com` with your alias (`github-A` or `github-B`) in any git remote URL. Everything else (`git push`, `git pull`, etc.) works as normal.

## 2. What is the `orgA` part in `github-A:orgA`?

It is the GitHub **username or organization name** — the first path segment of any GitHub URL.

For example, in `https://github.com/anthropics/claude-code`:

- `anthropics` is the org
- `claude-code` is the repo

So the SSH equivalent is:

```
git@github.com:anthropics/claude-code.git
```

For a personal repo under your own account, it is just your GitHub username:

```
git@github-A:<myusername>/my-repo.git
```

## 3. Issue: `Could not resolve hostname`

**Config:**

```ssh-config
# github (bbb)
Host github-bbb
  PreferredAuthentications publickey
  IdentityFile /Users/<myusername>/mykeys/aaa-bbb
```

**Error:**

```console
$ ssh -T git@github-bbb
ssh: Could not resolve hostname github-bbb: nodename nor servname provided, or not known
```

**Cause:** `HostName github.com` is missing. Without `HostName`, SSH tries to resolve `github-bbb` as an actual DNS hostname, which fails. `HostName` tells it the real address to connect to.

**Fix:**

```ssh-config
# github (bbb)
Host github-bbb
  HostName github.com
  User git
  PreferredAuthentications publickey
  IdentityFile /Users/<myusername>/mykeys/aaa-bbb
```

## 4. Issue: both hosts authenticate as the same user

**Config:**

```ssh-config
# github (aaa)
Host github-aaa
  HostName github.com
  PreferredAuthentications publickey
  IdentityFile /Users/<myusername>/mykeys/aaa

# github (bbb)
Host github-bbb
  HostName github.com
  PreferredAuthentications publickey
  IdentityFile /Users/<myusername>/mykeys/aaa-bbb
```

**Symptom:** both aliases return `bbb`, when they should differ.

```console
$ ssh -T git@github-bbb
Hi bbb! You've successfully authenticated, but GitHub does not provide shell access.

$ ssh -T git@github-aaa
Hi bbb! You've successfully authenticated, but GitHub does not provide shell access.
```

**Cause:** SSH offers the keys loaded in the agent first. If any agent key succeeds, `IdentityFile` is never reached, so the first matching key in the agent wins for both hosts.

**Fix:** add `IdentitiesOnly yes` (the key fix) so SSH uses only the specified key, and add `User git` so the login user does not depend on typing `git@`.

```ssh-config
# github (aaa)
Host github-aaa
  HostName github.com
  User git
  IdentitiesOnly yes
  PreferredAuthentications publickey
  IdentityFile /Users/<myusername>/mykeys/aaa

# github (bbb)
Host github-bbb
  HostName github.com
  User git
  IdentitiesOnly yes
  PreferredAuthentications publickey
  IdentityFile /Users/<myusername>/mykeys/aaa-bbb
```

Then re-test both with `ssh -T` to confirm each returns the correct username.

## 5. Do I need to change the remote URL of already-cloned repos?

Yes — for any repo whose remote URL still uses `github.com`, update it to use your alias.

Check the current remote:

```bash
git remote -v
```

If it shows `github.com`, update it:

```bash
# For bbb repos
git remote set-url origin git@github-bbb:bbb/repo-name.git

# For aaa repos
git remote set-url origin git@github-aaa:<myusername>/repo-name.git
```

You only need to do this for repos where you push/pull over SSH. Read-only public repos cloned over HTTPS do not need it.

## 6. What happens if I leave the old URLs unchanged?

SSH will use whichever key comes first in the agent (or the first matching `IdentityFile` for `github.com`), which may authenticate as the **wrong account**.

- If the wrong account has write access, the push succeeds, but GitHub records it as pushed by the wrong account.
- If the wrong account has no write access, the push fails:

  ```
  ERROR: Permission to orgA/repo.git denied to wronguser.
  ```

> Note: the SSH key decides who *pushes*. The author shown on each commit comes from `user.name` / `user.email` (see next section).

## 7. Do I also need to set `user.name` per repo?

Yes, if the two accounts have different names/emails.

Check the current config:

```bash
git config user.name
git config user.email
```

If it is wrong for that repo, set it locally:

```bash
git config user.name "Your Name"
git config user.email "myusername@gmail.com"
```

This sets it per repo (in `.git/config`), overriding your global config (`~/.gitconfig`) just for that repo. Commits made after this will show the correct identity on GitHub.
