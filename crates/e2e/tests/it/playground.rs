use anyhow::{Result, ensure};
use thirtyfour::prelude::*;

pub async fn resume_from_key(driver: &WebDriver) -> Result<()> {
    driver
        .query(By::XPath(
            "//button[normalize-space()='Open in playground']",
        ))
        .and_displayed()
        .first()
        .await?
        .click()
        .await?;
    let draft = By::Id("play-message");
    driver
        .query(draft.clone())
        .first()
        .await?
        .send_keys("Draft for the next turn")
        .await?;
    ensure!(
        driver
            .current_url()
            .await?
            .query_pairs()
            .all(|(name, _)| name != "key")
    );
    driver
        .find(By::Css(".site-nav a[href='/keys']"))
        .await?
        .click()
        .await?;
    driver
        .query(By::XPath("//h1[normalize-space()='Virtual keys']"))
        .first()
        .await?;
    driver
        .find(By::Css(".site-nav a[href='/playground']"))
        .await?
        .click()
        .await?;
    for reload in [false, true] {
        if reload {
            driver.refresh().await?;
        }
        let value = driver
            .query(draft.clone())
            .first()
            .await?
            .prop("value")
            .await?;
        ensure!(value.as_deref() == Some("Draft for the next turn"));
        let key = driver
            .query(By::Css("#play-key:not(:disabled)"))
            .first()
            .await?;
        ensure!(key.prop("value").await?.as_deref() == Some("observatory-app"));
    }
    driver
        .find(By::XPath("//button[normalize-space()='New session']"))
        .await?
        .click()
        .await?;
    driver.refresh().await?;
    ensure!(
        driver
            .query(draft)
            .first()
            .await?
            .prop("value")
            .await?
            .as_deref()
            == Some("")
    );
    Ok(())
}
