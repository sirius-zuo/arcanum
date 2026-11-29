use arcanum_core::ArcanumConfig;
use arcanum_engine::ArcanumEngineBuilder;

#[tokio::test]
async fn engine_profiles_are_isolated() {
    let config: ArcanumConfig = serde_json::from_value(serde_json::json!({
        "model_routing": {
            "default_profile": "one",
            "profiles": {"one": {}, "two": {}}
        }
    }))
    .unwrap();
    let make = |name| {
        ArcanumEngineBuilder::new(config.clone())
            .auth_secret("a-32-char-secret-for-testing-ok!")
            .model_profile(name)
            .version_store(std::sync::Arc::new(
                arcanum_core::traits::NoOpDocumentVersionStore,
            ))
    };
    let one = make("one").build().await.unwrap();
    let two = make("two").build().await.unwrap();
    assert_eq!(one.models().profile.as_deref(), Some("one"));
    assert_eq!(two.models().profile.as_deref(), Some("two"));
}

#[test]
fn equal_width_different_space_isolated() {
    use arcanum_engine::model_routing::EmbeddingIdentity;
    let first = EmbeddingIdentity::new("test", "http://localhost:8881", "model-v1", 3);
    let second = EmbeddingIdentity::new("test", "http://localhost:8882", "model-v1", 3);
    let renamed = EmbeddingIdentity::new("test", "http://localhost:8881/", "model-v1", 3);
    assert_ne!(first.namespace(), second.namespace());
    assert_eq!(first.namespace(), renamed.namespace());
}
