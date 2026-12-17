<!-- roundly-hero:start -->
<p align="center">
  <a href="https://roundly-consulting.com/open-source/docs/enums-for-rust-laravel?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=enums-for-rust-laravel">
    <img src="https://raw.githubusercontent.com/roundly-consulting/enums-for-rust-laravel/main/art/hero.png" alt="Enums for Rust Laravel — Roundly open source" width="100%">
  </a>
</p>
<!-- roundly-hero:end -->

<!-- roundly-badges:start -->
<p align="center">
  <a href="https://crates.io/crates/enums-for-rust-laravel"><img src="https://img.shields.io/crates/v/enums-for-rust-laravel?style=flat-square&label=release" alt="Latest release"></a>
  <a href="https://docs.rs/enums-for-rust-laravel"><img src="https://img.shields.io/docsrs/enums-for-rust-laravel?style=flat-square&label=docs.rs" alt="docs.rs"></a>
  <a href="https://github.com/roundly-consulting/enums-for-rust-laravel/actions/workflows/run-tests.yml"><img src="https://img.shields.io/github/actions/workflow/status/roundly-consulting/enums-for-rust-laravel/run-tests.yml?branch=main&style=flat-square&label=tests" alt="Tests"></a>
  <a href="https://github.com/roundly-consulting/enums-for-rust-laravel/actions/workflows/lint.yml"><img src="https://img.shields.io/github/actions/workflow/status/roundly-consulting/enums-for-rust-laravel/lint.yml?branch=main&style=flat-square&label=lint" alt="Lint"></a>
  <a href="https://donate.stripe.com/dRmeVe8FX5PF1Qd9pXcEw00"><img src="https://img.shields.io/badge/donate-support%20our%20open%20source-F24E29?style=flat-square&logo=stripe&logoColor=white" alt="Donate"></a>
  <a href="https://www.patreon.com/cw/roundly"><img src="https://img.shields.io/badge/patreon-become%20a%20patron-F96854?style=flat-square&logo=patreon&logoColor=white" alt="Patreon"></a>
  <a href="https://roundly-consulting.com/support-us?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=enums-for-rust-laravel#crypto"><img src="https://img.shields.io/badge/crypto-BTC%20%C2%B7%20ETH%20%C2%B7%20BNB%20%C2%B7%20SOL-F7931A?style=flat-square&logo=bitcoin&logoColor=white" alt="Crypto"></a>
</p>
<!-- roundly-badges:end -->

# Enums for Rust Laravel

Labels, select options, lookups and badge presentations for your Rust enums, with labels that
follow the request's language. A case's value is its Serde name, the same text Laravel Rust stores
in the database, so labels, options and columns always agree.

## Installation

Requires Rust 1.99 and Laravel Rust 0.4.

```bash
cargo add enums-for-rust-laravel
```

## Usage

Derive `Helpers` next to Serde (and Laravel's `Enum` when it's a model column):

```rust
use enums_for_rust_laravel::Helpers;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Helpers)]
#[serde(rename_all = "snake_case")]
#[helpers(translated_labels)] // labels from enums.order_status.<value>
pub enum OrderStatus {
    #[helpers(color = "warning")]
    Pending,
    InProgress,
    #[helpers(color = "success")]
    Shipped,
}

fn main() {
    OrderStatus::InProgress.value();          // "in_progress": what the database stores
    OrderStatus::InProgress.label();          // "In Progress", or the sk line in an sk request
    OrderStatus::names();                     // ["Pending", "InProgress", "Shipped"]
    OrderStatus::options();                   // [{value, label, name}, …] for a <select>
    OrderStatus::presentations();             // [{value, label, color}, …] for badges
    OrderStatus::try_from_name("Shipped");    // Some(OrderStatus::Shipped)
    OrderStatus::from_label("Na ceste");      // Ok(OrderStatus::Shipped) in Slovak
    OrderStatus::untranslated(Some("sk"));    // cases still missing a Slovak label
}
```

Labels come from your application's language files, registered once with
`package_toolkit_for_rust_laravel::translation::register_app`:

```json
// lang/sk/enums.json
{"order_status": {"pending": "Čaká na platbu", "shipped": "Na ceste"}}
```

<!-- roundly-docs:start -->
## Documentation

The full documentation (configuration, every feature and its API, and testing) lives on our
website: **[roundly-consulting.com/open-source/docs/enums-for-rust-laravel](https://roundly-consulting.com/open-source/docs/enums-for-rust-laravel?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=enums-for-rust-laravel)**

Release notes are in [CHANGELOG.md](CHANGELOG.md). To contribute, see the
[contributing guide](https://github.com/roundly-consulting/.github/blob/main/CONTRIBUTING.md).
<!-- roundly-docs:end -->

<!-- roundly-support:start -->
## Support our work

This crate is free and open source, built and maintained by
[Roundly Consulting](https://roundly-consulting.com/open-source?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=enums-for-rust-laravel).
If it saves you time, please consider supporting our open-source work — a one-time donation, a
monthly pledge on Patreon or a crypto donation helps fund maintenance, new features and new
packages.

<a href="https://donate.stripe.com/dRmeVe8FX5PF1Qd9pXcEw00"><img src="https://img.shields.io/badge/Donate-Support%20Roundly%20open%20source-F24E29?style=for-the-badge&logo=stripe&logoColor=white" alt="Donate to Roundly open source"></a>
<a href="https://www.patreon.com/cw/roundly"><img src="https://img.shields.io/badge/Patreon-Become%20a%20patron-F96854?style=for-the-badge&logo=patreon&logoColor=white" alt="Become a patron on Patreon"></a>
<a href="https://roundly-consulting.com/support-us?utm_source=github&utm_medium=readme&utm_campaign=open-source&utm_content=enums-for-rust-laravel#crypto"><img src="https://img.shields.io/badge/Crypto-BTC%20%C2%B7%20ETH%20%C2%B7%20BNB%20%C2%B7%20SOL-F7931A?style=for-the-badge&logo=bitcoin&logoColor=white" alt="Donate crypto: BTC, ETH, BNB or SOL"></a>
<!-- roundly-support:end -->

## License

The MIT License (MIT). See [LICENSE.md](LICENSE.md).
