use schemars::JsonSchema;
use serde::Deserialize;

/// The versions a route takes: a glob, or a table naming a glob or a
/// regular expression and what it leaves out.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
#[serde(rename = "Versions")]
pub(crate) enum VersionsFile {
    /// A glob the whole version matches, in which `*` stands for any run of
    /// characters and `?` for any one, such as `"*.*.*"`, which leaves out
    /// a Docker Hub tag such as `latest`.
    Glob(String),
    /// A glob or a regular expression, and what is left out.
    Chosen(ChosenVersionsFile),
}

/// The versions a route takes, chosen by a glob or a regular expression,
/// less what `not` names.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[serde(rename = "ChosenVersions")]
pub(crate) struct ChosenVersionsFile {
    /// A glob the whole version matches, in which `*` stands for any run of
    /// characters and `?` for any one; exclusive with `regex`.
    pub(crate) glob: Option<String>,
    /// A regular expression the whole version matches, such as
    /// `'\d+\.\d+\.\d+'`, which leaves out `2.8.4-alpine` and `latest`;
    /// exclusive with `glob`. Every version where both are absent.
    #[schemars(example = r"\d+\.\d+\.\d+")]
    pub(crate) regex: Option<String>,
    /// The versions left out, whatever `glob` or `regex` takes, written as
    /// `versions` is and holding no `not` of its own, such as `not = {
    /// regex = '.*-(alpine|builder)' }`.
    pub(crate) not: Option<Box<VersionsFile>>,
}
