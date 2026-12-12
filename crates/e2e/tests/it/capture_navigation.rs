use anyhow::{Result, ensure};
use thirtyfour::prelude::*;

pub async fn switch_tabs(driver: &WebDriver, origin: &str) -> Result<()> {
    driver.goto(format!("{origin}/requests")).await?;
    let full = driver.query(By::LinkText("Full requests")).first().await?;
    let activity_y = full.rect().await?.y;
    full.click().await?;
    let logs = driver
        .query(By::Css(".site-nav a[href='/requests'][aria-current]"))
        .first()
        .await?;
    ensure!(logs.is_displayed().await?);
    let full = driver
        .query(By::Css(".tabs a.active[href='/requests/full']"))
        .first()
        .await?;
    ensure!((full.rect().await?.y - activity_y).abs() <= 1.0);
    Ok(())
}

pub async fn drawer(driver: &WebDriver) -> Result<()> {
    let before = driver.current_url().await?;
    driver
        .query(By::XPath("//button[normalize-space()='Request details']"))
        .and_displayed()
        .first()
        .await?
        .click()
        .await?;
    let dialog = driver.query(By::Css("dialog.drawer[open]")).first().await?;
    let opened = driver.current_url().await?;
    ensure!(opened.path() == before.path());
    ensure!(
        opened
            .query_pairs()
            .any(|(k, v)| k == "details" && v == "1")
    );
    dialog
        .find(By::Css("button[aria-label=Close]"))
        .await?
        .click()
        .await?;
    // Closing pops the pushed `?details=1` entry asynchronously via history.back().
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while driver.current_url().await? != before {
        ensure!(
            std::time::Instant::now() < deadline,
            "closing Request details did not restore {before}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    Ok(())
}

pub async fn search_turns(driver: &WebDriver) -> Result<()> {
    let before = driver.current_url().await?;
    ensure!(before.path().starts_with("/requests/conversations/"));
    let search = By::Css("input[aria-label='Search this conversation']");
    let field = driver.query(search.clone()).and_displayed().first().await?;
    field.send_keys("two miles").await?;
    field.send_keys(Key::Enter).await?;
    driver
        .query(By::Css("button[title^='trail-second ']"))
        .first()
        .await?;
    ensure!(
        driver
            .find_all(By::Css("button[title^='trail-first ']"))
            .await?
            .is_empty()
    );
    ensure!(!driver.current_url().await?.as_str().contains("miles"));
    let field = driver.find(search).await?;
    field.send_keys(Key::Control + "a").await?;
    field.send_keys(Key::Backspace).await?;
    field.send_keys(Key::Enter).await?;
    driver
        .query(By::Css("button[title^='trail-first ']"))
        .first()
        .await?;
    Ok(())
}
