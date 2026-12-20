use arbitrary::Arbitrary;
use facet::Facet;

#[derive(Arbitrary, Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Facet)]
#[facet(rename_all = "kebab-case")]
#[repr(u8)]
pub enum ClassView {
    /// Show changed methods, retained instruction bytes and line tables.
    #[default]
    Bytecode,
    /// Show differing 16-byte blocks of the original class files.
    Raw,
    /// Generate Java for this class with the configured local Vineflower.
    Source,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Facet)]
pub struct MethodKey {
    pub name: String,
    pub descriptor: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Facet)]
pub struct ClassSelection {
    pub view: ClassView,
    pub method: Option<MethodKey>,
}

impl ClassSelection {
    /// Parse the shared CLI and live window class controls.
    /// # Errors
    /// Rejects incomplete method identities and selections in a raw byte view.
    pub fn parse(
        view: Option<ClassView>,
        name: Option<String>,
        descriptor: Option<String>,
    ) -> eyre::Result<Option<Self>> {
        if view.is_none() && name.is_none() && descriptor.is_none() {
            return Ok(None);
        }
        let method = match (name, descriptor) {
            (Some(name), Some(descriptor)) => Some(MethodKey { name, descriptor }),
            (None, None) => None,
            _ => {
                eyre::bail!(
                    "Select a method with both --method and --descriptor, e.g. --method value --descriptor '(I)I'."
                );
            }
        };
        let selection = Self {
            view: view.unwrap_or_default(),
            method,
        };
        selection.validate()?;
        Ok(Some(selection))
    }

    /// # Errors
    /// Rejects a method filter on a raw class and empty identities.
    pub fn validate(&self) -> eyre::Result<()> {
        if let Some(method) = &self.method {
            eyre::ensure!(
                self.view != ClassView::Raw,
                "The raw view compares the entire class. Omit the method selection."
            );
            eyre::ensure!(
                !method.name.is_empty() && !method.descriptor.is_empty(),
                "Provide a JVM method name and descriptor."
            );
        }
        Ok(())
    }
}
