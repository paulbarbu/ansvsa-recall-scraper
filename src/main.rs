use anyhow::{Context, Result};
use clap::Parser;
use regex::Regex;
use reqwest::Client;
use scraper::{Html, Selector};
use serde::Serialize;
use std::collections::HashSet;
use url::Url;

#[derive(Parser)]
struct Args {
    /// URL(s) to fetch (comma-separated)
    #[arg(short, long, value_delimiter = ',')]
    url: Vec<String>,

    /// Output as compact JSON
    #[arg(long, default_value_t = false)]
    compact: bool,
}

#[derive(Serialize)]
struct Item {
    url: String,
    title: String,
}

#[tokio::main]
async fn main() -> Result<()> {
    let args = Args::parse();

    let urls = if args.url.is_empty() {
        vec!["https://www.ansvsa.ro/informatii-pentru-public/produse-rechemateretrase/".to_string()]
    } else {
        args.url
    };

    let client = Client::builder()
        .user_agent("recall-scraper/0.1 (+https://example.com)")
        .build()?;

    let mut all_items: Vec<Item> = Vec::new();
    let mut seen = HashSet::new();

    // regex to match recall-related text (Romanian variations)
    let text_re = Regex::new(r"(?i)rechemare|rechemări|retragere|retras|avertizare").unwrap();

    for u in urls {
        match process_url(&client, &u, &text_re).await {
            Ok(items) => {
                for it in items {
                    if seen.insert(it.url.clone()) {
                        all_items.push(it);
                    }
                }
            }
            Err(e) => eprintln!("Error processing {}: {}", u, e),
        }
    }

    if args.compact {
        println!("{}", serde_json::to_string(&all_items)?);
    } else {
        println!("{}", serde_json::to_string_pretty(&all_items)?);
    }

    Ok(())
}

async fn process_url(client: &Client, raw_url: &str, text_re: &Regex) -> Result<Vec<Item>> {
    let resp = client
        .get(raw_url)
        .send()
        .await
        .with_context(|| format!("GET {}", raw_url))?
        .error_for_status()
        .with_context(|| format!("Non-success status for {}", raw_url))?;

    let final_url = resp.url().clone();
    let body = resp.text().await.with_context(|| "reading response body")?;

    let doc = Html::parse_document(&body);
    let a_sel = Selector::parse("a").unwrap();

    let mut items = Vec::new();

    for a in doc.select(&a_sel) {
        if let Some(href) = a.value().attr("href") {
            // Resolve href against final URL
            if let Ok(resolved) = final_url.join(href) {
                let href_str = resolved.into_string();
                let title = a.text().collect::<Vec<_>>().join(" ").trim().to_string();

                let is_pdf = href_str.to_lowercase().ends_with(".pdf");
                let text_match = text_re.is_match(&title);

                if is_pdf || text_match {
                    items.push(Item { url: href_str, title });
                }
            }
        }
    }

    Ok(items)
}
