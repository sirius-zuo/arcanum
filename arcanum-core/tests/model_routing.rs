use arcanum_core::config::ArcanumConfig;

#[test]
fn selects_profiles_and_resolves_catalog_references() {
    let doc = r#"
[model_routing]
default_profile = "one"
[model_routing.providers.remote]
adapter = "openai"
api_key_env = "EXAMPLE_API_KEY"
[model_routing.models.vectors]
provider = "remote"
model = "unfamiliar-embedding-id"
dimension = 3
[model_routing.profiles.one]
embedding = "vectors"
[model_routing.profiles.two]
"#;
    let config: ArcanumConfig = toml::from_str(doc).unwrap();
    let routing = config.model_routing.unwrap();
    let one = routing.select(None, None).unwrap();
    assert_eq!(
        one.embedding.unwrap().model.model,
        "unfamiliar-embedding-id"
    );
    assert_eq!(routing.select(None, Some("two")).unwrap().name, "two");
    assert_eq!(
        routing.select(Some("one"), Some("two")).unwrap().name,
        "one"
    );
    assert!(routing.select(Some("missing"), None).is_err());
    let yaml = serde_yaml::to_string(&routing).unwrap();
    let parsed: arcanum_core::model_routing::ModelRoutingConfig =
        serde_yaml::from_str(&yaml).unwrap();
    assert_eq!(parsed, routing);
}

#[test]
fn rejects_an_unregistered_judge() {
    let routing: arcanum_core::model_routing::ModelRoutingConfig = toml::from_str(
        r#"
default_profile = "hosted"
[profiles.hosted]
judge = "missing"
"#,
    )
    .unwrap();
    let error = routing.select(None, None).unwrap_err().to_string();
    assert!(error.contains("hosted") && error.contains("judge"));
}

#[test]
fn rejects_superseded_settings_when_a_profile_is_present() {
    for section in [
        "[embedding]\nmodel_id = \"old\"",
        "[enrichment]\nentity_extraction_provider = \"old\"",
        "[generate]\ndefault_generator = \"old\"",
        "[generate.generators.old]\nmodel = \"old\"",
        "[verify]\njudge = \"old\"",
        "[atlas]\ndefault_model_profile = \"old\"",
    ] {
        let doc = format!(
            "{section}\n[model_routing]\ndefault_profile = \"new\"\n[model_routing.profiles.new]"
        );
        assert!(toml::from_str::<ArcanumConfig>(&doc).is_err(), "{section}");
    }
}
