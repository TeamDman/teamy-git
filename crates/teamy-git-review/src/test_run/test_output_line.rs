use super::TestOutputStream;
use facet::Facet;

#[derive(Clone, Debug, PartialEq, Eq, Facet)]
pub struct TestOutputLine {
    pub stream: TestOutputStream,
    pub text: String,
}
