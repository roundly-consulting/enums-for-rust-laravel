//! The headline matches the PHP twin's labels for every golden input.

use enums_for_rust_laravel::headline;

#[test]
fn b17_a18_headlines_match_the_php_twin() {
    let goldens = testing_for_rust_laravel::goldens::json(env!("CARGO_MANIFEST_DIR"), "contract/headlines.json");
    let cases = goldens.as_array().expect("an array");
    // B17/A18 added Greek final sigma, Georgian, Armenian ligatures, iota subscripts, Roman
    // numerals, circled letters and the combining iota subscript to the PHP fixture.
    assert_eq!(cases.len(), 77, "the golden holds every case the PHP twin pins");

    let mut mismatches = Vec::new();
    for case in cases {
        let input = case["input"].as_str().expect("input");
        let expected = case["headline"].as_str().expect("headline");
        let actual = headline(input);
        if actual != expected {
            mismatches.push(format!("{input:?}: expected {expected:?}, got {actual:?}"));
        }
    }
    assert!(mismatches.is_empty(), "headline mismatches:\n{}", mismatches.join("\n"));
}
