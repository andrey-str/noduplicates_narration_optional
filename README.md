# noduplicates_narration_optional

A Rustledger WASM plugin that detects duplicate transactions with optional narration ignoring. Perfect for import workflows where transaction narration contains volatile data like timestamps, terminal IDs, or bank-specific noise.

## Overview

This plugin extends Rustledger's duplicate detection capabilities by allowing you to ignore narration differences when identifying structural duplicates. By default, it behaves like the native `noduplicates` plugin—comparing all transaction fields including narration. With configuration, you can exclude narration from the comparison while still detecting duplicates based on date, accounts, amounts, and other structural elements.

Unlike deletion-based plugins, this plugin reports duplicates as errors and **keeps all transactions unchanged**, following Rustledger's validator pattern.

## Features

- **Flexible Duplicate Detection**
  - Default mode: includes narration (standard structural duplicate detection)
  - Optional mode: ignores narration for structural-only comparison
  
- **Non-Destructive Reporting**
  - Reports duplicates as plugin errors
  - All directives remain unchanged in output
  - Complies with Rustledger's validator pattern
  
- **Configurable**
  - Simple string configuration: `include_narration=false`
  - Alternative syntax: `exclude_narration=true`, `ignore_narration`, `narration=off`
  - Supports multiple boolean formats: `true/false`, `yes/no`, `on/off`, `1/0`

- **Well-Tested**
  - 15 comprehensive unit tests
  - Integration tests with real Beancount ledgers
  - Tests cover edge cases: tag ordering, posting order, metadata handling

## Use Cases

### Import Workflows

When importing transactions from multiple sources, narration often varies between runs due to:
- Bank transaction timestamps or UTC conversion
- Terminal IDs or authorization codes  
- Route numbers or reference IDs
- Import metadata or processing notes

This plugin helps identify structural duplicates while ignoring these noisy differences:

```beancount
plugin "./plugins/noduplicates_narration_optional.wasm" "include_narration=false"
```

### Ledger Reconciliation

Compare transactions across ledger files without being tripped up by narration changes:

```beancount
; Main ledger with canonical narration
plugin "./plugins/noduplicates_narration_optional.wasm"

; Import ledger with different narration
plugin "./plugins/noduplicates_narration_optional.wasm" "include_narration=false"
```

## Building

### Prerequisites

- Rust 1.80+ (check with `rustc --version`)
- WASM target installed: `rustup target add wasm32-unknown-unknown`
- Rustledger 0.15.x (check with `rledger --version`)

### Build Steps

```bash
# Clone or extract this repository
cd noduplicates_narration_optional

# Run unit tests
cargo test

# Build release WASM binary
cargo build --target wasm32-unknown-unknown --release

# Verify the binary
ls -lh target/wasm32-unknown-unknown/release/noduplicates_narration_optional.wasm
```

The compiled plugin will be at:
```
target/wasm32-unknown-unknown/release/noduplicates_narration_optional.wasm
```

## Installation

1. Build the plugin (see above)
2. Copy the WASM binary to your Rustledger plugins directory:
   ```bash
   cp target/wasm32-unknown-unknown/release/noduplicates_narration_optional.wasm \
      ~/.config/rustledger/plugins/
   ```
3. Reference it in your ledger file (see usage below)

## Usage

### Basic Usage (Default Mode)

Include narration in duplicate detection:

```beancount
option "operating_currency" "USD"

plugin "./plugins/noduplicates_narration_optional.wasm"

2026-06-08 open Assets:Bank USD
2026-06-08 open Expenses:Transport USD

2026-06-08 * "Bus" "Morning ride"
  Expenses:Transport   2.50 USD
  Assets:Bank         -2.50 USD

2026-06-08 * "Bus" "Evening ride"
  Expenses:Transport   3.00 USD
  Assets:Bank         -3.00 USD
```

Result: ✓ No errors (different narration and amounts)

### Narration-Ignored Mode

Ignore narration when detecting duplicates:

```beancount
option "operating_currency" "USD"

plugin "./plugins/noduplicates_narration_optional.wasm" "include_narration=false"

2026-06-08 open Assets:Bank USD
2026-06-08 open Expenses:Transport USD

2026-06-08 * "Bus" "Morning ride at 10:01"
  Expenses:Transport   2.50 USD
  Assets:Bank         -2.50 USD

2026-06-08 * "Bus" "Morning ride at 10:15"
  Expenses:Transport   2.50 USD
  Assets:Bank         -2.50 USD
```

Result: ✗ Error: `Duplicate transaction: 2026-06-08 "Morning ride at 10:15" (narration ignored)`

The second transaction is flagged as a duplicate because the date, accounts, and amounts match—narration differences are ignored.

## Configuration

### Option Names

Any of these option names work identically (they're aliases):

```beancount
plugin "./path/to/plugin.wasm" "include_narration=false"
plugin "./path/to/plugin.wasm" "exclude_narration=true"
plugin "./path/to/plugin.wasm" "ignore_narration=true"
plugin "./path/to/plugin.wasm" "narration=false"
```

### Boolean Values

All of these evaluate to `true`:
- `true`, `True`, `TRUE`
- `yes`, `Yes`, `YES`
- `1`
- `on`, `On`, `ON`
- Bare option name (e.g., `exclude_narration` = `exclude_narration=true`)

All of these evaluate to `false`:
- `false`, `False`, `FALSE`
- `no`, `No`, `NO`
- `0`
- `off`, `Off`, `OFF`

### Default Behavior

If no configuration is provided, the plugin defaults to `include_narration=true`:

```beancount
plugin "./plugins/noduplicates_narration_optional.wasm"
; Same as:
plugin "./plugins/noduplicates_narration_optional.wasm" "include_narration=true"
```

## How Duplicates Are Detected

The plugin computes a structural hash of each transaction including:

**Always Included:**
- Transaction date
- Transaction flag (`*`, `!`)
- Payee (if present)
- Tags (sorted and deduplicated)
- Links (sorted and deduplicated)
- Posting count and order
- Posting details:
  - Account name
  - Units (amount and currency)
  - Cost basis (if present)
  - Price annotation (if present)
  - Posting flag (if present)

**Conditionally Included:**
- **Narration** (only when `include_narration=true`, the default)

**Explicitly Excluded:**
- Transaction metadata
- Posting metadata
- Source filename/line numbers
- Posting spans

This design matches Rustledger's native `noduplicates` behavior while adding the flexibility to ignore narration when desired.

## Error Messages

The plugin reports errors in the format:

```
Duplicate transaction: [DATE] "[NARRATION]"
```

Or with narration ignored:

```
Duplicate transaction: [DATE] "[NARRATION]" (narration ignored)
```

Examples:
```
Duplicate transaction: 2026-06-08 "Morning coffee" (narration ignored)
Duplicate transaction: 2026-06-08 "Paycheck"
```

## Testing

### Unit Tests

```bash
cargo test
```

Expected output:
```
running 15 tests
test result: ok. 15 passed; 0 failed
```

### Integration Tests

Integration test ledgers are in the `integration/` directory:

```bash
# Test default behavior (should pass - no errors)
rledger check integration/default_includes_narration.beancount

# Test narration-ignored mode (should report duplicate)
rledger check integration/ignore_narration_detects_duplicate.beancount
```

## Project Structure

```
noduplicates_narration_optional/
├── Cargo.toml                    # Project manifest and dependencies
├── Cargo.lock                    # Dependency lock file
├── src/
│   └── lib.rs                    # Complete plugin implementation (~550 lines)
├── integration/
│   ├── default_includes_narration.beancount
│   └── ignore_narration_detects_duplicate.beancount
├── target/
│   └── wasm32-unknown-unknown/
│       └── release/
│           └── noduplicates_narration_optional.wasm  # Compiled plugin
└── README.md                     # This file
```

## Technical Details

### WebAssembly Interface

This plugin implements the Rustledger WASM plugin interface defined in `rustledger-plugin-types` v0.15. It exports two C-compatible functions:

- `alloc(size: u32) -> *mut u8` — Allocates memory for the host to write input
- `process(input_ptr: u32, input_len: u32) -> u64` — Processes directives and returns results

The plugin communicates with the host using MessagePack serialization for efficient binary encoding.

### Binary Size

The compiled WASM binary is approximately 306 KB in release mode with:
- Link-time optimization (LTO) enabled
- Symbol stripping enabled
- Size optimization (`opt-level = "s"`)

### Dependencies

- **rustledger-plugin-types** 0.15 — WASM plugin interface definitions
- **rmp-serde** 1.3 — MessagePack serialization
- **std** (Rust standard library) — Core collections and hashing

All dependencies are common, audited crates from the Rust ecosystem.

## Compatibility

- **Rustledger**: 0.15.x
- **Rust Edition**: 2021
- **WASM Target**: `wasm32-unknown-unknown`
- **Platforms**: Tested on Windows; portable to any platform running Rustledger with WASM support

## License

[Add your license here - MIT, Apache 2.0, etc.]

## Contributing

Contributions, bug reports, and feature requests are welcome!

## See Also

- [Rustledger Documentation](https://github.com/jbms/rustledger)
- [Beancount Format](https://beancount.io/)
- [WASM on MDN](https://developer.mozilla.org/en-US/docs/WebAssembly)
