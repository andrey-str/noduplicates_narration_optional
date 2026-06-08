use std::alloc::{alloc as raw_alloc, Layout};
use std::collections::HashSet;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use rmp_serde::{from_slice, to_vec};
use rustledger_plugin_types::{
    AmountData, CostData, DirectiveData, DirectiveWrapper, PluginError, PluginInput,
    PluginOp, PluginOutput, PostingData, PriceAnnotationData, TransactionData,
};

const ABSENT: u8 = 0;
const PRESENT: u8 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Config {
    include_narration: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            include_narration: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Duplicate {
    index: usize,
    date: String,
    narration: String,
}

fn run(input: PluginInput) -> PluginOutput {
    let directive_count = input.directives.len();
    let config = match parse_config(input.config.as_deref()) {
        Ok(config) => config,
        Err(message) => {
            return PluginOutput {
                ops: keep_all(directive_count),
                errors: vec![PluginError::error(message)],
            };
        }
    };

    let duplicates = find_duplicates(&input.directives, config);
    let errors = duplicates
        .into_iter()
        .map(|duplicate| {
            if config.include_narration {
                PluginError::error(format!(
                    "Duplicate transaction: {} \"{}\"",
                    duplicate.date, duplicate.narration
                ))
            } else {
                PluginError::error(format!(
                    "Duplicate transaction: {} \"{}\" (narration ignored)",
                    duplicate.date, duplicate.narration
                ))
            }
        })
        .collect();

    PluginOutput {
        ops: keep_all(directive_count),
        errors,
    }
}

fn keep_all(len: usize) -> Vec<PluginOp> {
    (0..len).map(PluginOp::Keep).collect()
}

fn parse_config(raw: Option<&str>) -> Result<Config, String> {
    let mut config = Config::default();
    let Some(raw) = raw.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(config);
    };

    for part in raw.split([',', ';']).map(str::trim).filter(|part| !part.is_empty()) {
        let (key, value) = part
            .split_once('=')
            .map_or((part, "true"), |(key, value)| (key.trim(), value.trim()));

        match key {
            "include_narration" => {
                config.include_narration = parse_bool(value)?;
            }
            "exclude_narration" | "ignore_narration" => {
                config.include_narration = !parse_bool(value)?;
            }
            "narration" => {
                config.include_narration = parse_bool(value)?;
            }
            unknown => {
                return Err(format!(
                    "unsupported noduplicates_narration_optional option `{unknown}`"
                ));
            }
        }
    }

    Ok(config)
}

fn parse_bool(value: &str) -> Result<bool, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "yes" | "1" | "on" => Ok(true),
        "false" | "no" | "0" | "off" => Ok(false),
        other => Err(format!(
            "invalid boolean value `{other}` for noduplicates_narration_optional option"
        )),
    }
}

fn find_duplicates(directives: &[DirectiveWrapper], config: Config) -> Vec<Duplicate> {
    let mut seen = HashSet::new();
    let mut duplicates = Vec::new();

    for (index, wrapper) in directives.iter().enumerate() {
        if let DirectiveData::Transaction(txn) = &wrapper.data {
            let hash = structural_hash(&wrapper.date, txn, config);
            if !seen.insert(hash) {
                duplicates.push(Duplicate {
                    index,
                    date: wrapper.date.clone(),
                    narration: txn.narration.clone(),
                });
            }
        }
    }

    duplicates
}

fn structural_hash(date: &str, txn: &TransactionData, config: Config) -> u64 {
    let TransactionData {
        flag,
        payee,
        narration,
        tags,
        links,
        metadata: _,
        postings,
    } = txn;

    let mut hasher = DefaultHasher::new();

    date.hash(&mut hasher);
    flag.hash(&mut hasher);
    hash_option_string(payee, &mut hasher);

    if config.include_narration {
        narration.hash(&mut hasher);
    }

    let mut sorted_tags: Vec<&String> = tags.iter().collect();
    sorted_tags.sort();
    sorted_tags.dedup();
    sorted_tags.len().hash(&mut hasher);
    for tag in sorted_tags {
        tag.hash(&mut hasher);
    }

    let mut sorted_links: Vec<&String> = links.iter().collect();
    sorted_links.sort();
    sorted_links.dedup();
    sorted_links.len().hash(&mut hasher);
    for link in sorted_links {
        link.hash(&mut hasher);
    }

    postings.len().hash(&mut hasher);
    for posting in postings {
        hash_posting(posting, &mut hasher);
    }

    hasher.finish()
}

fn hash_posting<H: Hasher>(posting: &PostingData, hasher: &mut H) {
    let PostingData {
        account,
        units,
        cost,
        price,
        flag,
        metadata: _,
    } = posting;

    account.hash(hasher);
    hash_option_amount(units, hasher);
    hash_option_cost(cost, hasher);
    hash_option_price(price, hasher);
    hash_option_string(flag, hasher);
}

fn hash_option_amount<H: Hasher>(amount: &Option<AmountData>, hasher: &mut H) {
    match amount {
        Some(amount) => {
            PRESENT.hash(hasher);
            hash_amount(amount, hasher);
        }
        None => ABSENT.hash(hasher),
    }
}

fn hash_amount<H: Hasher>(amount: &AmountData, hasher: &mut H) {
    let AmountData { number, currency } = amount;
    number.hash(hasher);
    currency.hash(hasher);
}

fn hash_option_cost<H: Hasher>(cost: &Option<CostData>, hasher: &mut H) {
    match cost {
        Some(cost) => {
            PRESENT.hash(hasher);
            hash_cost(cost, hasher);
        }
        None => ABSENT.hash(hasher),
    }
}

fn hash_cost<H: Hasher>(cost: &CostData, hasher: &mut H) {
    let CostData {
        number_per,
        number_total,
        currency,
        date,
        label,
        merge,
    } = cost;

    hash_option_string(number_per, hasher);
    hash_option_string(number_total, hasher);
    hash_option_string(currency, hasher);
    hash_option_string(date, hasher);
    hash_option_string(label, hasher);
    merge.hash(hasher);
}

fn hash_option_price<H: Hasher>(price: &Option<PriceAnnotationData>, hasher: &mut H) {
    match price {
        Some(price) => {
            PRESENT.hash(hasher);
            hash_price(price, hasher);
        }
        None => ABSENT.hash(hasher),
    }
}

fn hash_price<H: Hasher>(price: &PriceAnnotationData, hasher: &mut H) {
    let PriceAnnotationData {
        is_total,
        amount,
        number,
        currency,
    } = price;

    is_total.hash(hasher);
    hash_option_amount(amount, hasher);
    hash_option_string(number, hasher);
    hash_option_string(currency, hasher);
}

fn hash_option_string<H: Hasher>(value: &Option<String>, hasher: &mut H) {
    match value {
        Some(value) => {
            PRESENT.hash(hasher);
            value.hash(hasher);
        }
        None => ABSENT.hash(hasher),
    }
}

#[no_mangle]
pub extern "C" fn alloc(size: u32) -> *mut u8 {
    unsafe {
        let layout = Layout::from_size_align(size as usize, 1).unwrap();
        raw_alloc(layout)
    }
}

#[no_mangle]
pub extern "C" fn process(input_ptr: u32, input_len: u32) -> u64 {
    let input_bytes = unsafe {
        std::slice::from_raw_parts(input_ptr as *const u8, input_len as usize)
    };
    let input: PluginInput = from_slice(input_bytes).unwrap();
    let output = run(input);
    let output_bytes = to_vec(&output).unwrap();
    let output_ptr = alloc(output_bytes.len() as u32) as u32;
    unsafe {
        std::ptr::copy_nonoverlapping(output_bytes.as_ptr(), output_ptr as *mut u8, output_bytes.len());
    }
    ((output_ptr as u64) << 32) | (output_bytes.len() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn amount(number: &str, currency: &str) -> AmountData {
        AmountData {
            number: number.to_string(),
            currency: currency.to_string(),
        }
    }

    fn posting(account: &str, number: &str, currency: &str) -> PostingData {
        PostingData {
            account: account.to_string(),
            units: Some(amount(number, currency)),
            cost: None,
            price: None,
            flag: None,
            metadata: vec![],
        }
    }

    fn txn(payee: Option<&str>, narration: &str, number: &str) -> TransactionData {
        TransactionData {
            flag: "*".to_string(),
            payee: payee.map(str::to_string),
            narration: narration.to_string(),
            tags: vec![],
            links: vec![],
            metadata: vec![],
            postings: vec![posting("Assets:Bank", number, "GEL")],
        }
    }

    fn directive(
        date: &str,
        payee: Option<&str>,
        narration: &str,
        number: &str,
    ) -> DirectiveWrapper {
        DirectiveWrapper {
            directive_type: "transaction".to_string(),
            date: date.to_string(),
            filename: None,
            lineno: None,
            data: DirectiveData::Transaction(txn(payee, narration, number)),
        }
    }

    #[test]
    fn config_default_includes_narration() {
        let config = parse_config(None).unwrap();
        assert!(config.include_narration);

        let config = parse_config(Some("")).unwrap();
        assert!(config.include_narration);
    }

    #[test]
    fn config_accepts_include_narration_false() {
        let config = parse_config(Some("include_narration=false")).unwrap();
        assert!(!config.include_narration);
    }

    #[test]
    fn config_accepts_exclude_narration_true() {
        let config = parse_config(Some("exclude_narration=true")).unwrap();
        assert!(!config.include_narration);
    }

    #[test]
    fn config_accepts_bare_exclude_narration() {
        let config = parse_config(Some("exclude_narration")).unwrap();
        assert!(!config.include_narration);
    }

    #[test]
    fn config_accepts_narration_off() {
        let config = parse_config(Some("narration=off")).unwrap();
        assert!(!config.include_narration);
    }

    #[test]
    fn config_rejects_unknown_option() {
        let err = parse_config(Some("something_else=true")).unwrap_err();
        assert!(err.contains("unsupported noduplicates_narration_optional option"));
    }

    #[test]
    fn config_rejects_invalid_bool() {
        let err = parse_config(Some("include_narration=maybe")).unwrap_err();
        assert!(err.contains("invalid boolean value"));
    }

    #[test]
    fn default_detects_exact_duplicate() {
        let directives = vec![
            directive("2026-06-08", Some("Bus"), "Ride 10:01", "-1.00"),
            directive("2026-06-08", Some("Bus"), "Ride 10:01", "-1.00"),
        ];

        let duplicates = find_duplicates(&directives, Config::default());
        assert_eq!(duplicates.len(), 1);
        assert_eq!(duplicates[0].index, 1);
    }

    #[test]
    fn default_does_not_duplicate_different_narration() {
        let directives = vec![
            directive("2026-06-08", Some("Bus"), "Ride 10:01", "-1.00"),
            directive("2026-06-08", Some("Bus"), "Ride 10:45", "-1.00"),
        ];

        let duplicates = find_duplicates(&directives, Config::default());
        assert!(duplicates.is_empty());
    }

    #[test]
    fn ignore_narration_detects_duplicate_with_different_narration() {
        let directives = vec![
            directive("2026-06-08", Some("Bus"), "Ride 10:01", "-1.00"),
            directive("2026-06-08", Some("Bus"), "Ride 10:45", "-1.00"),
        ];

        let duplicates = find_duplicates(
            &directives,
            Config {
                include_narration: false,
            },
        );

        assert_eq!(duplicates.len(), 1);
        assert_eq!(duplicates[0].index, 1);
    }

    #[test]
    fn ignore_narration_still_distinguishes_amounts() {
        let directives = vec![
            directive("2026-06-08", Some("Bus"), "Ride 10:01", "-1.00"),
            directive("2026-06-08", Some("Bus"), "Ride 10:45", "-2.00"),
        ];

        let duplicates = find_duplicates(
            &directives,
            Config {
                include_narration: false,
            },
        );

        assert!(duplicates.is_empty());
    }

    #[test]
    fn metadata_does_not_affect_hash() {
        let mut first = directive("2026-06-08", Some("Store"), "Groceries", "-10.00");
        let second = directive("2026-06-08", Some("Store"), "Groceries", "-10.00");

        if let DirectiveData::Transaction(txn) = &mut first.data {
            txn.metadata.push((
                "source".to_string(),
                rustledger_plugin_types::MetaValueData::String("bank-import".to_string()),
            ));
        }

        let duplicates = find_duplicates(&[first, second], Config::default());
        assert_eq!(duplicates.len(), 1);
    }

    #[test]
    fn tag_order_does_not_affect_hash() {
        let mut first = directive("2026-06-08", Some("Store"), "Groceries", "-10.00");
        let mut second = directive("2026-06-08", Some("Store"), "Groceries", "-10.00");

        if let DirectiveData::Transaction(txn) = &mut first.data {
            txn.tags = vec!["b".to_string(), "a".to_string(), "a".to_string()];
        }

        if let DirectiveData::Transaction(txn) = &mut second.data {
            txn.tags = vec!["a".to_string(), "b".to_string()];
        }

        let duplicates = find_duplicates(&[first, second], Config::default());
        assert_eq!(duplicates.len(), 1);
    }

    #[test]
    fn posting_order_affects_hash() {
        let first = DirectiveWrapper {
            directive_type: "transaction".to_string(),
            date: "2026-06-08".to_string(),
            filename: None,
            lineno: None,
            data: DirectiveData::Transaction(TransactionData {
                flag: "*".to_string(),
                payee: Some("Transfer".to_string()),
                narration: "Move money".to_string(),
                tags: vec![],
                links: vec![],
                metadata: vec![],
                postings: vec![
                    posting("Assets:Bank:A", "-10.00", "GEL"),
                    posting("Assets:Bank:B", "10.00", "GEL"),
                ],
            }),
        };

        let second = DirectiveWrapper {
            directive_type: "transaction".to_string(),
            date: "2026-06-08".to_string(),
            filename: None,
            lineno: None,
            data: DirectiveData::Transaction(TransactionData {
                flag: "*".to_string(),
                payee: Some("Transfer".to_string()),
                narration: "Move money".to_string(),
                tags: vec![],
                links: vec![],
                metadata: vec![],
                postings: vec![
                    posting("Assets:Bank:B", "10.00", "GEL"),
                    posting("Assets:Bank:A", "-10.00", "GEL"),
                ],
            }),
        };

        let duplicates = find_duplicates(&[first, second], Config::default());
        assert!(duplicates.is_empty());
    }

    #[test]
    fn process_returns_keep_ops_for_every_directive() {
        let input = PluginInput {
            directives: vec![
                directive("2026-06-08", Some("Bus"), "Ride 10:01", "-1.00"),
                directive("2026-06-08", Some("Bus"), "Ride 10:45", "-1.00"),
            ],
            options: rustledger_plugin_types::PluginOptions::default(),
            config: Some("include_narration=false".to_string()),
        };

        let output = run(input);
        assert_eq!(output.ops.len(), 2);
        assert_eq!(output.errors.len(), 1);
    }
}
