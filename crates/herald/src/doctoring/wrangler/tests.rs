use super::*;

#[test]
fn the_worker_s_file_is_read_where_it_is_named_or_else_beside_the_config() {
    assert_eq!(path("deploy/herald.toml", None), "deploy/wrangler.toml");
    assert_eq!(path("", None), BESIDE);
    assert_eq!(
        path("deploy/herald.toml", Some("worker.toml")),
        "worker.toml"
    );
}

#[test]
fn each_durable_object_bound_with_its_class_and_the_ai_binding_are_read() {
    let worker = read(
        "wrangler.toml",
        "[ai]\nbinding = \"AI\"\n\n[[durable_objects.bindings]]\nname = \"HERALD_STORE\"\nclass_name = \"Herald\"\n\n[[durable_objects.bindings]]\nname = \"UNCLASSED\"\n",
    )
    .unwrap();
    assert_eq!(
        worker.objects,
        [("HERALD_STORE".to_owned(), "Herald".to_owned())]
    );
    assert_eq!(worker.ai.as_deref(), Some("AI"));
}
