use anyhow::Result;
use thirtyfour::prelude::*;

pub async fn save_and_reload(driver: &WebDriver) -> Result<()> {
    driver
        .find(By::Css("nav a[href='/settings']"))
        .await?
        .click()
        .await?;
    let field = driver.query(By::Css("#settings-requests")).first().await?;
    let capture = driver
        .find(By::XPath(
            "//label[contains(.,'Capture request and response bodies')]/input",
        ))
        .await?;
    anyhow::ensure!(
        !capture.is_selected().await?,
        "body capture should start disabled"
    );
    capture.click().await?;
    let document = driver.find(By::Tag("html")).await?;
    // Edit as a person does: WebDriver's clear fires no input event, and the number field
    // re-renders on focus, which would put the stale value back under the typed digits.
    field.click().await?;
    field.send_keys(Key::Control + "a").await?;
    field.send_keys("42").await?;
    anyhow::ensure!(
        field.prop("value").await?.as_deref() == Some("42"),
        "the retention field did not take the typed value"
    );
    driver
        .find(By::Css("form.form-page button[type=submit]"))
        .await?
        .click()
        .await?;
    driver
        .query(By::XPath(
            "//*[contains(@class,'toast') and contains(normalize-space(.),'Gateway settings saved')]",
        ))
        .first()
        .await?;
    anyhow::ensure!(
        document == driver.find(By::Tag("html")).await?,
        "saving settings replaced the document"
    );
    driver.refresh().await?;
    let field = driver.query(By::Css("#settings-requests")).first().await?;
    anyhow::ensure!(
        field.prop("value").await?.as_deref() == Some("42"),
        "the saved retention did not survive a reload"
    );
    Ok(())
}
