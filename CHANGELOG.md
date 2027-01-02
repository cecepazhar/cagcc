# Changelog

All notable changes to CAGCC will be documented in this file.

## [0.1.3] - 2027-01-02
### Fixed
- Invoice public link now accepts base64url tokens with '=' padding from GCC.

## [0.1.2-dev] - 2026-12-25
### Added
- Copy an invoice's public link, shorten it with bit.my.id, and pick catalogue items on invoices.
- Issue CALakon Pro, CAStudio Pro and the CAStudio + CALakon bundle from the Licenses page.

## [0.1.1-dev] - 2026-12-25
### Added
- GCC server integration: clients, invoices, transactions, licences and billing.
- Create, edit and archive projects; create, edit, publish and delete content.
- Pagination and per-page filters on list pages.
- bit.my.id link shortening: public invoice links from Finance, and any link from the header menu.

### Fixed
- The sign-in screen shows the real app version.

## [0.1.0-dev] - 2026-10-04
### Added
- Multi-profile architecture with RBAC permissions and PIN unlock.
- SQLCipher encryption with Argon2id DEK key-wrapping & BIP-39 recovery phrases.
- Svelte 5 runes UI with dark/light theming, titlebar controls, and i18n dictionaries.
- Generic AI context scrubber and assistant panel.
- Generic sync table structures with UUIDv7 IDs, monotonic revs, and change_log audit triggers.
- `caf-xtask` developer tooling (`codegen`, `guard`, `new-app`).

### Architecture
- Decoupled terminal and networking modules into clean, generic modular slices.
- Rewrote vault initialization with secure dual-slot key-wrapping.
- Ported frontend stores to Svelte 5 Runes.
