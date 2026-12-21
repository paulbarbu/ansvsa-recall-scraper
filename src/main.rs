use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use clap::Parser;
use reqwest::Client;
use scraper::{Html, Selector};
use serde::Serialize;
use std::collections::HashSet;
use chrono::serde::ts_seconds_option;
use rusqlite::{params, Connection};
mod ntfy;

/// Above this many new items, send one summary notification instead of one per item
/// (keeps us well inside ntfy.sh rate limits).
const MAX_INDIVIDUAL_NOTIFICATIONS: usize = 5;
const RECALLS_PAGE: &str = "https://www.ansvsa.ro/informatii-pentru-public/produse-rechemateretrase/";

#[derive(Parser)]
struct Args {
    /// URL(s) to fetch (comma-separated)
    #[arg(short, long, value_delimiter = ',')]
    url: Vec<String>,

    /// Output as compact JSON
    #[arg(long, default_value_t = false)]
    compact: bool,

    /// Path to the SQLite database
    #[arg(long, env = "RECALL_DB", default_value = "items.db")]
    db: String,

    /// Don't send notifications (still records new items in the DB)
    #[arg(long, default_value_t = false)]
    no_notify: bool,
}

#[derive(Serialize, Clone)]
struct Item {
    url: String,
    title: String,
    #[serde(with="ts_seconds_option")]
    datetime: Option<DateTime<Utc>>,
}
#[tokio::main]
async fn main() -> Result<()> {
    // Load a local `.env` if present (no-op when env vars come from the environment)
    let _ = dotenvy::dotenv();
    let args = Args::parse();

    let urls = if args.url.is_empty() {
        vec![RECALLS_PAGE.to_string()]
    } else {
        args.url
    };

    // ansvsa.ro serves an incomplete certificate chain (it omits the
    // "Sectigo Public Server Authentication CA DV R36" intermediate). Browsers
    // fetch it via AIA, but reqwest doesn't, so we bundle it ourselves.
    let sectigo_dv_r36 = reqwest::Certificate::from_pem(include_bytes!(
        "../certs/sectigo-public-server-authentication-ca-dv-r36.pem"
    ))?;

    let client = Client::builder()
        .user_agent("recall-scraper/0.1 (+https://example.com)")
        .add_root_certificate(sectigo_dv_r36)
        .build()?;

    let mut all_items: Vec<Item> = Vec::new();
    let mut new_items: Vec<Item> = Vec::new();
    let mut seen = HashSet::new();

    // Open (or create) the SQLite database and ensure schema
    let conn = Connection::open(&args.db)
        .with_context(|| format!("opening database {}", args.db))?;
    conn.execute(
        r#"CREATE TABLE IF NOT EXISTS items (
            id INTEGER PRIMARY KEY,
            url TEXT NOT NULL,
            title TEXT NOT NULL,
            datetime INTEGER,
            UNIQUE(url, title, datetime)
        )"#,
        [],
    )?;

    // On the very first run every item on the page is "new"; record them silently
    // instead of sending hundreds of notifications.
    let first_run: bool =
        conn.query_row("SELECT COUNT(*) = 0 FROM items", [], |r| r.get(0))?;

    for u in urls {
        match process_url(&client, &u).await {
            Ok(items) => {
                for it in items {
                    // Persist item (ignore duplicates due to UNIQUE constraint)
                    let dt = it.datetime.map(|d| d.timestamp());
                    let res = conn.execute(
                        "INSERT OR IGNORE INTO items (url, title, datetime) VALUES (?1, ?2, ?3)",
                        params![it.url, it.title, dt],
                    )?;

                    if res >= 1 {
                        new_items.push(it.clone());
                    }

                    if seen.insert(it.url.clone()) {
                        all_items.push(it);
                    }
                }
            }
            Err(e) => eprintln!("Error processing {}: {}", u, e),
        }
    }

    if args.compact {
        println!("{}", serde_json::to_string(&new_items)?);
    } else {
        println!("{}", serde_json::to_string_pretty(&new_items)?);
    }

    if new_items.is_empty() {
        eprintln!("No new items");
    } else if first_run {
        eprintln!(
            "Empty database: recorded {} existing items without notifying",
            new_items.len()
        );
    } else if args.no_notify {
        eprintln!("{} new items (notifications disabled)", new_items.len());
    } else {
        match ntfy::Ntfy::from_env() {
            Some(ntfy) => notify(&client, &ntfy, &new_items).await,
            None => eprintln!(
                "{} new items, but NTFY_TOPIC is not set; not notifying",
                new_items.len()
            ),
        }
    }

    Ok(())
}

/// Best-effort: failures are logged, the items are already saved in the DB either way.
async fn notify(client: &Client, ntfy: &ntfy::Ntfy, items: &[Item]) {
    if items.len() <= MAX_INDIVIDUAL_NOTIFICATIONS {
        for it in items {
            let published = it
                .datetime
                .map(|d| format!("Published {}. ", d.format("%d.%m.%Y")))
                .unwrap_or_default();
            let message = format!("{}Tap to open the recall notice.", published);
            let msg = ntfy::Message {
                title: &it.title,
                message: &message,
                click: Some(&it.url),
                tags: &["warning"],
            };
            match ntfy.send(client, &msg).await {
                Ok(()) => eprintln!("Notified: {}", it.title),
                Err(e) => eprintln!("Failed to notify about {}: {:#}", it.url, e),
            }
        }
    } else {
        let title = format!("{} new product recalls", items.len());
        let message = items
            .iter()
            .map(|i| format!("• {}", i.title))
            .collect::<Vec<_>>()
            .join("\n");
        let msg = ntfy::Message {
            title: &title,
            message: &message,
            click: Some(RECALLS_PAGE),
            tags: &["warning"],
        };
        match ntfy.send(client, &msg).await {
            Ok(()) => eprintln!("Notified: {}", title),
            Err(e) => eprintln!("Failed to send summary notification: {:#}", e),
        }
    }
}

fn get_recalled_item(parent_el: scraper::ElementRef<'_>) -> Option<(String, String)> {
    let a_sel = Selector::parse("h4.pt-cv-title > a").unwrap();
    let a = parent_el.select(&a_sel).next();

    if let Some(a) = a {
        if let Some(href) = a.value().attr("href") {
            let is_pdf = href.to_lowercase().ends_with(".pdf");

            if is_pdf {
                let title = a.text().collect::<Vec<_>>().join(" ").trim().to_string();

                return Some((href.to_string(), title)); // TODO : I feel this could be better
            }
        }
    }

    None
}

fn get_datetime(parent_el: scraper::ElementRef<'_>) -> Option<DateTime<Utc>>
{
    let date_sel =
        Selector::parse("h4.pt-cv-title + div.pt-cv-meta-fields > span.entry-date > time").unwrap();

    parent_el.select(&date_sel).next().and_then(|date_element| {
        date_element
            .value()
            .attr("datetime")
            .map(|dt| DateTime::parse_from_rfc3339(dt).ok().map(|fixed_offset_dt| fixed_offset_dt.with_timezone(&Utc))).flatten()
    })
}

async fn process_url(client: &Client, raw_url: &str) -> Result<Vec<Item>> {
    let resp = client
        .get(raw_url)
        .send()
        .await
        .with_context(|| format!("GET {}", raw_url))?
        .error_for_status()
        .with_context(|| format!("Non-success status for {}", raw_url))?;
    let body = resp.text().await.with_context(|| "reading response body")?;

    let doc = Html::parse_document(&body);
    let item_sel = Selector::parse("div.pt-cv-ifield").unwrap();

    let mut items = Vec::new();

    for i in doc.select(&item_sel) {
        let (url, title) = get_recalled_item(i).unwrap_or((String::new(), String::new()));
        if url.is_empty() || title.is_empty() {
            eprintln!("No valid recall item found in element, skipping");
            continue;
        }

        items.push(Item {
            url,
            title,
            datetime: get_datetime(i),
        });
    }

    Ok(items)
}
