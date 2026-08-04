//! Discovery and direct sysfs access for AMD X3D scheduler preferences.

use std::{
    fmt,
    fs::{self, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};

use thiserror::Error;

const DRIVER_PATH: &str = "bus/platform/drivers/amd_x3d_vcache";
const MODE_ATTRIBUTE: &str = "amd_x3d_mode";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum X3dMode {
    Cache,
    Frequency,
}

impl X3dMode {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Cache => "cache",
            Self::Frequency => "frequency",
        }
    }
}

impl fmt::Display for X3dMode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl TryFrom<&str> for X3dMode {
    type Error = Error;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        match value.trim() {
            "cache" => Ok(Self::Cache),
            "frequency" => Ok(Self::Frequency),
            other => Err(Error::InvalidMode(other.to_owned())),
        }
    }
}

#[derive(Debug, Eq, PartialEq)]
pub struct Status {
    pub mode: X3dMode,
    pub attribute_path: PathBuf,
}

#[derive(Debug, Error)]
pub enum Error {
    #[error("AMD X3D scheduler driver not found at {0}")]
    DriverMissing(PathBuf),
    #[error("AMD X3D scheduler mode attribute not found")]
    AttributeMissing,
    #[error("more than one AMD X3D scheduler mode attribute was found")]
    AmbiguousAttribute,
    #[error("invalid X3D mode {0:?}; expected cache or frequency")]
    InvalidMode(String),
    #[error("cannot read {path}: {source}")]
    Read { path: PathBuf, source: io::Error },
    #[error("cannot write {path}: {source}")]
    Write { path: PathBuf, source: io::Error },
    #[error("mode verification failed: requested {requested}, kernel reports {actual}")]
    Verification { requested: X3dMode, actual: X3dMode },
}

impl Error {
    pub const fn code(&self) -> &'static str {
        match self {
            Self::DriverMissing(_) => "driver_missing",
            Self::AttributeMissing => "attribute_missing",
            Self::AmbiguousAttribute => "ambiguous_attribute",
            Self::InvalidMode(_) => "invalid_mode",
            Self::Read { .. } => "read_failed",
            Self::Write { .. } => "write_failed",
            Self::Verification { .. } => "verification_failed",
        }
    }
}

pub struct SysfsController {
    sysfs_root: PathBuf,
}

impl SysfsController {
    pub fn new() -> Self {
        Self::at("/sys")
    }

    /// Creates a controller rooted at a sysfs tree. This is primarily useful
    /// for tests with a temporary fake sysfs tree.
    pub fn at(sysfs_root: impl Into<PathBuf>) -> Self {
        Self {
            sysfs_root: sysfs_root.into(),
        }
    }

    pub fn status(&self) -> Result<Status, Error> {
        let attribute_path = self.find_attribute()?;
        let mode = self.read_mode(&attribute_path)?;

        Ok(Status {
            mode,
            attribute_path,
        })
    }

    pub fn set_mode(&self, requested: X3dMode) -> Result<Status, Error> {
        let attribute_path = self.find_attribute()?;
        let mut file = OpenOptions::new()
            .write(true)
            .open(&attribute_path)
            .map_err(|source| Error::Write {
                path: attribute_path.clone(),
                source,
            })?;
        file.write_all(requested.as_str().as_bytes())
            .map_err(|source| Error::Write {
                path: attribute_path.clone(),
                source,
            })?;

        let actual = self.read_mode(&attribute_path)?;
        if actual != requested {
            return Err(Error::Verification { requested, actual });
        }

        Ok(Status {
            mode: actual,
            attribute_path,
        })
    }

    /// Confirms that the mode attribute can be opened for writing without
    /// changing the current mode.
    pub fn check_write_access(&self) -> Result<(), Error> {
        let attribute_path = self.find_attribute()?;
        OpenOptions::new()
            .write(true)
            .open(&attribute_path)
            .map(|_| ())
            .map_err(|source| Error::Write {
                path: attribute_path,
                source,
            })
    }

    fn find_attribute(&self) -> Result<PathBuf, Error> {
        let driver_path = self.sysfs_root.join(DRIVER_PATH);
        let entries = fs::read_dir(&driver_path).map_err(|source| {
            if source.kind() == io::ErrorKind::NotFound {
                Error::DriverMissing(driver_path.clone())
            } else {
                Error::Read {
                    path: driver_path.clone(),
                    source,
                }
            }
        })?;
        let mut attribute = None;

        for entry in entries {
            let entry = entry.map_err(|source| Error::Read {
                path: driver_path.clone(),
                source,
            })?;
            let entry_path = entry.path();
            let file_type = entry.file_type().map_err(|source| Error::Read {
                path: entry_path.clone(),
                source,
            })?;
            if !file_type.is_dir() && !file_type.is_symlink() {
                continue;
            }

            let candidate = entry_path.join(MODE_ATTRIBUTE);
            match fs::metadata(&candidate) {
                Ok(metadata) if metadata.is_file() => {
                    if attribute.replace(candidate).is_some() {
                        return Err(Error::AmbiguousAttribute);
                    }
                }
                Ok(_) => {}
                Err(source) if source.kind() == io::ErrorKind::NotFound => {}
                Err(source) => {
                    return Err(Error::Read {
                        path: candidate,
                        source,
                    });
                }
            }
        }

        attribute.ok_or(Error::AttributeMissing)
    }

    fn read_mode(&self, path: &Path) -> Result<X3dMode, Error> {
        let contents = fs::read_to_string(path).map_err(|source| Error::Read {
            path: path.to_owned(),
            source,
        })?;
        X3dMode::try_from(contents.as_str())
    }
}

impl Default for SysfsController {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::{Error, SysfsController, X3dMode};

    fn fixture(mode: &str) -> (TempDir, SysfsController) {
        let tree = TempDir::new().expect("temporary sysfs tree");
        let device = tree
            .path()
            .join("bus/platform/drivers/amd_x3d_vcache/AMDI0101:00");
        fs::create_dir_all(&device).expect("driver device directory");
        fs::write(device.join("amd_x3d_mode"), mode).expect("mode attribute");
        let controller = SysfsController::at(tree.path());
        (tree, controller)
    }

    #[test]
    fn reports_the_current_mode() {
        let (_tree, controller) = fixture("cache\n");

        let status = controller.status().expect("supported controller");

        assert_eq!(status.mode, X3dMode::Cache);
    }

    #[test]
    fn rejects_an_invalid_kernel_value() {
        let (_tree, controller) = fixture("turbo\n");

        assert!(matches!(controller.status(), Err(Error::InvalidMode(value)) if value == "turbo"));
    }

    #[test]
    fn rejects_a_missing_driver() {
        let tree = TempDir::new().expect("temporary sysfs tree");
        let controller = SysfsController::at(tree.path());

        assert!(matches!(controller.status(), Err(Error::DriverMissing(_))));
    }

    #[test]
    fn rejects_a_missing_attribute() {
        let tree = TempDir::new().expect("temporary sysfs tree");
        fs::create_dir_all(tree.path().join("bus/platform/drivers/amd_x3d_vcache"))
            .expect("driver directory");
        let controller = SysfsController::at(tree.path());

        assert!(matches!(controller.status(), Err(Error::AttributeMissing)));
    }

    #[test]
    fn verifies_a_written_mode() {
        let (_tree, controller) = fixture("cache");

        let status = controller.set_mode(X3dMode::Cache).expect("mode write");

        assert_eq!(status.mode, X3dMode::Cache);
    }

    #[test]
    fn rejects_multiple_mode_attributes() {
        let (tree, controller) = fixture("cache\n");
        let second_device = tree
            .path()
            .join("bus/platform/drivers/amd_x3d_vcache/AMDI0101:01");
        fs::create_dir(&second_device).expect("second driver device directory");
        fs::write(second_device.join("amd_x3d_mode"), "frequency\n")
            .expect("second mode attribute");

        assert!(matches!(
            controller.status(),
            Err(Error::AmbiguousAttribute)
        ));
    }

    #[test]
    fn exposes_stable_error_codes() {
        assert_eq!(Error::AttributeMissing.code(), "attribute_missing");
        assert_eq!(Error::InvalidMode("invalid".into()).code(), "invalid_mode");
    }
}
