# Changelog

All notable changes to `enums-for-rust-laravel` are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## 0.2.0 - 2026-12-17

### Changed

- Builds on Laravel Rust 0.4 (`laravel-rust = "0.4"`); `enums-for-rust-laravel-macros` moves to 0.2.0 with it.

## 0.1.0 - 2026-12-16

### Changed

- Builds on Laravel Rust 0.3 (`laravel-rust = "0.3"`).

### Fixed

- `headline()` uses the full Unicode `Case_Ignorable` set, as PHP's `mb_convert_case` does, so marks, format characters and modifier letters no longer split a word (`a\u{1DC4}b`, `a·b`, `ᴬa`).
- A label line that reads back as its key (`""` or `"0"`) counts as missing, as in PHP: `label()` shows the headline and `untranslated()` lists the case. A value holding a `.` is looked up like any other instead of always reported missing.
- The duplicate-value check models what `value()` returns: a case Serde tags, leaves untagged or skips is known by its name, raw identifiers (`r#struct`) are named without the prefix, `5` and `"5"` collide, and the default label group snake-cases before ASCII capitals only (`StavÚčtu` is `stavúčtu`).
- The README example compiles: its calls sit in `fn main`.

### Added

- First release: the Rust twin of [`enums-for-laravel`](https://github.com/roundly-consulting/enums-for-laravel) for Laravel Rust 0.3.
- `headline()` matches PHP's `Str::headline` for Greek final sigma, Georgian, Armenian ligatures,
  iota subscripts and Roman numerals / circled letters (pinned by the PHP-generated golden).
- `#[derive(Helpers)]` rejects two cases with the same value at compile time and accepts
  `value = -9223372036854775808` (`i64::MIN`).
- A label's headline JSON line is read in the current locale only, never the fallback locale's,
  as PHP's translator does.
