//! The helpers on derived enums.

use enums_for_rust_laravel::{EnumError, EnumValue, Helpers};
use laravel::testing::prelude::*;
use package_toolkit_for_rust_laravel::{locale, translation};
use serde::{Deserialize, Serialize};
use serde_json::json;

static LANG: laravel::embed::Embedded = laravel::embed!("tests/fixtures/lang");

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Helpers)]
#[serde(rename_all = "snake_case")]
enum Status {
    Pending,
    InProgress,
    #[helpers(color = "success")]
    Paid,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Helpers)]
#[serde(rename_all = "snake_case")]
#[helpers(translated_labels)]
enum OrderStatus {
    #[helpers(color = "warning")]
    Pending,
    Shipped,
    Delivered,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Helpers)]
#[helpers(translated_labels = "enums.priority")]
enum Priority {
    #[helpers(value = 5)]
    High,
    #[helpers(value = -1)]
    Low,
    #[helpers(value = 0)]
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Helpers)]
#[serde(rename_all = "kebab-case")]
#[helpers(label_with = custom_label)]
enum Custom {
    HotNews,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // `label_with` functions take `&Self`
fn custom_label(case: &Custom) -> String {
    format!("Custom {}", case.value())
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Helpers)]
enum Empty {}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Helpers)]
#[serde(rename_all = "snake_case")]
enum Release {
    #[helpers(value = "v1.0")]
    V1,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Helpers)]
enum Extreme {
    #[helpers(value = -9223372036854775808)]
    Min,
    #[helpers(value = 9223372036854775807)]
    Max,
}

#[test]
fn a19_values_span_the_whole_i64_range() {
    assert_eq!(
        Extreme::values(),
        vec![EnumValue::Int(i64::MIN), EnumValue::Int(i64::MAX)]
    );
    assert_eq!(Extreme::try_from_value(i64::MIN), Some(Extreme::Min));
    assert_eq!(Extreme::to_options().len(), Extreme::count());
}

fn create() -> Application {
    translation::register_app(&LANG);
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_LOCALE", "en"), ("APP_FALLBACK_LOCALE", "en")])
        .with_config(package_toolkit_for_rust_laravel::configure)
        .create()
}

#[test]
fn values_names_and_cases() {
    assert_eq!(
        Status::values(),
        vec![EnumValue::from("pending"), "in_progress".into(), "paid".into()]
    );
    assert_eq!(Status::names(), vec!["Pending", "InProgress", "Paid"]);
    assert_eq!(Status::count(), 3);
    assert_eq!(Status::cases(), &[Status::Pending, Status::InProgress, Status::Paid]);
    assert_eq!(Priority::High.value(), 5);
    assert_eq!(Priority::Low.value(), EnumValue::Int(-1));
    assert_eq!(Empty::count(), 0);
    assert_eq!(Empty::random(), None);
    assert!(Status::cases().contains(&Status::random().unwrap()));
}

#[test]
fn headline_labels_without_translations() {
    assert_eq!(Status::InProgress.label(), "In Progress");
    assert_eq!(Status::labels(), vec!["Pending", "In Progress", "Paid"]);
    assert_eq!(Priority::Low.label(), "-1");
    assert_eq!(Priority::None.label(), "0");
    assert_eq!(Custom::HotNews.label(), "Custom hot-news");
}

#[test]
fn options_presentations_and_maps() {
    assert_eq!(
        serde_json::to_value(Status::options()).unwrap(),
        json!([
            {"value": "pending", "label": "Pending", "name": "Pending"},
            {"value": "in_progress", "label": "In Progress", "name": "InProgress"},
            {"value": "paid", "label": "Paid", "name": "Paid"},
        ])
    );
    assert_eq!(
        serde_json::to_value(Status::Paid.presentation()).unwrap(),
        json!({"value": "paid", "label": "Paid", "color": "success"})
    );
    assert_eq!(Status::Pending.presentation().color, None);
    assert_eq!(Status::presentations().len(), 3);
    assert_eq!(
        serde_json::Value::Object(Status::to_options()),
        json!({"pending": "Pending", "in_progress": "In Progress", "paid": "Paid"})
    );
    assert_eq!(serde_json::to_value(Priority::options()).unwrap()[0]["value"], json!(5));
}

#[test]
fn lookups() {
    assert_eq!(Status::from_name("Paid"), Ok(Status::Paid));
    assert_eq!(Status::try_from_name("Nope"), None);
    assert_eq!(
        Status::from_name("Nope").unwrap_err().to_string(),
        "No case named [Nope] exists on enum [Status]."
    );
    assert_eq!(Status::from_label("In Progress"), Ok(Status::InProgress));
    assert!(matches!(Status::from_label("x"), Err(EnumError::LabelNotFound { .. })));
    assert!(Status::has_name("Pending"));
    assert!(Status::has_value("paid"));
    assert!(!Status::has_value("Paid"));
    assert!(Priority::has_value(5));
    assert!(!Priority::has_value("5"));
    assert_eq!(Priority::try_from_value(-1), Some(Priority::Low));
    assert!(Status::Paid.is_in(&[Status::Pending, Status::Paid]));
    assert!(!Status::Paid.is_in(&[Status::Pending]));
}

#[test]
fn untranslated_needs_translated_labels() {
    assert_eq!(
        Status::untranslated(Some("sk")),
        Err(EnumError::LabelsNotTranslated { enum_name: "Status" })
    );
}

#[laravel::test(app = create)]
#[allow(clippy::unused_async)]
async fn translated_labels_follow_the_locale(app: Application) {
    let _ = &app;
    assert_eq!(OrderStatus::Pending.label(), "Awaiting payment");
    assert_eq!(OrderStatus::Shipped.label(), "Shipped");

    locale::set("sk");
    assert_eq!(OrderStatus::Pending.label(), "Čaká na platbu");
    assert_eq!(OrderStatus::Shipped.label(), "Na ceste");
    assert_eq!(OrderStatus::Delivered.label(), "Delivered");
    assert_eq!(OrderStatus::from_label("Na ceste"), Ok(OrderStatus::Shipped));
    assert_eq!(Priority::High.label(), "Vysoká");
    assert_eq!(Priority::Low.label(), "Nízka");
    assert_eq!(Status::Paid.label(), "Zaplatené");
    assert_eq!(OrderStatus::Pending.presentation().label, "Čaká na platbu");
    assert_eq!(OrderStatus::Pending.presentation().color, Some("warning"));

    assert_eq!(OrderStatus::untranslated(None), Ok(vec![OrderStatus::Delivered]));
    assert_eq!(
        OrderStatus::untranslated(Some("en")),
        Ok(vec![OrderStatus::Shipped, OrderStatus::Delivered])
    );
    assert_eq!(Priority::untranslated(Some("sk")), Ok(vec![Priority::None]));
    assert_eq!(Release::V1.value(), "v1.0");
}

#[test]
fn the_runtime_dependencies_follow_the_policy() {
    testing_for_rust_laravel::deps::assert_runtime_deps_allowed(env!("CARGO_MANIFEST_DIR"), &[]);
    testing_for_rust_laravel::manifest::assert_manifest_conforms(env!("CARGO_MANIFEST_DIR"));
}

#[test]
fn enum_values_compare_display_and_serialize() {
    assert_eq!(EnumValue::from(String::from("a")), "a");
    assert_eq!(EnumValue::Int(5).to_string(), "5");
    assert_eq!(EnumValue::from("a").to_string(), "a");
    assert_ne!(EnumValue::Int(5), "5");
    assert_ne!(EnumValue::from("5"), 5);
    assert_eq!(serde_json::to_value(EnumValue::Int(-1)).unwrap(), json!(-1));
    assert_eq!(serde_json::to_value(EnumValue::from("x")).unwrap(), json!("x"));
    assert_eq!(
        serde_json::Value::Object(Priority::to_options()),
        json!({"5": "5", "-1": "-1", "0": "0"})
    );
}

#[test]
fn errors_name_the_enum() {
    assert_eq!(
        Status::from_label("Nope").unwrap_err().to_string(),
        "No case labelled [Nope] exists on enum [Status]."
    );
    assert_eq!(
        Status::untranslated(None).unwrap_err().to_string(),
        "Enum [Status] doesn't use #[helpers(translated_labels)]."
    );
    assert_eq!(Status::Pending.option().name, "Pending");
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Helpers)]
#[serde(rename_all = "snake_case")]
#[helpers(translated_labels = "enums.release")]
enum Release2 {
    #[serde(rename = "v1.0")]
    V1,
}

#[laravel::test(app = create)]
#[allow(clippy::unused_async)]
async fn cr5_values_with_dots_translate_like_any_other(app: Application) {
    let _ = &app;
    assert_eq!(Release2::untranslated(Some("en")), Ok(vec![Release2::V1]));
    assert_eq!(Release2::V1.label(), "V1.0");

    // PHP's `hasForLocale` finds the line, so the case isn't reported missing.
    assert_eq!(Release2::untranslated(Some("sk")), Ok(vec![]));
    locale::set("sk");
    assert_eq!(Release2::V1.label(), "Verzia 1");
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Helpers)]
#[serde(rename_all = "snake_case")]
#[helpers(translated_labels = "enums.review")]
enum Review {
    Blank,
    Zero,
}

#[laravel::test(app = create)]
#[allow(clippy::unused_async)]
async fn cr1_a_line_equal_to_its_key_is_missing(app: Application) {
    let _ = &app;
    // `""` and `"0"` read back as the key (PHP's `$line ?: $key`); PHP treats that as no line.
    assert_eq!(Review::untranslated(Some("sk")), Ok(vec![Review::Blank, Review::Zero]));
    locale::set("sk");
    assert_eq!(Review::Blank.label(), "Blank");
    assert_eq!(Review::Zero.label(), "Zero");
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Helpers)]
enum Stage {
    Drafting,
}

#[laravel::test(app = create)]
#[allow(clippy::unused_async)] // the test app needs an async test
async fn b7_a6_json_labels_never_fall_back_to_another_locale(app: Application) {
    let _ = &app;
    assert_eq!(Stage::Drafting.label(), "Being drafted");

    // PHP's `readable()` asks the translator for the headline: a JSON line only counts in the
    // requested locale, so `sk` without the line reads the headline, not the English line.
    locale::set("sk");
    assert_eq!(Stage::Drafting.label(), "Drafting");
}
