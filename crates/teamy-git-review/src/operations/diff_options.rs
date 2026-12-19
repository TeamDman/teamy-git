/// Select optional line annotations and surrounding unchanged rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DiffOptions {
    pub context: Option<usize>,
    pub syntax: bool,
    pub inline: bool,
    pub split: bool,
}
