# GitHub & Commits Setup Prompt

You are helping set up version control and GitHub for the Simulacrum project.

## Goals
1. Initialize a git repository (if not already done)
2. Create a good `.gitignore` for a Bevy/Rust project
3. Make the first clean commit
4. Help create a GitHub repository and push the code
5. Establish a simple, consistent commit style going forward

## Rules
- Never force-push to main
- Never commit secrets, API keys, or large binary assets
- Keep commits focused and well-described
- Follow the Conventional Commits style (preferred)

## Steps to perform

### 1. Initialize Git (if needed)
- Run `git status` first
- If not a git repo, run `git init`

### 2. Create / improve `.gitignore`
Make sure it includes at least:
