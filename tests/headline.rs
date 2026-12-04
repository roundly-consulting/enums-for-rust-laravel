//! The headline matches the PHP twin's labels for every golden input.

use enums_for_rust_laravel::headline;

#[test]
fn headlines_match_the_php_twin() {
    let goldens = testing_for_rust_laravel::goldens::json(env!("CARGO_MANIFEST_DIR"), "contract/headlines.json");
    let mut mismatches = Vec::new();
    for case in goldens.as_array().expect("an array") {
        let input = case["input"].as_str().expect("input");
        let expected = case["headline"].as_str().expect("headline");
        let actual = headline(input);
        if actual != expected {
            mismatches.push(format!("{input:?}: expected {expected:?}, got {actual:?}"));
        }
    }
    assert!(mismatches.is_empty(), "headline mismatches:\n{}", mismatches.join("\n"));
}
