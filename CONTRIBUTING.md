# Contributing Guidelines and Git Flow

This document outlines contribution guidelines for *all* contributors to the DevilBot project. Please follow these guidelines to the best of your understanding, and feel free to message `@Json Michelson` or `@reharri7` in the CodeDevils Slack workspace if you have any questions or need help!

## Table of Contents
1. [Chain of Command](#chain-of-command)
2. [Git Flow](#git-flow)
3. [Contribution Requirements](#contribution-requirements)
4. [Workflow Examples](#workflow-examples)
5. [Quality of Code](#quality-of-code)
6. [Git Cheatsheet](#git-cheatsheet)
7. [Verification Commands](#verification-commands)
8. [Other Resources](#other-resources)

---

## Chain of Command
The DevilBot project managers are Jason Michelson ([@jsontm](https://github.com/jsontm)) and Rhett Harrison Campbell ([@reharri7](https://github.com/reharri7)). They oversee day-to-day operation of this project, with policy guided by the CodeDevils Officers.
> To see current CodeDevils officers, visit the `#about` channel of the CodeDevils Slack workspace.

## Git Flow
Overall, our Git flow is lightweight. Contributors with repository access can push feature branches directly to `origin` (external contributors can fork and open PRs from their fork).

### Personal / Feature Branch
Create a branch for each issue or change. Push your working commits to your branch and open a pull request (PR) targeting `main` when ready for review.

### Main Branch
The `main` branch represents *production code* that DevilBot runs. Pull requests into `main` **require an approved code review from a project manager** and passing CI checks.

## Contribution Requirements
Observe the following in your workflow:
- Check existing [GitHub Issues](https://github.com/ASU-CodeDevils/devilbot/issues) or open a new issue before starting work so efforts aren't duplicated.
- Give your branch a clear, descriptive name (for example, `bobby-dev`, `bobby-new-feature`, or `feat/help-command`).
- Request review from at least one project manager on your pull request to `main`.
- Write clear Rustdoc (`///`) or TypeScript comments documenting public APIs and non-obvious behavior.
- Add unit tests for new logic and ensure all Rust and CDK checks pass locally before opening your PR.
- When testing against your personal AWS account and Slack test bot, include verification details (such as test output or a screenshot/recording) in your PR description. **Never commit Slack API tokens or AWS credentials.**

## Workflow Examples

### Marlee's Quick Patch (Simple)
> My name is Marlee, and I noticed a misspelling in the README.
>
> I open a GitHub issue, create a branch called `marlee-hotfix`, make the correction, and submit a pull request to `main` requesting review from [@jsontm](https://github.com/jsontm) or [@reharri7](https://github.com/reharri7).

Good job Marlee!

### Clyde & Darryl's Calendar (Collab)
> My name is Clyde, and I'm working with Darryl on a new command for calendars.
>
> I open a GitHub issue for the feature and create a shared feature branch `calendar-dev` kept up to date with `main`. Darryl and I work on `darryl-calendar` and `clyde-dev`, merging into `calendar-dev`.
>
> When the command is complete and tested, we merge the latest `main` into `calendar-dev` to resolve any conflicts, then open a pull request into `main` requesting review from a project manager and any relevant reviewers.

Nicely done!

---

## Quality of Code
Every pull request is automatically checked by GitHub Actions workflows:
- **Rust**: `cargo check`, `cargo fmt --check`, `cargo clippy -- -D warnings`, and `cargo llvm-cov` unit tests enforcing at least 80% line coverage (plus Codecov patch coverage checks via [`codecov.yml`](./codecov.yml)).
- **TypeScript / CDK**: `npm run prettier:check`, `npm run build`, and `npm test`.

---

## Git Cheatsheet

### Checkout an Existing Branch
```bash
git checkout existing-branch
```

### Create and Switch to a New Branch
```bash
git checkout -b your-new-branch
```

### Push a Branch to GitHub
```bash
git push -u origin your-new-branch
```

### Update Your Current Branch from Remote
```bash
git fetch && git pull
```

### Merge Latest `main` into Your Current Branch
```bash
git fetch origin && git merge origin/main
```

---

## Verification Commands
Run these locally before committing and pushing:

### Rust Checks
```bash
cargo fmt --all --check --manifest-path resources/Cargo.toml
cargo clippy --all-targets --all-features --manifest-path resources/Cargo.toml -- -D warnings
cargo test --manifest-path resources/Cargo.toml
```

### TypeScript / CDK Checks
```bash
npm run prettier:check
npm run build
npm test
```

---

## Other Resources
- Installing Git: https://git-scm.com/book/en/v2/Getting-Started-Installing-Git
- Git Basics: https://git-scm.com/book/en/v2/Git-Basics-Getting-a-Git-Repository
- GitHub — Creating a Pull Request: https://docs.github.com/en/pull-requests/collaborating-with-pull-requests/proposing-changes-to-your-work-with-pull-requests/creating-a-pull-request


