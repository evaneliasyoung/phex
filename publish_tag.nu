#!/usr/bin/env nu

def main [new_ver: string] {
  let cur_ver = open Cargo.toml | get package.version

  print $"v($cur_ver) -> v($new_ver)"

  # Checkout main
  git switch main
  git fetch
  git pull

  # Merge
  git merge dev --no-ff --no-commit

  # Replace in files
  let path = "./Cargo.toml"
  open -r $path
    | str replace $"version = \"($cur_ver)\"" $"version = \"($new_ver)\""
    | save -f $path
  cargo check

  # Commit
  let commit_message = $"chore: :bookmark: v($new_ver)"
  let tag = $"v($new_ver)"
  git add .
  git commit -m $commit_message
  git tag $tag -m $tag

  # Changelog
  nu generate_changelog.nu
  git add CHANGELOG.md
  git commit --amend -m $commit_message

  # Update tag
  git tag -d $tag
  git tag $tag -m $tag
}
