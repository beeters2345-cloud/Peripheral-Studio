## Validate and submit

**Community packages** go to the community repository, `https://github.com/beeters2345-cloud/Peripheral-Studio-Community`.

1. Put the package in `packages/<category>/<package-id>/` (categories: `devices`, `layouts`, `effects`, `profiles`). The folder name equals the manifest `id`. Add a `README.md` that says what it does, which devices it was tested on (physically or not), and its known issues.
2. Validate with the repository's checks (Node 20+, no install needed):
   - `node tools/validate.mjs packages/<category>/<package-id>` (repository rules, schemas, PSFX compile).
   - For the full check the app itself runs, from a clone of the main repository next to it:
     `cargo run -q -p ps-extensions --example validate -- ../Peripheral-Studio-Community/packages/<category>/<package-id>`
3. Try it in the app: **Community › Create › Import local package** installs the folder as a development package (labelled *Development*). Check it on every device you have and in the desk view.
4. Submit (ask first): fork the community repository, create a branch named `add-<package-id>` (or `update-<package-id>`), commit, push to your fork and open a pull request. With the GitHub CLI:
   `gh repo fork beeters2345-cloud/Peripheral-Studio-Community --clone` → `git switch -c add-<package-id>` → commit → `git push -u origin add-<package-id>` → `gh pr create --fill`.
   Without Git: **Community › Create › Submit** in the app validates the package, writes it to a folder and opens GitHub's upload page, which forks the repository for you.
5. Fill in the pull-request template: what it does, the test results (paste the validator output), the hardware it was tested on, and screenshots of the device page if the package draws a device.
6. The pull-request check (`validate.yml`) runs the same validators. If it fails, its summary says what to fix; push the fix to the same branch.
7. Updating a package later: change the files, raise `version` (semantic versioning), describe the change in `changelog`. The registry keeps earlier versions so users can roll back.

**Changes to Peripheral Studio itself** (new protocols, drivers, engine features) go to the main repository, `https://github.com/beeters2345-cloud/Peripheral-Studio`, as a pull request against the `alpha` branch. Follow `CONTRIBUTING.md` and `CLAUDE.md` there.
