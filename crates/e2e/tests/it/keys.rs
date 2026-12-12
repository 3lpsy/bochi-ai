use anyhow::Result;
use thirtyfour::prelude::*;

/// Creates a key for `team` on its own page, stores the one-time secret and lands on the key's detail.
pub async fn create_key(driver: &WebDriver, origin: &str, team: &str) -> Result<()> {
    driver.goto(format!("{origin}/keys/new")).await?;
    driver
        .query(By::Css("#key-alias"))
        .first()
        .await?
        .send_keys("observatory-app")
        .await?;
    let picker = driver
        .query(By::Css("#key-team:not([disabled])"))
        .first()
        .await?;
    picker.click().await?;
    picker.send_keys(team).await?;
    driver
        .query(By::XPath(format!(
            "//ul[@role='listbox']/li[span[normalize-space()='{team}']]"
        )))
        .first()
        .await?
        .click()
        .await?;
    driver
        .find(By::Css("form.form-page button[type=submit]"))
        .await?
        .click()
        .await?;
    let secret = driver.query(By::Css("dialog.secret[open]")).first().await?;
    let value = secret
        .find(By::Css(".secret-value code"))
        .await?
        .text()
        .await?;
    anyhow::ensure!(
        !value.trim().is_empty(),
        "the new key's secret was not shown"
    );
    secret
        .find(By::Css("label.check input"))
        .await?
        .click()
        .await?;
    secret
        .find(By::XPath(".//button[normalize-space()='Done']"))
        .await?
        .click()
        .await?;
    driver
        .query(By::XPath("//h1[normalize-space()='observatory-app']"))
        .first()
        .await?;
    driver
        .query(By::XPath(
            "//span[contains(@class,'badge') and normalize-space()='Active']",
        ))
        .first()
        .await?;
    Ok(())
}
