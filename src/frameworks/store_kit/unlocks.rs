/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Mega Jump's characters and worlds that can no longer be had: those sold
//! for real money, and those its store catalog hides. Unless the option
//! `--original-store` is given, they are sold for the game's own points.
//! See `dev-docs/unlocks.md` for the prices and how they were chosen.

use crate::frameworks::foundation::{ns_string, NSUInteger};
use crate::mem::Mem;
use crate::objc::{id, msg, msg_class, msg_send, nil, ObjC, SEL};
use crate::Environment;

/// Mega Jump 2.0.2 sold these characters on the App Store. Later versions sell
/// them for 1,500 Mega Points, and the game pays one Mega Point for ten coins,
/// so here they cost 15,000 coins from 2.0.2's coin bank.
const COIN_PRICES: &[(&str, &str, i32)] = &[
    ("com.getsetgames.megajump.char.rosie", "Rosie", 15000),
    ("com.getsetgames.megajump.char.buster", "Buster", 15000),
    (
        "com.getsetgames.megajump.char.foxworthy",
        "Foxworthy",
        15000,
    ),
];
const COIN_BANK: &str = "bank";

const CATEGORIES: &[&str] = &["Characters", "Worlds"];

/// Hidden items that 20.0.0 and 21.0.4 unlock without taking any points,
/// whatever price the catalog gives them. They are listed as free, so that
/// the store says what buying them does.
const UNLOCKED_FREE: &[&str] = &["com.getsetgames.megajump.char.razzle"];

static IN_APP_PURCHASES_FOR_CATEGORY: fn(&mut Environment, id, SEL, id) -> id =
    in_app_purchases_for_category;

pub fn install(objc: &mut ObjC, mem: &mut Mem) {
    let can_hide = objc
        .lookup_selector("customParameters")
        .zip(objc.get_bin_class("OFInAppPurchase", mem))
        .is_some_and(|(sel, class)| objc.class_implementing(class, sel).is_some());
    if can_hide
        && objc.wrap_bin_method(
            mem,
            "OFInAppPurchaseCatalog",
            true,
            "inAppPurchasesForCategory:",
            &IN_APP_PURCHASES_FOR_CATEGORY,
        )
    {
        log!("The store will offer the characters and worlds that its catalog hides.");
    }
}

fn in_app_purchases_for_category(env: &mut Environment, this: id, _cmd: SEL, category: id) -> id {
    let original = env
        .objc
        .lookup_selector(&ObjC::original_selector_name(
            "OFInAppPurchaseCatalog",
            "inAppPurchasesForCategory:",
        ))
        .unwrap();
    let items: id = msg_send(env, (this, original, category));
    if items != nil && category != nil {
        let category = ns_string::to_rust_string(env, category);
        if CATEGORIES.contains(&&*category) {
            offer_hidden_items(env, items);
        }
    }
    items
}

fn string(env: &mut Environment, text: id) -> String {
    if text == nil {
        String::new()
    } else {
        ns_string::to_rust_string(env, text).into_owned()
    }
}

fn is_hidden(env: &mut Environment, item: id) -> bool {
    let parameters: id = msg![env; item customParameters];
    if parameters == nil {
        return false;
    }
    let key = ns_string::get_static_str(env, "visible");
    let visible: id = msg![env; parameters objectForKey:key];
    if visible == nil {
        return false;
    }
    let visible: i32 = msg![env; visible intValue];
    visible == 0
}

/// The price that most of the priced items share: `(currency, currency
/// identifier, amount)`.
fn usual_price(env: &mut Environment, items: &[id]) -> Option<(id, id, i32)> {
    let mut prices: Vec<(i32, usize, id, id)> = Vec::new();
    for &item in items {
        let currency: id = msg![env; item purchaseCurrency];
        let amount: i32 = msg![env; item purchaseCurrencyAmount];
        if currency == nil || amount <= 0 {
            continue;
        }
        if let Some(price) = prices.iter_mut().find(|price| price.0 == amount) {
            price.1 += 1;
        } else {
            let identifier: id = msg![env; item purchaseCurrencyIdentifier];
            prices.push((amount, 1, currency, identifier));
        }
    }
    prices.sort_by_key(|&(amount, count, _, _)| (std::cmp::Reverse(count), amount));
    prices
        .first()
        .map(|&(amount, _, currency, identifier)| (currency, identifier, amount))
}

fn offer_hidden_items(env: &mut Environment, items: id) {
    let count: NSUInteger = msg![env; items count];
    let items: Vec<id> = (0..count)
        .map(|index| msg![env; items objectAtIndex:index])
        .collect();
    let mut usual = None;
    for &item in &items {
        if !is_hidden(env, item) {
            continue;
        }
        let title: id = msg![env; item storeItemTitle];
        let title = string(env, title);
        let deliverable: id = msg![env; item deliverable];
        let download_required: bool =
            deliverable != nil && msg![env; deliverable payloadDownloadRequired];
        if download_required {
            continue;
        }

        let currency: id = msg![env; item purchaseCurrency];
        let amount: i32 = msg![env; item purchaseCurrencyAmount];
        if currency == nil || amount <= 0 {
            if usual.is_none() {
                usual = Some(usual_price(env, &items));
            }
            let Some(Some((currency, identifier, amount))) = usual else {
                continue;
            };
            () = msg![env; item setPurchaseCurrency:currency];
            () = msg![env; item setPurchaseCurrencyIdentifier:identifier];
            () = msg![env; item setPurchaseCurrencyAmount:amount];
        }

        let identifier: id = msg![env; item deliverableIdentifier];
        let identifier = string(env, identifier);
        if UNLOCKED_FREE.contains(&identifier.as_str()) {
            () = msg![env; item setPurchaseCurrencyAmount:0];
        }

        let parameters: id = msg![env; item customParameters];
        let parameters: id =
            msg_class![env; NSMutableDictionary dictionaryWithDictionary:parameters];
        let key = ns_string::get_static_str(env, "visible");
        let shown = ns_string::get_static_str(env, "1");
        () = msg![env; parameters setObject:shown forKey:key];
        () = msg![env; item setCustomParameters:parameters];

        let amount: i32 = msg![env; item purchaseCurrencyAmount];
        if amount == 0 {
            echo!(
                "The store offers {}, which its catalog hides, for free.",
                title
            );
        } else {
            echo!(
                "The store offers {}, which its catalog hides, for {} points.",
                title,
                amount
            );
        }
    }
}

fn format_number(number: i32) -> String {
    let digits = number.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    if number < 0 {
        format!("-{grouped}")
    } else {
        grouped
    }
}

/// Mega Jump 2.0.2's paid characters, bought with coins instead. Returns
/// [None] for any other product, or [Some] with whether it was bought.
pub fn buy_with_coins(env: &mut Environment, product: &str) -> Option<bool> {
    if env.options.original_store {
        return None;
    }
    let &(_, name, price) = COIN_PRICES.iter().find(|&&(id, _, _)| id == product)?;
    let settings_class = env.objc.get_bin_class("SettingsManager", &env.mem)?;
    let settings: id = msg![env; settings_class sharedSettingsManager];
    let key = ns_string::get_static_str(env, COIN_BANK);
    let bank: i32 = msg![env; settings getInt:key];

    let cost = format!(
        "{} costs {} coins from your coin bank, which holds {}.",
        name,
        format_number(price),
        format_number(bank)
    );
    let bought = if bank >= price {
        let buttons = ["Cancel".to_string(), "Buy".to_string()];
        let choice = env.on_parent_stack_in_coroutine(|window, _| {
            window.show_alert(&format!("Buy {name}?"), &cost, &buttons, Some(0))
        });
        choice == Some(1)
    } else {
        let message = format!("{cost} Every coin you pick up in a round goes into the bank.");
        let buttons = ["OK".to_string()];
        env.on_parent_stack_in_coroutine(|window, _| {
            window.show_alert("Not enough coins", &message, &buttons, Some(0))
        });
        false
    };
    if bought {
        let left: i32 = bank - price;
        () = msg![env; settings setValue:key newInt:left];
        () = msg![env; settings save];
    }
    echo!(
        "The app asks to buy {}: {} Bought: {}.",
        product,
        cost,
        if bought { "yes" } else { "no" }
    );
    Some(bought)
}

#[cfg(test)]
mod tests {
    use super::format_number;

    #[test]
    fn numbers() {
        assert_eq!(format_number(0), "0");
        assert_eq!(format_number(999), "999");
        assert_eq!(format_number(15000), "15,000");
        assert_eq!(format_number(1234567), "1,234,567");
        assert_eq!(format_number(-1500), "-1,500");
    }
}
