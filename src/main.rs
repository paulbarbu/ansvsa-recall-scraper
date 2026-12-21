use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use clap::Parser;
use reqwest::Client;
use scraper::{Html, Selector};
use serde::Serialize;
use std::collections::HashSet;
use chrono::serde::ts_seconds_option;
use rusqlite::{params, Connection};

#[derive(Parser)]
struct Args {
    /// URL(s) to fetch (comma-separated)
    #[arg(short, long, value_delimiter = ',')]
    url: Vec<String>,

    /// Output as compact JSON
    #[arg(long, default_value_t = false)]
    compact: bool,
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
    let args = Args::parse();

    let urls = if args.url.is_empty() {
        vec!["https://www.ansvsa.ro/informatii-pentru-public/produse-rechemateretrase/".to_string()]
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
    let conn = Connection::open("items.db")?;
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

    Ok(())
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
