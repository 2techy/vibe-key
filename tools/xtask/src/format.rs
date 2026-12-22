use std::path::Path;

use crate::{command::CommandSpec, error::Result, workspace::Metadata};

pub(crate) fn run(root: &Path, check: bool) -> Result<()> {
    // `cargo fmt --all` can also select local dependencies outside the workspace.
    let mut packages = Metadata::load(root, false)?.packages;
    packages.sort_unstable_by(|left, right| left.name.cmp(&right.name));
    let mut command = CommandSpec::cargo("fmt").args(
        packages
            .iter()
            .flat_map(|package| ["--package", package.name.as_str()]),
    );
    if check {
        command = command.arg("--check");
    }
    command.run(root)
}
