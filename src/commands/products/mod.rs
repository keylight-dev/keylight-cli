//! `keylight products ...` — apps and their key types.
//!
//! Flag names follow the API's field names rather than the design spec's
//! sketch: creating a product takes `displayName` / `keyPrefix` /
//! `supportEmail`, and there is no client-supplied id at all (the server
//! assigns `productId`). The spec's `--id`/`--name` would have 400'd.

pub mod key_types;

use super::{Context, Deps, json_body, run_gated};
use crate::error::Result;
use crate::output::{self, emit};
use clap::Subcommand;

#[derive(Subcommand)]
pub enum ProductsCommand {
    /// List apps.
    List {
        /// Maximum number of apps to return.
        #[arg(long)]
        limit: Option<u32>,
        /// Continue from a previous page's cursor.
        #[arg(long)]
        cursor: Option<String>,
    },
    /// Show one app.
    Get {
        /// The app's id.
        product_id: String,
    },
    /// Create an app.
    Create {
        /// Human-readable app name, e.g. "My App".
        #[arg(long)]
        display_name: String,
        /// Prefix stamped on every key this app issues, e.g. "CLMD".
        #[arg(long)]
        key_prefix: String,
        /// Support address shown to customers.
        #[arg(long)]
        support_email: String,
        /// Where customers go to buy.
        #[arg(long)]
        purchase_url: Option<String>,
        /// Which SDK this app uses.
        #[arg(long)]
        sdk: Option<String>,
        /// How the app talks to Keylight: `sdk` (ship a Keylight SDK) or `api`
        /// (call the HTTP API directly, no SDK). Defaults to `sdk` server-side.
        #[arg(long, value_parser = ["sdk", "api"])]
        integration_mode: Option<String>,
    },
    /// Change an app's support email or purchase URL. Those are the only two
    /// fields the API accepts on update.
    Update {
        product_id: String,
        #[arg(long)]
        support_email: Option<String>,
        #[arg(long)]
        purchase_url: Option<String>,
    },
    /// Delete an app that has never issued a license. Needs approval in your
    /// browser.
    Delete {
        /// The app's id.
        product_id: String,
    },
    /// Turn the free tier on or off. Needs approval in your browser.
    FreeTier {
        #[command(subcommand)]
        command: FreeTierCommand,
    },
    /// Set the app's trial length. Needs approval in your browser.
    Trial {
        #[command(subcommand)]
        command: TrialCommand,
    },
    /// Manage Stripe test mode.
    TestMode {
        #[command(subcommand)]
        command: TestModeCommand,
    },
    /// Manage the signing secret of this app's own Stripe webhook.
    StripeSecret {
        #[command(subcommand)]
        command: StripeSecretCommand,
    },
    /// Configure a payment provider for this app.
    Integrations {
        #[command(subcommand)]
        command: ProductIntegrationsCommand,
    },
    /// Manage this app's license key types.
    KeyTypes {
        #[command(subcommand)]
        command: key_types::KeyTypesCommand,
    },
}

#[derive(Subcommand)]
pub enum TrialCommand {
    /// Set the trial length. Needs approval in your browser.
    Set {
        product_id: String,
        /// Trial length in days, 0 to 365. 0 turns trials off.
        #[arg(long, value_parser = clap::value_parser!(u32).range(0..=365))]
        days: u32,
    },
}

#[derive(Subcommand)]
pub enum FreeTierCommand {
    /// Enable or disable the free tier. Needs approval in your browser.
    Set {
        product_id: String,
        /// Turn the free tier on.
        #[arg(long, conflicts_with = "disabled")]
        enabled: bool,
        /// Turn the free tier off.
        #[arg(long)]
        disabled: bool,
    },
}

#[derive(Subcommand)]
pub enum TestModeCommand {
    /// Enable Stripe test mode.
    ///
    /// The two Stripe secrets are read from the environment, never from a
    /// flag: argv is visible in shell history and to other users via `ps`.
    /// This is the same rule that puts `auth set-token` on stdin.
    Enable {
        product_id: String,
        /// Env var holding the Stripe test secret key.
        #[arg(long, default_value = "KEYLIGHT_STRIPE_TEST_SECRET_KEY")]
        secret_key_env: String,
        /// Env var holding the Stripe test webhook secret.
        #[arg(long, default_value = "KEYLIGHT_STRIPE_TEST_WEBHOOK_SECRET")]
        webhook_secret_env: String,
    },
    /// Disable Stripe test mode.
    Disable { product_id: String },
}

#[derive(Subcommand)]
pub enum StripeSecretCommand {
    /// Store the signing secret, replacing the old one. Needs approval in your
    /// browser.
    ///
    /// For selling with Payment Links: Stripe sends each sale to your Keylight
    /// webhook address, signed with this secret. It is read from the
    /// environment, never from a flag, and Keylight never shows it again. Your
    /// workspace's Stripe connection and your other apps are not touched.
    Set {
        product_id: String,
        /// Env var holding the signing secret (`whsec_...`).
        #[arg(long, default_value = "KEYLIGHT_STRIPE_WEBHOOK_SECRET")]
        webhook_secret_env: String,
    },
    /// Remove the signing secret. Needs approval in your browser.
    Remove { product_id: String },
}

#[derive(Subcommand)]
pub enum ProductIntegrationsCommand {
    /// Enable/disable a provider for this app and map its prices.
    ///
    /// For `stripe`, only --enabled/--disabled apply, and it needs approval in
    /// your browser. Set a Stripe price with `keylight products key-types
    /// set-price`, which also turns Stripe on for the app.
    Set {
        product_id: String,
        /// Provider name, e.g. `stripe`, `paddle`, `lemonsqueezy`, `polar`.
        provider: String,
        #[arg(long, conflicts_with = "disabled")]
        enabled: bool,
        #[arg(long)]
        disabled: bool,
        /// Price map as JSON, e.g. '{"pro":"price_123"}'.
        #[arg(long)]
        prices: Option<String>,
        /// Per-environment config as JSON.
        #[arg(long)]
        environments: Option<String>,
    },
}

pub fn run(ctx: &Context, deps: &Deps, cmd: ProductsCommand) -> Result<()> {
    match cmd {
        ProductsCommand::List { limit, cursor } => list(ctx, deps, limit, cursor),
        ProductsCommand::Get { product_id } => get(ctx, deps, &product_id),
        ProductsCommand::Create {
            display_name,
            key_prefix,
            support_email,
            purchase_url,
            sdk,
            integration_mode,
        } => create(
            ctx,
            deps,
            &display_name,
            &key_prefix,
            &support_email,
            purchase_url,
            sdk,
            integration_mode,
        ),
        ProductsCommand::Update {
            product_id,
            support_email,
            purchase_url,
        } => update(ctx, deps, &product_id, support_email, purchase_url),
        ProductsCommand::Delete { product_id } => delete(ctx, deps, &product_id),
        ProductsCommand::FreeTier { command } => match command {
            FreeTierCommand::Set {
                product_id,
                enabled,
                disabled,
            } => free_tier(ctx, deps, &product_id, enabled, disabled),
        },
        ProductsCommand::Trial { command } => match command {
            TrialCommand::Set { product_id, days } => trial_set(ctx, deps, &product_id, days),
        },
        ProductsCommand::TestMode { command } => match command {
            TestModeCommand::Enable {
                product_id,
                secret_key_env,
                webhook_secret_env,
            } => test_mode_enable(ctx, deps, &product_id, &secret_key_env, &webhook_secret_env),
            TestModeCommand::Disable { product_id } => test_mode_disable(ctx, deps, &product_id),
        },
        ProductsCommand::StripeSecret { command } => match command {
            StripeSecretCommand::Set {
                product_id,
                webhook_secret_env,
            } => stripe_secret_set(ctx, deps, &product_id, &webhook_secret_env),
            StripeSecretCommand::Remove { product_id } => {
                stripe_secret_remove(ctx, deps, &product_id)
            }
        },
        ProductsCommand::Integrations { command } => match command {
            ProductIntegrationsCommand::Set {
                product_id,
                provider,
                enabled,
                disabled,
                prices,
                environments,
            } => integrations_set(
                ctx,
                deps,
                &product_id,
                &provider,
                enabled,
                disabled,
                prices,
                environments,
            ),
        },
        ProductsCommand::KeyTypes { command } => key_types::run(ctx, deps, command),
    }
}

fn list(ctx: &Context, deps: &Deps, limit: Option<u32>, cursor: Option<String>) -> Result<()> {
    let client = ctx.client(deps)?;
    let path = super::query_path(
        "/v1/products",
        &[("limit", limit.map(|l| l.to_string())), ("cursor", cursor)],
    );
    let value = run_gated(ctx, deps, &client, "GET", &path, None)?;
    emit(ctx.json, &value, |v| {
        let items = v.get("items").and_then(|i| i.as_array());
        match items {
            Some(items) if !items.is_empty() => {
                let rows: Vec<Vec<String>> = items
                    .iter()
                    .map(|p| {
                        vec![
                            output::cell(p.get("productId")),
                            output::cell(p.get("displayName")),
                            output::cell(p.get("keyPrefix")),
                            output::cell(p.get("freeTierEnabled")),
                            output::cell(p.get("testModeEnabled")),
                        ]
                    })
                    .collect();
                output::table(&["ID", "NAME", "PREFIX", "FREE TIER", "TEST MODE"], &rows);
                output::next_cursor_hint(v, "keylight products list");
            }
            _ => output::empty(
                "No apps yet. Create one with: keylight products create \
                 --display-name <name> --key-prefix <PREFIX> --support-email <email>",
            ),
        }
    });
    Ok(())
}

fn get(ctx: &Context, deps: &Deps, product_id: &str) -> Result<()> {
    let client = ctx.client(deps)?;
    let value = run_gated(
        ctx,
        deps,
        &client,
        "GET",
        &format!("/v1/products/{product_id}"),
        None,
    )?;
    emit(ctx.json, &value, print_product);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn create(
    ctx: &Context,
    deps: &Deps,
    display_name: &str,
    key_prefix: &str,
    support_email: &str,
    purchase_url: Option<String>,
    sdk: Option<String>,
    integration_mode: Option<String>,
) -> Result<()> {
    let client = ctx.client(deps)?;
    let body = json_body(vec![
        ("displayName", Some(display_name.into())),
        ("keyPrefix", Some(key_prefix.into())),
        ("supportEmail", Some(support_email.into())),
        ("purchaseURL", purchase_url.map(Into::into)),
        ("sdk", sdk.map(Into::into)),
        ("integrationMode", integration_mode.map(Into::into)),
    ]);
    let value = run_gated(ctx, deps, &client, "POST", "/v1/products", Some(&body))?;
    emit(ctx.json, &value, print_product);
    Ok(())
}

fn update(
    ctx: &Context,
    deps: &Deps,
    product_id: &str,
    support_email: Option<String>,
    purchase_url: Option<String>,
) -> Result<()> {
    let client = ctx.client(deps)?;
    let body = json_body(vec![
        ("supportEmail", support_email.map(Into::into)),
        ("purchaseURL", purchase_url.map(Into::into)),
    ]);
    let value = run_gated(
        ctx,
        deps,
        &client,
        "PATCH",
        &format!("/v1/products/{product_id}"),
        Some(&body),
    )?;
    emit(ctx.json, &value, print_product);
    Ok(())
}

fn delete(ctx: &Context, deps: &Deps, product_id: &str) -> Result<()> {
    let client = ctx.client(deps)?;
    let value = run_gated(
        ctx,
        deps,
        &client,
        "DELETE",
        &format!("/v1/products/{product_id}"),
        None,
    )?;
    emit(ctx.json, &value, |v| {
        println!("Deleted {product_id}.");
        // What is left to do by hand in Stripe.
        for warning in v["warnings"].as_array().into_iter().flatten() {
            println!("{}", output::cell(Some(warning)));
        }
    });
    Ok(())
}

fn free_tier(
    ctx: &Context,
    deps: &Deps,
    product_id: &str,
    enabled: bool,
    disabled: bool,
) -> Result<()> {
    let client = ctx.client(deps)?;
    // `enabled` is required by the API, so the command must say which way it
    // is going rather than defaulting — silently disabling a live free tier
    // because a flag was forgotten is not an acceptable default.
    let on = super::require_toggle(enabled, disabled, "--enabled", "--disabled")?;
    let body = serde_json::json!({ "enabled": on });
    let value = run_gated(
        ctx,
        deps,
        &client,
        "POST",
        &format!("/v1/products/{product_id}/free-tier"),
        Some(&body),
    )?;
    // The route answers `{product}`, so show the resulting state rather than
    // a bare success line — the human sees what changed and an agent doesn't
    // need a second call to find out.
    emit(ctx.json, &value, |v| {
        println!(
            "Free tier {} for {product_id}.",
            if on { "enabled" } else { "disabled" }
        );
        println!();
        print_product(v);
    });
    Ok(())
}

fn trial_set(ctx: &Context, deps: &Deps, product_id: &str, days: u32) -> Result<()> {
    let client = ctx.client(deps)?;
    let body = serde_json::json!({ "days": days });
    let value = run_gated(
        ctx,
        deps,
        &client,
        "POST",
        &format!("/v1/products/{product_id}/trial-duration"),
        Some(&body),
    )?;
    emit(ctx.json, &value, |v| {
        if days == 0 {
            println!("Trials turned off for {product_id}.");
        } else {
            println!("Trial length for {product_id} set to {days} days.");
        }
        println!();
        print_product(v);
    });
    Ok(())
}

fn stripe_secret_set(
    ctx: &Context,
    deps: &Deps,
    product_id: &str,
    webhook_secret_env: &str,
) -> Result<()> {
    let client = ctx.client(deps)?;
    let secret = super::secret_from_env(webhook_secret_env)?;
    let secret = secret.trim();
    // An API key pasted by mistake must not leave the machine. Say what is
    // wrong without repeating the value.
    if !secret.starts_with("whsec_") {
        return Err(crate::error::CliError::Config(format!(
            "{webhook_secret_env} does not hold a signing secret: Stripe's start with whsec_"
        )));
    }
    let body = serde_json::json!({ "webhookSecret": secret });
    let value = run_gated(
        ctx,
        deps,
        &client,
        "POST",
        &format!("/v1/products/{product_id}/stripe-webhook-secret"),
        Some(&body),
    )?;
    emit(ctx.json, &value, |_| {
        println!("Stripe signing secret stored for {product_id}.");
    });
    Ok(())
}

fn stripe_secret_remove(ctx: &Context, deps: &Deps, product_id: &str) -> Result<()> {
    let client = ctx.client(deps)?;
    let value = run_gated(
        ctx,
        deps,
        &client,
        "DELETE",
        &format!("/v1/products/{product_id}/stripe-webhook-secret"),
        None,
    )?;
    emit(ctx.json, &value, |_| {
        println!("Stripe signing secret removed for {product_id}.");
    });
    Ok(())
}

fn test_mode_enable(
    ctx: &Context,
    deps: &Deps,
    product_id: &str,
    secret_key_env: &str,
    webhook_secret_env: &str,
) -> Result<()> {
    let client = ctx.client(deps)?;
    let secret = super::secret_from_env(secret_key_env)?;
    let webhook_secret = super::secret_from_env(webhook_secret_env)?;
    let body = serde_json::json!({
        "stripeTestSecretKey": secret,
        "stripeTestWebhookSecret": webhook_secret,
    });
    let value = run_gated(
        ctx,
        deps,
        &client,
        "POST",
        &format!("/v1/products/{product_id}/test-mode"),
        Some(&body),
    )?;
    emit(ctx.json, &value, |v| {
        println!("Test mode enabled for {product_id}.");
        println!();
        print_product(v);
    });
    Ok(())
}

fn test_mode_disable(ctx: &Context, deps: &Deps, product_id: &str) -> Result<()> {
    let client = ctx.client(deps)?;
    let value = run_gated(
        ctx,
        deps,
        &client,
        "DELETE",
        &format!("/v1/products/{product_id}/test-mode"),
        None,
    )?;
    emit(ctx.json, &value, |v| {
        println!("Test mode disabled for {product_id}.");
        println!();
        print_product(v);
    });
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn integrations_set(
    ctx: &Context,
    deps: &Deps,
    product_id: &str,
    provider: &str,
    enabled: bool,
    disabled: bool,
    prices: Option<String>,
    environments: Option<String>,
) -> Result<()> {
    let client = ctx.client(deps)?;
    // Unlike free-tier, `enabled` is optional here — omitting both flags
    // means "leave the enabled state alone and just update the prices".
    let on = match (enabled, disabled) {
        (true, false) => Some(serde_json::Value::Bool(true)),
        (false, true) => Some(serde_json::Value::Bool(false)),
        _ => None,
    };
    let body = json_body(vec![
        ("enabled", on),
        ("prices", super::parse_json_flag(prices, "--prices")?),
        (
            "environments",
            super::parse_json_flag(environments, "--environments")?,
        ),
    ]);
    let value = run_gated(
        ctx,
        deps,
        &client,
        "POST",
        &format!("/v1/products/{product_id}/integrations/{provider}"),
        Some(&body),
    )?;
    // Answers {productId, provider, enabled, mappedPrices} — the mapped-price
    // count is the whole reason to run this, so print it.
    emit(ctx.json, &value, |v| {
        output::kv(&[
            ("App", output::cell(v.get("productId"))),
            ("Provider", output::cell(v.get("provider"))),
            ("Enabled", output::cell(v.get("enabled"))),
            ("Mapped prices", output::cell(v.get("mappedPrices"))),
        ]);
    });
    Ok(())
}

fn print_product(v: &serde_json::Value) {
    // Some routes answer `{product: {...}}` and some answer the object
    // directly; unwrap one level so the renderer works for both.
    let p = v.get("product").unwrap_or(v);
    output::kv(&[
        ("ID", output::cell(p.get("productId"))),
        ("Name", output::cell(p.get("displayName"))),
        ("Key prefix", output::cell(p.get("keyPrefix"))),
        ("Support email", output::cell(p.get("supportEmail"))),
        ("Purchase URL", output::cell(p.get("purchaseURL"))),
        ("Free tier", output::cell(p.get("freeTierEnabled"))),
        ("Test mode", output::cell(p.get("testModeEnabled"))),
    ]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::testing::{RecordingOpener, cleanup, ctx, deps, request_at, transport};
    use crate::test_support::resp;

    const PRODUCT: &str = r#"{"productId":"my-app","displayName":"My App","keyPrefix":"MYAP","supportEmail":"help@x.com","freeTierEnabled":false,"testModeEnabled":false}"#;

    /// The design spec advertised `--id`/`--name`. The endpoint requires
    /// displayName + keyPrefix + supportEmail and assigns the id itself, so
    /// the spec's flags would have produced a 400 on every create.
    #[test]
    fn create_sends_the_fields_the_endpoint_actually_requires() {
        let t = transport(vec![resp(201, PRODUCT, None)]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        create(
            &c,
            &d,
            "My App",
            "MYAP",
            "help@x.com",
            Some("https://buy.example".into()),
            None,
            None,
        )
        .unwrap();
        cleanup(&c);

        let (method, url, body) = request_at(&t, 0);
        assert_eq!(method, "POST");
        assert!(url.ends_with("/v1/products"), "got {url}");
        let sent: serde_json::Value = serde_json::from_str(&body.unwrap()).unwrap();
        assert_eq!(sent["displayName"], "My App");
        assert_eq!(sent["keyPrefix"], "MYAP");
        assert_eq!(sent["supportEmail"], "help@x.com");
        assert_eq!(sent["purchaseURL"], "https://buy.example");
        assert!(
            !sent.as_object().unwrap().contains_key("sdk"),
            "an unsupplied optional must be absent, not null"
        );
        assert!(
            !sent.as_object().unwrap().contains_key("integrationMode"),
            "an unsupplied integration mode must be absent, not null — the \
             server defaults it to sdk"
        );
        assert!(
            !sent.as_object().unwrap().contains_key("id"),
            "there is no client-supplied id field on this endpoint"
        );
    }

    /// An API-mode app is created by passing `integrationMode` straight through
    /// to the same endpoint — no separate route, mirroring the dashboard.
    #[test]
    fn create_forwards_the_api_integration_mode() {
        let t = transport(vec![resp(201, PRODUCT, None)]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        create(
            &c,
            &d,
            "My App",
            "MYAP",
            "help@x.com",
            None,
            None,
            Some("api".into()),
        )
        .unwrap();
        cleanup(&c);

        let (_, _, body) = request_at(&t, 0);
        let sent: serde_json::Value = serde_json::from_str(&body.unwrap()).unwrap();
        assert_eq!(sent["integrationMode"], "api");
    }

    #[test]
    fn list_passes_limit_and_cursor_through_as_query_params() {
        let t = transport(vec![resp(200, r#"{"items":[],"nextCursor":null}"#, None)]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        list(&c, &d, Some(25), Some("cur+sor".into())).unwrap();
        cleanup(&c);

        let (method, url, _) = request_at(&t, 0);
        assert_eq!(method, "GET");
        assert!(url.contains("limit=25"), "got {url}");
        assert!(
            url.contains("cursor=cur%2Bsor"),
            "the cursor must be percent-encoded: {url}"
        );
    }

    /// Update accepts only supportEmail and purchaseURL. An omitted flag must
    /// not reach the wire — PATCH treats a present null as "clear this".
    #[test]
    fn update_omits_the_field_that_was_not_passed() {
        let t = transport(vec![resp(200, PRODUCT, None)]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        update(&c, &d, "my-app", Some("new@x.com".into()), None).unwrap();
        cleanup(&c);

        let (method, url, body) = request_at(&t, 0);
        assert_eq!(method, "PATCH");
        assert!(url.ends_with("/v1/products/my-app"), "got {url}");
        let sent: serde_json::Value = serde_json::from_str(&body.unwrap()).unwrap();
        assert_eq!(sent, serde_json::json!({"supportEmail": "new@x.com"}));
    }

    #[test]
    fn free_tier_sends_the_required_enabled_boolean() {
        let t = transport(vec![resp(200, "{}", None)]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        free_tier(&c, &d, "my-app", true, false).unwrap();
        cleanup(&c);

        let (method, url, body) = request_at(&t, 0);
        assert_eq!(method, "POST");
        assert!(url.ends_with("/v1/products/my-app/free-tier"), "got {url}");
        assert_eq!(body.unwrap(), r#"{"enabled":true}"#);
    }

    /// Neither flag must not silently disable a live free tier.
    #[test]
    fn free_tier_with_neither_flag_makes_no_request_at_all() {
        let t = transport(vec![]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        let err = free_tier(&c, &d, "my-app", false, false).unwrap_err();
        cleanup(&c);
        assert!(err.to_string().contains("--enabled"), "got: {err}");
        assert!(
            t.requests.lock().unwrap().is_empty(),
            "must not call the API when the intent is ambiguous"
        );
    }

    const PENDING: &str = r#"{"confirmation":{"id":"c1","status":"pending","approveUrl":"https://app.keylight.dev/c/c1","expiresInSeconds":600}}"#;

    #[test]
    fn free_tier_walks_the_confirmation_flow() {
        let t = transport(vec![
            resp(202, PENDING, None),
            resp(200, r#"{"status":"approved"}"#, Some(0)),
            resp(200, PRODUCT, None),
        ]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        free_tier(&c, &d, "my-app", false, true).unwrap();
        cleanup(&c);

        let reqs = t.requests.lock().unwrap();
        assert_eq!(reqs.len(), 3);
        assert!(reqs[2].1.ends_with("/v1/products/my-app/free-tier"));
        assert_eq!(reqs[2].3.as_deref(), Some(r#"{"enabled":false}"#));
        assert!(
            reqs[2]
                .2
                .iter()
                .any(|(k, v)| k == crate::api::CONFIRMATION_HEADER && v == "c1")
        );
    }

    #[test]
    fn trial_set_sends_days_and_walks_the_confirmation_flow() {
        let t = transport(vec![
            resp(202, PENDING, None),
            resp(200, r#"{"status":"approved"}"#, Some(0)),
            resp(200, PRODUCT, None),
        ]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        trial_set(&c, &d, "my-app", 1).unwrap();
        cleanup(&c);

        let (method, url, body) = request_at(&t, 0);
        assert_eq!(method, "POST");
        assert!(
            url.ends_with("/v1/products/my-app/trial-duration"),
            "got {url}"
        );
        assert_eq!(body.unwrap(), r#"{"days":1}"#);
        let reqs = t.requests.lock().unwrap();
        assert_eq!(reqs.len(), 3, "initial call, one poll, then the retry");
        assert!(
            reqs[2]
                .2
                .iter()
                .any(|(k, v)| k == crate::api::CONFIRMATION_HEADER && v == "c1")
        );
    }

    /// 0 means trials off and has to reach the server as 0, not be dropped.
    #[test]
    fn trial_set_sends_zero() {
        let t = transport(vec![resp(200, PRODUCT, None)]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        trial_set(&c, &d, "my-app", 0).unwrap();
        cleanup(&c);
        let (_, _, body) = request_at(&t, 0);
        assert_eq!(body.unwrap(), r#"{"days":0}"#);
    }

    #[test]
    fn stripe_integrations_set_sends_only_enabled() {
        let t = transport(vec![resp(
            200,
            r#"{"productId":"my-app","provider":"stripe","enabled":true,"mappedPrices":1}"#,
            None,
        )]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        integrations_set(&c, &d, "my-app", "stripe", true, false, None, None).unwrap();
        cleanup(&c);
        let (method, url, body) = request_at(&t, 0);
        assert_eq!(method, "POST");
        assert!(
            url.ends_with("/v1/products/my-app/integrations/stripe"),
            "got {url}"
        );
        assert_eq!(body.unwrap(), r#"{"enabled":true}"#);
    }

    /// Stripe secrets are read from the environment, never from argv — argv
    /// is visible in shell history and to other users via `ps`.
    #[test]
    fn stripe_secret_set_sends_the_trimmed_secret_from_the_environment() {
        // SAFETY: uniquely named var, removed below.
        unsafe { std::env::set_var("KL_TEST_SIGNING_A", " whsec_live\n") };
        let t = transport(vec![resp(200, PRODUCT, None)]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        stripe_secret_set(&c, &d, "my-app", "KL_TEST_SIGNING_A").unwrap();
        cleanup(&c);
        unsafe { std::env::remove_var("KL_TEST_SIGNING_A") };

        let (method, url, body) = request_at(&t, 0);
        assert_eq!(method, "POST");
        assert!(
            url.ends_with("/v1/products/my-app/stripe-webhook-secret"),
            "got {url}"
        );
        assert_eq!(body.unwrap(), r#"{"webhookSecret":"whsec_live"}"#);
    }

    /// The likely mistake is exporting the API key instead. It must neither
    /// be sent nor printed.
    #[test]
    fn stripe_secret_set_refuses_an_api_key_without_sending_or_showing_it() {
        // SAFETY: uniquely named var, removed below.
        unsafe { std::env::set_var("KL_TEST_SIGNING_B", "sk_live_oops") };
        let t = transport(vec![]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        let err = stripe_secret_set(&c, &d, "my-app", "KL_TEST_SIGNING_B").unwrap_err();
        cleanup(&c);
        unsafe { std::env::remove_var("KL_TEST_SIGNING_B") };

        assert!(err.to_string().contains("whsec_"), "got: {err}");
        assert!(!err.to_string().contains("oops"), "got: {err}");
        assert!(t.requests.lock().unwrap().is_empty());
    }

    #[test]
    fn stripe_secret_set_walks_the_confirmation_flow() {
        // SAFETY: uniquely named var, removed below.
        unsafe { std::env::set_var("KL_TEST_SIGNING_C", "whsec_live") };
        let t = transport(vec![
            resp(202, PENDING, None),
            resp(200, r#"{"status":"approved"}"#, Some(0)),
            resp(200, PRODUCT, None),
        ]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        stripe_secret_set(&c, &d, "my-app", "KL_TEST_SIGNING_C").unwrap();
        cleanup(&c);
        unsafe { std::env::remove_var("KL_TEST_SIGNING_C") };

        let reqs = t.requests.lock().unwrap();
        assert_eq!(reqs.len(), 3);
        assert_eq!(reqs[2].3, reqs[0].3, "the approved request is repeated");
        assert!(
            reqs[2]
                .2
                .iter()
                .any(|(k, v)| k == crate::api::CONFIRMATION_HEADER && v == "c1")
        );
    }

    /// Confirm-gated server-side: the retry after the approval must reach the
    /// same app.
    #[test]
    fn delete_waits_for_the_approval_and_retries_the_same_app() {
        let pending = r#"{"confirmation":{"id":"conf1","status":"pending","approveUrl":"https://app.keylight.dev/c/conf1","expiresInSeconds":600}}"#;
        let t = transport(vec![
            resp(202, pending, None),
            resp(200, r#"{"status":"approved"}"#, Some(0)),
            resp(200, r#"{"deleted":true,"warnings":[]}"#, None),
        ]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        let command = ProductsCommand::Delete {
            product_id: "my-app".into(),
        };
        run(&c, &d, command).unwrap();
        cleanup(&c);

        for i in [0, 2] {
            let (method, url, body) = request_at(&t, i);
            assert_eq!(method, "DELETE");
            assert!(url.ends_with("/v1/products/my-app"), "got {url}");
            assert!(body.is_none());
        }
    }

    #[test]
    fn stripe_secret_remove_is_a_delete() {
        let t = transport(vec![resp(200, PRODUCT, None)]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        stripe_secret_remove(&c, &d, "my-app").unwrap();
        cleanup(&c);

        let (method, url, body) = request_at(&t, 0);
        assert_eq!(method, "DELETE");
        assert!(
            url.ends_with("/v1/products/my-app/stripe-webhook-secret"),
            "got {url}"
        );
        assert!(body.is_none());
    }

    #[test]
    fn test_mode_enable_reads_both_secrets_from_the_environment() {
        // SAFETY: single-threaded within this test; the vars are uniquely
        // named so no other test observes them.
        unsafe {
            std::env::set_var("KL_TEST_SECRET_A", "sk_test_123");
            std::env::set_var("KL_TEST_SECRET_B", "whsec_456");
        }
        let t = transport(vec![resp(200, "{}", None)]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        test_mode_enable(&c, &d, "my-app", "KL_TEST_SECRET_A", "KL_TEST_SECRET_B").unwrap();
        cleanup(&c);

        let (method, url, body) = request_at(&t, 0);
        assert_eq!(method, "POST");
        assert!(url.ends_with("/v1/products/my-app/test-mode"), "got {url}");
        let sent: serde_json::Value = serde_json::from_str(&body.unwrap()).unwrap();
        assert_eq!(sent["stripeTestSecretKey"], "sk_test_123");
        assert_eq!(sent["stripeTestWebhookSecret"], "whsec_456");
        unsafe {
            std::env::remove_var("KL_TEST_SECRET_A");
            std::env::remove_var("KL_TEST_SECRET_B");
        }
    }

    /// A missing secret must fail before any network call, with a message
    /// naming the variable to set.
    #[test]
    fn test_mode_enable_without_the_env_var_fails_before_calling_the_api() {
        let t = transport(vec![]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        let err = test_mode_enable(&c, &d, "my-app", "KL_DEFINITELY_UNSET_VAR", "ALSO_UNSET")
            .unwrap_err();
        cleanup(&c);
        assert!(
            err.to_string().contains("KL_DEFINITELY_UNSET_VAR"),
            "the message must name the variable: {err}"
        );
        assert!(t.requests.lock().unwrap().is_empty());
    }

    #[test]
    fn test_mode_disable_is_a_delete() {
        let t = transport(vec![resp(200, "{}", None)]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        test_mode_disable(&c, &d, "my-app").unwrap();
        cleanup(&c);

        let (method, url, _) = request_at(&t, 0);
        assert_eq!(method, "DELETE");
        assert!(url.ends_with("/v1/products/my-app/test-mode"), "got {url}");
    }

    /// Omitting both toggles means "update prices, leave enabled alone" —
    /// unlike free-tier, `enabled` is optional on this endpoint.
    #[test]
    fn product_integrations_omits_enabled_when_neither_flag_is_given() {
        let t = transport(vec![resp(200, "{}", None)]);
        let o = RecordingOpener::new();
        let d = deps(&t, &o);
        let c = ctx(true);
        integrations_set(
            &c,
            &d,
            "my-app",
            "stripe",
            false,
            false,
            Some(r#"{"pro":"price_123"}"#.into()),
            None,
        )
        .unwrap();
        cleanup(&c);

        let (method, url, body) = request_at(&t, 0);
        assert_eq!(method, "POST");
        assert!(
            url.ends_with("/v1/products/my-app/integrations/stripe"),
            "got {url}"
        );
        let sent: serde_json::Value = serde_json::from_str(&body.unwrap()).unwrap();
        assert!(!sent.as_object().unwrap().contains_key("enabled"));
        // The flag's JSON is forwarded as JSON, not as a quoted string.
        assert_eq!(sent["prices"]["pro"], "price_123");
    }
}
