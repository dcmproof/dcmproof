# Releasing

How a version of `dcmproof` and `dcmproof-cli` reaches crates.io. Both crates share one version, and every release publishes both.

## Making a release

1. **Pull request.** Change the version in the workspace `Cargo.toml` and in the `dcmproof` dependency of `cli/Cargo.toml`, following the table of [CONTRIBUTING.md](../CONTRIBUTING.md#versions), and run `cargo check` to update `Cargo.lock`. Title: `chore: release 0.2.0`. Merge it once the CI is green.
2. **Tag.** On the merge commit of `main`:

   ```bash
   git switch main && git pull
   git tag v0.2.0
   git push origin v0.2.0
   ```

3. **Approval.** The [Release](../.github/workflows/release.yml) workflow checks that the tag matches the version and runs the checks of the CI, then waits: open the run in the Actions tab, click **Review deployments**, tick `release` and **Approve and deploy**.
4. **Publication.** The workflow publishes `dcmproof`, then `dcmproof-cli`, with a crates.io token that is valid for 30 minutes and tied to this workflow (Trusted Publishing). It then creates the GitHub release with notes generated from the merged pull requests.
5. **Release notes.** Edit the GitHub release when a verdict rule, a finding, a report field or an exit code changed: a report produced by an older version must stay interpretable.

A version already on crates.io is skipped, so a run that failed halfway can be started again from the Actions tab. A published version can never be changed or published again: it can only be yanked (`cargo yank`), which stops new projects from depending on it.

## One-time setup

crates.io accepts Trusted Publishing only for a crate that already exists. The first version is therefore published by hand, from the tagged commit of `main`, with an API token of the owner's account:

1. On crates.io, log in with GitHub and verify the e-mail address of the account (Account Settings).
2. Create an API token (Account Settings → API Tokens) with the scope `publish-new`, a short expiry, and run `cargo login`.
3. Publish both crates, the library first: `cargo publish --workspace --locked`.
4. For each crate, on its crates.io page: **Settings** → **Trusted Publishing** → **Add** → GitHub, with repository owner `dcmproof`, repository name `dcmproof`, workflow filename `release.yml` and environment `release`.
5. On GitHub: **Settings** → **Environments** → **New environment** named `release`, with **Required reviewers** (the maintainers who approve a publication) and, under **Deployment branches and tags**, only the tags matching `v*`.
6. Revoke the API token on crates.io, and remove it with `cargo logout`.
7. Push the tag of the version: the workflow skips both crates, which are already published, and creates the GitHub release.
