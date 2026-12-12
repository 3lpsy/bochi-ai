use anyhow::{Result, ensure};
use thirtyfour::prelude::*;

/// Catalog selections and operation details restore after a reload and across native history.
pub async fn catalog_and_reference(driver: &WebDriver, origin: &str) -> Result<()> {
    driver.goto(format!("{origin}/providers/new")).await?;
    let tile = driver
        .query(By::Css("a.tile[href^='/providers/new/']"))
        .first()
        .await?;
    tile.click().await?;
    let form = By::Css("form.form-page");
    driver.query(form.clone()).first().await?;
    let url = driver.current_url().await?;
    ensure!(
        url.path().starts_with("/providers/new/"),
        "provider tile should open its form"
    );
    driver.refresh().await?;
    driver.query(form.clone()).first().await?;
    driver.back().await?;
    driver
        .query(By::Css("a.tile[href^='/providers/new/']"))
        .first()
        .await?;
    driver.forward().await?;
    driver.query(form).first().await?;

    driver.goto(format!("{origin}/reference?q=chat")).await?;
    let row = By::Css("table[aria-label='Operations'] a.row-title");
    driver.query(row.clone()).first().await?.click().await?;
    let drawer = By::Css("dialog[open]");
    driver.query(drawer.clone()).first().await?;
    let selected = driver.current_url().await?;
    ensure!(
        selected.query_pairs().any(|(k, _)| k == "operation"),
        "operation selection needs an address"
    );
    driver.refresh().await?;
    driver.query(drawer).first().await?;
    driver.back().await?;
    driver.query(row).first().await?;
    let back = driver.current_url().await?;
    ensure!(
        back.query_pairs().any(|(k, v)| k == "q" && v == "chat"),
        "Back should restore the reference search"
    );
    Ok(())
}
