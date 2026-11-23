//! The challenges lang (`FC`): name, description and icon of each challenge.

#[test]
fn challenges_are_read_from_the_lang() {
    use retro_data::typed_lang::{challenges, Challenge};
    let json =
        r#"{"formato": "idioma-1", "variaveis": {"FC": {"1": {"n": "Zumbi", "d": "Um PM por turno.", "g": 11}}}}"#;
    let lang = retro_data::destination::lang_from_json(json).unwrap();
    let c = challenges(&lang);
    assert_eq!(c[&1], Challenge { name: "Zumbi".into(), description: "Um PM por turno.".into(), icon: 11 });
}
