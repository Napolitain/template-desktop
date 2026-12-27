//! Build identities. Each one has its own window class and instance lock, so a development build can run beside an installed release.

/// Identifier shared by release builds on every platform.
pub const RELEASE_IDENTIFIER: &str = "io.github.napolitain.template";

/// Which build of Template is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Flavor {
    /// Name shown in the notification area and menu.
    pub name: &'static str,
    /// Window class and instance lock.
    pub identifier: &'static str,
    /// `CalVer` version of a signed release build.
    pub release: Option<&'static str>,
}

impl Flavor {
    /// A build from a source checkout. It never installs release updates.
    pub const DEVELOPMENT: Self = Self {
        name: "Template Dev",
        identifier: "io.github.napolitain.template.dev",
        release: None,
    };

    /// A release build stamped with `version`.
    #[must_use]
    pub const fn release(version: &'static str) -> Self {
        Self {
            name: "Template",
            identifier: RELEASE_IDENTIFIER,
            release: Some(version),
        }
    }

    /// Per-user settings under HKCU, isolated by the build identifier.
    #[must_use]
    pub fn settings_key(self) -> String {
        format!(r"Software\{}", self.identifier)
    }

    /// The identity compiled into this binary. The release workflow sets
    /// `APP_RELEASE_VERSION`; every other build is a development build.
    #[must_use]
    pub const fn compiled() -> Self {
        match option_env!("APP_RELEASE_VERSION") {
            Some(version) => Self::release(version),
            None => Self::DEVELOPMENT,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_and_development_builds_are_distinct() {
        let release = Flavor::release("2026.11.25");
        assert_eq!(release.identifier, RELEASE_IDENTIFIER);
        assert_eq!(release.release, Some("2026.11.25"));
        assert_eq!(release.name, "Template");
        let development = Flavor::DEVELOPMENT;
        assert!(development.release.is_none());
        assert_ne!(development.identifier, RELEASE_IDENTIFIER);
        assert_eq!(
            release.settings_key(),
            r"Software\io.github.napolitain.template"
        );
        assert_eq!(
            development.settings_key(),
            r"Software\io.github.napolitain.template.dev"
        );
    }

    #[test]
    fn source_builds_compile_as_development() {
        let compiled = Flavor::compiled();
        match option_env!("APP_RELEASE_VERSION") {
            Some(version) => assert_eq!(compiled, Flavor::release(version)),
            None => assert_eq!(compiled, Flavor::DEVELOPMENT),
        }
    }
}
