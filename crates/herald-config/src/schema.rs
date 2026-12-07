use std::borrow::Cow;
use std::collections::BTreeMap;

use schemars::{JsonSchema, Schema, SchemaGenerator};

use crate::config::Config;
use crate::kinds::Kinds;

use crate::file::{
    AnnounceFile, AppFile, CliFile, DoctorFile, FederationFile, FilesFile, GithubAppFile, HttpFile,
    KindFile, LogFile, MarkersFile, PeerFile, RecordsFile, RenderFile, RouteFile, RunFile,
    ScheduleFile, ServerFile, StatusFile, TemplateFile,
};
use crate::presets::SHIPPED;
use crate::views::BOARD_KEYS;

/// `version`: the one version of the config this herald reads.
struct VersionSchema;

impl JsonSchema for VersionSchema {
    fn schema_name() -> Cow<'static, str> {
        "Version".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        schemars::json_schema!({ "type": "integer", "const": Config::VERSION })
    }
}

/// `[store]`: one store, by its kind: its schema is its kind's.
struct StoreSchema;

impl JsonSchema for StoreSchema {
    fn schema_name() -> Cow<'static, str> {
        STORE.into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        Schema::default()
    }
}

/// `[layers.<host>]`: a host's own store.
#[derive(JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Layer")]
#[allow(dead_code, reason = "read only by the schema's derive")]
struct LayerSchema {
    /// The store the host keeps its records in, in `[store]`'s place.
    store: StoreSchema,
}

/// A destination, by its kind: its schema is its kind's.
struct DestinationSchema;

impl JsonSchema for DestinationSchema {
    fn schema_name() -> Cow<'static, str> {
        DESTINATION.into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        Schema::default()
    }
}

/// A source, by its kind: its schema is its kind's.
struct SourceSchema;

impl JsonSchema for SourceSchema {
    fn schema_name() -> Cow<'static, str> {
        SOURCE.into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        Schema::default()
    }
}

/// A route: its schema is its kind's.
struct RouteSchema;

impl JsonSchema for RouteSchema {
    fn schema_name() -> Cow<'static, str> {
        ROUTE.into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        Schema::default()
    }
}

/// A table adopting a preset: one of the shipped presets with its
/// parameters, or a local preset's file, either with any key a table it
/// writes takes.
struct PresetSchema;

impl JsonSchema for PresetSchema {
    fn schema_name() -> Cow<'static, str> {
        "Preset".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let mut variants: Vec<serde_json::Value> = SHIPPED
            .iter()
            .map(|preset| {
                let mut properties = serde_json::Map::new();
                properties.insert(
                    "use".to_owned(),
                    serde_json::json!({ "description": "The preset it adopts.", "type": "string", "const": preset.name }),
                );
                for parameter in preset.parameters {
                    properties.insert(
                        parameter.key.to_owned(),
                        described(&(parameter.schema)(generator), parameter.described).to_value(),
                    );
                }
                let required: Vec<&str> = std::iter::once("use")
                    .chain(
                        preset
                            .parameters
                            .iter()
                            .filter(|parameter| parameter.required)
                            .map(|parameter| parameter.key),
                    )
                    .collect();
                serde_json::json!({
                    "description": format!("`{}`: {}", preset.name, preset.described),
                    "type": "object",
                    "properties": properties,
                    "required": required,
                })
            })
            .collect();
        variants.push(serde_json::json!({
            "description": "A local preset: a file inside herald.toml's directory, of version 1, writing routes, templates, views, reports and rules only.",
            "type": "object",
            "properties": {
                "use": {
                    "description": "The file, named from herald.toml's directory as `./<path>`.",
                    "type": "string",
                    "pattern": "^\\./",
                },
            },
            "required": ["use"],
        }));
        schemars::json_schema!({
            "description": "A table adopting a preset by `use`, given its parameters and any key a table it writes takes.",
            "oneOf": variants,
        })
    }
}

/// A board: its schema is a report's and a route's to its kind, but for
/// the keys a board gives itself.
struct BoardSchema;

impl JsonSchema for BoardSchema {
    fn schema_name() -> Cow<'static, str> {
        BOARD.into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        Schema::default()
    }
}

/// The schema of a board to the destination whose route schema is
/// `route`: its report's keys, and its route's but those it gives itself.
fn boarded(route: &serde_json::Value, report: &serde_json::Value) -> serde_json::Value {
    let properties: serde_json::Map<String, serde_json::Value> = route["properties"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, _)| !BOARD_KEYS.contains(&key.as_str()))
        .chain(report["properties"].as_object().into_iter().flatten())
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    let required: Vec<serde_json::Value> = route["required"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|key| !BOARD_KEYS.contains(&key.as_str().unwrap_or_default()))
        .cloned()
        .collect();
    let mut board = route.as_object().cloned().unwrap_or_default();
    board.insert("properties".to_owned(), properties.into());
    board.insert("required".to_owned(), required.into());
    board.into()
}

/// A destination's table, tagged by its kind.
#[derive(JsonSchema)]
#[serde(tag = "kind")]
#[allow(dead_code, reason = "read only by the schema's derive")]
enum Tagged<T> {
    #[serde(rename = "")]
    Kind(T),
}

/// A store's options with how long it keeps its records.
#[derive(JsonSchema)]
#[schemars(deny_unknown_fields)]
#[allow(dead_code, reason = "read only by the schema's derive")]
struct Retained<T> {
    #[serde(flatten)]
    options: T,
    #[serde(flatten)]
    records: RecordsFile,
}

/// A destination's options with its quiet hours.
#[derive(JsonSchema)]
#[schemars(deny_unknown_fields)]
#[allow(dead_code, reason = "read only by the schema's derive")]
pub(crate) struct Destined<T> {
    #[serde(flatten)]
    options: T,
    /// Its quiet hours, for every route to it that gives none of its own:
    /// one window, or a list of them. What comes in them is held and
    /// announced when they end; an alert, or a kind or an event a match
    /// `urgent` names takes, never waits (ADR-0096).
    quiet: Option<crate::file::QuietsFile>,
}

/// A route to a destination of one kind.
#[derive(JsonSchema)]
#[schemars(deny_unknown_fields)]
#[allow(dead_code, reason = "read only by the schema's derive")]
struct Routed<T> {
    #[serde(flatten)]
    common: RouteFile,
    #[serde(flatten)]
    own: T,
}

/// The schema's name for a source.
const SOURCE: &str = "Source";
/// The schema's name for a store.
const STORE: &str = "Store";
/// The schema's name for a destination.
const DESTINATION: &str = "Destination";
/// The schema's name for a route.
const ROUTE: &str = "Route";
/// The schema's name for a board.
const BOARD: &str = "Board";
/// The schema's name for a report.
const REPORT: &str = "Report";

/// The schema's name for a value read from the host's environment, which
/// the settings reference shows as the text it stands for (ADR-0006).
pub(crate) const VARIABLE: &str = "Variable";

/// The keys of a schema that hold values, or names, rather than schemas.
const UNSCHEMED: [&str; 6] = [
    "const",
    "enum",
    "default",
    "examples",
    "required",
    "propertyNames",
];

/// `schema` with each text but a kind's, a secret, a secret's name and a
/// preset's name also taking `{ env = "NAME" }`, read from the host's
/// environment (ADR-0006).
fn read_from_env(schema: &mut serde_json::Value) {
    let node = match schema {
        serde_json::Value::Object(node) => node,
        serde_json::Value::Array(items) => {
            items.iter_mut().for_each(read_from_env);
            return;
        }
        _ => return,
    };
    for (key, child) in node.iter_mut() {
        match (key.as_str(), child) {
            ("properties", serde_json::Value::Object(properties)) => properties
                .iter_mut()
                .filter(|(name, _)| !crate::variables::UNREAD.contains(&name.as_str()))
                .for_each(|(_, property)| read_from_env(property)),
            (key, _) if UNSCHEMED.contains(&key) => {}
            (_, child) => read_from_env(child),
        }
    }
    let variable = serde_json::json!({ "$ref": format!("#/$defs/{VARIABLE}") });
    if node.get("type").is_some_and(|kind| kind == "string") && !node.contains_key("const") {
        node.insert("type".to_owned(), serde_json::json!(["string", "object"]));
        if let Some(words) = node.remove("enum") {
            node.insert("else".to_owned(), serde_json::json!({ "enum": words }));
        }
        node.insert("if".to_owned(), serde_json::json!({ "type": "object" }));
        node.insert("then".to_owned(), variable);
        return;
    }
    for branches in ["oneOf", "anyOf"] {
        if let Some(words) = node.get_mut(branches).and_then(|any| any.as_array_mut())
            && words.iter().all(|word| word.get("const").is_some())
        {
            words.push(variable.clone());
        }
    }
}

/// `schema` with null taken out of every type it allows, as TOML has no
/// null: a key left out is how a config gives none.
fn unnulled(schema: &mut Schema) {
    if let Some(types) = schema
        .get_mut("type")
        .and_then(|types| types.as_array_mut())
    {
        types.retain(|kind| kind != "null");
        if let [only] = types.as_slice() {
            let only = only.clone();
            schema.insert("type".to_owned(), only);
        }
    }
    if let Some(any) = schema.get_mut("anyOf").and_then(|any| any.as_array_mut()) {
        any.retain(|branch| branch.get("type").is_none_or(|kind| kind != "null"));
        if let [only] = any.as_slice()
            && let Some(object) = only.as_object().cloned()
        {
            schema.remove("anyOf");
            for (key, value) in object {
                schema.insert(key, value);
            }
        }
    }
    if schema
        .get("default")
        .is_some_and(serde_json::Value::is_null)
    {
        schema.remove("default");
    }
    schemars::transform::transform_subschemas(&mut unnulled, schema);
}

/// `schema`, its description first.
fn described(schema: &Schema, description: &str) -> Schema {
    let mut map = serde_json::Map::new();
    map.insert("description".to_owned(), description.into());
    map.extend(
        schema
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(key, _)| key.as_str() != "description")
            .map(|(key, value)| (key.clone(), value.clone())),
    );
    Schema::from(map)
}

/// The schema of a destination of the kind `name`, with options `T`.
pub(crate) fn tagged<T: JsonSchema>(
    generator: &mut SchemaGenerator,
    name: &str,
    description: &str,
) -> Schema {
    let mut schema = Tagged::<T>::json_schema(generator);
    let mut variant = schema
        .get_mut("oneOf")
        .and_then(|variants| variants.as_array_mut())
        .and_then(Vec::pop)
        .and_then(|variant| Schema::try_from(variant).ok())
        .unwrap_or(schema);
    if let Some(kind) = variant.pointer_mut("/properties/kind/const") {
        *kind = name.into();
    }
    described(&variant, description)
}

/// The schema of a store of the kind `name`, with options `T`, and how long
/// it keeps its records where it is `retained`.
pub(crate) fn store<T: JsonSchema>(
    generator: &mut SchemaGenerator,
    name: &str,
    description: &str,
    retained: bool,
) -> Schema {
    if retained {
        tagged::<Retained<T>>(generator, name, description)
    } else {
        tagged::<T>(generator, name, description)
    }
}

/// The schema of a route to a destination of one kind, with options `T`,
/// kept as the definition `name` and referred to.
pub(crate) fn routed<T: JsonSchema>(
    generator: &mut SchemaGenerator,
    name: &str,
    description: &str,
) -> Schema {
    let schema = described(&Routed::<T>::json_schema(generator), description);
    generator
        .definitions_mut()
        .insert(name.to_owned(), schema.to_value());
    let mut reference = serde_json::Map::new();
    reference.insert("description".to_owned(), description.into());
    reference.insert("$ref".to_owned(), format!("#/$defs/{name}").into());
    Schema::from(reference)
}

/// `herald.toml`: herald's whole config (ADR-0006).
#[derive(JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "herald.toml")]
#[allow(dead_code, reason = "read only by the schema's derive")]
struct FileSchema {
    /// The version of the config: 1.
    version: VersionSchema,
    /// The directories beside its own whose files the config may name: a
    /// template's, a member list's, a block list's or a CA file elsewhere
    /// stops the load (ADR-0092 decision 8).
    files: Option<FilesFile>,
    /// The presets the config adopts, by name: each expanded into the
    /// tables it writes, each of them named `<name>-<table>` (ADR-0092).
    #[serde(default)]
    #[expect(
        clippy::zero_sized_map_values,
        reason = "only the schema's derive reads the map, and the presets' schemas take the value's place"
    )]
    presets: BTreeMap<String, PresetSchema>,
    /// The kinds of event the config declares beside those herald ships, by
    /// name; its apps may announce them.
    #[serde(default)]
    kinds: BTreeMap<String, KindFile>,
    /// The store herald keeps its records in.
    store: StoreSchema,
    /// The store each host named keeps its records in where it is not
    /// `[store]`'s, such as `[layers.worker.store]`, by the host's name as
    /// `herald doctor --layer` writes it (ADR-0002).
    #[serde(default)]
    #[expect(
        clippy::zero_sized_map_values,
        reason = "only the schema's derive reads the map, and the store kinds' schemas take the value's place"
    )]
    layers: BTreeMap<String, LayerSchema>,
    /// The installation's marker key.
    markers: Option<MarkersFile>,
    /// The places herald posts to, by name.
    #[serde(default)]
    #[expect(
        clippy::zero_sized_map_values,
        reason = "only the schema's derive reads the map, and its kinds' schemas take the value's place"
    )]
    destinations: BTreeMap<String, DestinationSchema>,
    /// What herald listens to, by name.
    #[serde(default)]
    #[expect(
        clippy::zero_sized_map_values,
        reason = "only the schema's derive reads the map, and its kinds' schemas take the value's place"
    )]
    sources: BTreeMap<String, SourceSchema>,
    /// Which events go where, rendered how.
    #[serde(default)]
    routes: Vec<RouteSchema>,
    /// The templates routes render with, by name.
    #[serde(default)]
    templates: BTreeMap<String, TemplateFile>,
    /// The HTTP API's apps, by name.
    #[serde(default)]
    apps: BTreeMap<String, AppFile>,
    /// The GitHub Apps sources read as, by name.
    #[serde(default)]
    github_apps: BTreeMap<String, GithubAppFile>,
    /// The views of open pull requests reports and `herald queue` show, by
    /// name; `queue`, over every source, where none replaces it.
    #[serde(default)]
    views: BTreeMap<String, crate::views::ViewFile>,
    /// The merge queues, by name: each a base branch whose pull requests
    /// a writer queues the forge's merge queue or herald's own merges.
    #[serde(default)]
    merge_queues: BTreeMap<String, crate::merging::MergeQueueFile>,
    /// The reports routes name among their sources, by name.
    #[serde(default)]
    reports: BTreeMap<String, crate::views::ReportFile>,
    /// The rules routes name among their sources, by name: each a view
    /// watched once a window, nudging each pull request that waited past a
    /// stage.
    #[serde(default)]
    rules: BTreeMap<String, crate::views::RuleSchema>,
    /// The living boards, by name: each a report and a route that keeps
    /// one post of it, edited each window and pinned.
    #[serde(default)]
    #[expect(
        clippy::zero_sized_map_values,
        reason = "only the schema's derive reads the map, and its kinds' schemas take the value's place"
    )]
    boards: BTreeMap<String, BoardSchema>,
    /// The models tasks ask, by name: each a decision model or a server
    /// speaking OpenAI's chat completions.
    #[serde(default)]
    models: BTreeMap<String, crate::models::ModelFile>,
    /// The teams a view's load counts, by name: each named as a review
    /// request and a CODEOWNERS file name it, such as `org/team`, at most
    /// 200.
    #[serde(default)]
    teams: BTreeMap<String, crate::views::TeamFile>,
    /// The people a press on a post is tied to, by name: each by their id
    /// on each destination that takes presses and their login on each
    /// forge, at most 1000. Nobody links themselves.
    #[serde(default)]
    people: BTreeMap<String, crate::people::PersonFile>,
    /// The closed-set questions views ask of models where their rules
    /// cannot tell, by name.
    #[serde(default)]
    tasks: BTreeMap<String, crate::models::TaskFile>,
    /// How often a driver that keeps its own schedule polls and keeps house.
    schedule: Option<ScheduleFile>,
    /// How `herald server` listens, and what it takes on at once.
    server: Option<ServerFile>,
    /// This herald among other instances: its domain, its keys, and what
    /// its ActivityPub actors take by default.
    federation: Option<FederationFile>,
    /// The other heralds this one trusts, by name.
    #[serde(default)]
    peers: BTreeMap<String, PeerFile>,
    /// How herald's own requests reach the services the config names.
    http: Option<HttpFile>,
    /// How far a template may go as it renders.
    render: Option<RenderFile>,
    /// How a run holds and keeps an announcement.
    announce: Option<AnnounceFile>,
    /// How many routes and sources a run goes through at once, how many
    /// polls of a source in a row may fail before one fails the run, and
    /// how long a poll takes work.
    run: Option<RunFile>,
    /// How doctor judges the config.
    doctor: Option<DoctorFile>,
    /// What herald's commands print.
    cli: Option<CliFile>,
    /// The operator's status page on the server.
    status: Option<StatusFile>,
    /// What herald's log writes, and the secrets kept out of everything
    /// herald writes.
    log: Option<LogFile>,
}

/// The JSON Schema of `herald.toml` with `kinds`, as
/// committed in `herald.schema.json`.
#[must_use]
pub fn schema(kinds: &Kinds) -> String {
    let mut generator = SchemaGenerator::default();
    let mut root = generator.root_schema_for::<FileSchema>();
    let sources: Vec<_> = kinds
        .sources()
        .map(|kind| kind.schema(&mut generator).to_value())
        .collect();
    let stores: Vec<_> = kinds
        .stores()
        .map(|kind| kind.schema(&mut generator).to_value())
        .collect();
    let destinations: Vec<_> = kinds
        .destinations()
        .map(|kind| kind.destination_schema(&mut generator).to_value())
        .collect();
    let routes: Vec<_> = kinds
        .destinations()
        .map(|kind| kind.route_schema(&mut generator).to_value())
        .collect();
    let mut definitions: BTreeMap<String, serde_json::Value> = generator
        .definitions()
        .iter()
        .map(|(name, schema)| (name.clone(), schema.clone()))
        .collect();
    definitions.insert(
        SOURCE.to_owned(),
        serde_json::json!({ "description": "A source, by its kind.", "oneOf": sources }),
    );
    definitions.insert(
        STORE.to_owned(),
        serde_json::json!({ "description": "`[store]`: one store, by its kind.", "oneOf": stores }),
    );
    definitions.insert(
        DESTINATION.to_owned(),
        serde_json::json!({ "description": "A destination, by its kind.", "oneOf": destinations }),
    );
    definitions.insert(
        ROUTE.to_owned(),
        serde_json::json!({
            "description": "A route: what it takes, where it announces, and its destination's own\noptions, as its destination's kind defines them.",
            "anyOf": routes,
        }),
    );
    let report = definitions.get(REPORT).cloned().unwrap_or_default();
    let boards: Vec<serde_json::Value> = routes
        .iter()
        .filter_map(|route| route.get("$ref")?.as_str()?.strip_prefix("#/$defs/"))
        .filter_map(|name| definitions.get(name))
        .map(|route| boarded(route, &report))
        .collect();
    definitions.insert(
        BOARD.to_owned(),
        serde_json::json!({
            "description": "A board: a report's keys, and a living route's to its destination but its id, sources and living, which the board gives itself.",
            "anyOf": boards,
        }),
    );
    root.insert(
        "$defs".to_owned(),
        serde_json::Value::Object(definitions.into_iter().collect()),
    );
    if let Some(layers) = root
        .get_mut("properties")
        .and_then(|properties| properties.get_mut(crate::layers::LAYERS))
        .and_then(serde_json::Value::as_object_mut)
    {
        layers.insert(
            "propertyNames".to_owned(),
            serde_json::json!({ "enum": kinds.host_names() }),
        );
    }
    unnulled(&mut root);
    let mut root = root.to_value();
    read_from_env(&mut root);
    if let Some(definitions) = root
        .get_mut("$defs")
        .and_then(serde_json::Value::as_object_mut)
    {
        definitions.insert(
            VARIABLE.to_owned(),
            serde_json::json!({
                "description": "A value read from the host's environment, as `{ env = \"NAME\" }`: the variable's value, or a value still to fill where it is not set or is empty.",
                "type": "object",
                "properties": {
                    (crate::variables::ENV): {
                        "description": "The variable's name: letters, digits and _, not starting with a digit.",
                        "type": "string",
                        "pattern": "^[A-Za-z_][A-Za-z0-9_]*$"
                    }
                },
                "required": [crate::variables::ENV],
                "additionalProperties": false
            }),
        );
    }
    let root = Schema::try_from(root).unwrap_or_default();
    format!(
        "{}\n",
        serde_json::to_string_pretty(&root).unwrap_or_default()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(JsonSchema)]
    #[schemars(deny_unknown_fields)]
    #[allow(dead_code, reason = "read only by the schema's derive")]
    struct Options {
        path: String,
    }

    #[test]
    fn a_store_lists_how_long_it_keeps_records_only_where_it_is_retained() {
        let mut generator = SchemaGenerator::default();
        for retained in [true, false] {
            let schema = store::<Options>(&mut generator, "kept", "Kept.", retained);
            assert_eq!(
                schema.pointer("/properties/kind/const"),
                Some(&"kept".into())
            );
            assert_eq!(schema.pointer("/description"), Some(&"Kept.".into()));
            assert!(schema.pointer("/properties/path").is_some());
            assert_eq!(
                schema.pointer("/properties/keep_ledger").is_some(),
                retained
            );
        }
    }

    #[test]
    fn every_text_but_a_kind_a_secret_and_a_preset_s_name_takes_a_variable() {
        let mut schema = serde_json::json!({
            "properties": {
                "channel": {"type": "string", "pattern": "^[0-9]+$"},
                "mode": {"type": "string", "enum": ["a", "b"]},
                "words": {"oneOf": [{"type": "string", "const": "a"}, {"const": "b"}]},
                "kind": {"type": "string"},
                "use": {"type": "string"},
                "names": {"type": "array", "items": {"type": "string"}},
                "token": {"properties": {"secret": {"type": "string"}}},
                "fixed": {"type": "string", "const": "x"},
                "retry": {"type": "integer"}
            }
        });
        read_from_env(&mut schema);
        let variable = serde_json::json!({ "$ref": "#/$defs/Variable" });
        let at = |pointer: &str| schema.pointer(pointer).cloned();
        for read in [
            "/properties/channel",
            "/properties/mode",
            "/properties/names/items",
        ] {
            assert_eq!(
                at(&format!("{read}/type")),
                Some(serde_json::json!(["string", "object"])),
                "{read}"
            );
            assert_eq!(
                at(&format!("{read}/then")),
                Some(variable.clone()),
                "{read}"
            );
        }
        assert_eq!(at("/properties/channel/pattern"), Some("^[0-9]+$".into()));
        assert_eq!(
            at("/properties/mode/else"),
            Some(serde_json::json!({ "enum": ["a", "b"] }))
        );
        assert_eq!(at("/properties/mode/enum"), None);
        assert_eq!(at("/properties/words/oneOf/2"), Some(variable));
        for unread in [
            "/properties/kind",
            "/properties/use",
            "/properties/token/properties/secret",
            "/properties/fixed",
            "/properties/retry",
        ] {
            assert_eq!(at(&format!("{unread}/then")), None, "{unread}");
        }
    }

    #[test]
    fn the_values_and_names_a_schema_holds_are_left_as_they_are_written() {
        let text = serde_json::json!({ "type": "string" });
        let mut schema = serde_json::json!({
            "type": "object",
            "propertyNames": text,
            "default": text,
            "examples": [text],
            "enum": [text],
            "const": text,
            "required": ["type"]
        });
        let written = schema.clone();
        read_from_env(&mut schema);
        assert_eq!(schema, written);
    }
}
