use std::{fs::File, path::Path};

#[cfg(unix)]
use std::{
    fs::{self, Permissions},
    io::ErrorKind,
    os::unix::fs::PermissionsExt,
};

use anyhow::{Context, Result};
use tempfile::{Builder, NamedTempFile};

pub(crate) fn stage(
    path: &Path,
    write: impl FnOnce(&mut File) -> Result<()>,
) -> Result<NamedTempFile> {
    let directory = path
        .parent()
        .with_context(|| format!("output path has no parent: {}", path.display()))?;
    #[cfg(unix)]
    let existing_permissions = match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => Some(Permissions::from_mode(
            metadata.permissions().mode() & 0o777,
        )),
        Ok(_) => None,
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => {
            return Err(error)
                .with_context(|| format!("failed to inspect output file {}", path.display()));
        }
    };

    let builder = Builder::new();
    #[cfg(unix)]
    let builder = {
        let mut builder = builder;
        // Keep staged replacements private until their existing mode can be restored.
        let mode = if existing_permissions.is_some() {
            0o600
        } else {
            0o666
        };
        builder.permissions(Permissions::from_mode(mode));
        builder
    };

    let mut temporary = builder
        .tempfile_in(directory)
        .with_context(|| format!("failed to create temporary file for {}", path.display()))?;
    write(temporary.as_file_mut())?;

    #[cfg(unix)]
    if let Some(permissions) = existing_permissions {
        temporary
            .as_file()
            .set_permissions(permissions)
            .with_context(|| format!("failed to preserve permissions for {}", path.display()))?;
    }
    Ok(temporary)
}
