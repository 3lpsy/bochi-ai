use anyhow::Result;
use thirtyfour::prelude::*;

/// Tabs into a grouped count and types over it, as a person does. Keyboard focus selects the
/// whole field, so the typed digits must replace "1,000,000", never land after it.
pub async fn retype_grouped_count(driver: &WebDriver, origin: &str) -> Result<()> {
    driver.goto(format!("{origin}/models/new")).await?;
    driver
        .query(By::XPath(
            "//a[contains(@class,'tile')][not(.//span[normalize-space()='Blank model'])]",
        ))
        .first()
        .await?
        .click()
        .await?;
    let preset_path = driver.current_url().await?;
    anyhow::ensure!(
        preset_path.path().starts_with("/models/new/"),
        "the preset form has its own path"
    );
    driver.refresh().await?;
    let context = driver.query(By::Css("#model-context")).first().await?;
    let seeded = context.prop("value").await?.unwrap_or_default();
    anyhow::ensure!(
        seeded.contains(','),
        "a preset should seed grouped digits, got {seeded:?}"
    );
    driver.find(By::Css("#model-output")).await?.click().await?;
    driver
        .action_chain()
        .key_down(Key::Shift)
        .send_keys(Key::Tab)
        .key_up(Key::Shift)
        .perform()
        .await?;
    driver.action_chain().send_keys("64000").perform().await?;
    let typed = context.prop("value").await?;
    anyhow::ensure!(
        typed.as_deref() == Some("64000"),
        "typing over a tabbed-into count gave {typed:?}"
    );
    driver.action_chain().send_keys(Key::Tab).perform().await?;
    let blurred = context.prop("value").await?;
    anyhow::ensure!(
        blurred.as_deref() == Some("64,000"),
        "leaving the field should group it, got {blurred:?}"
    );
    // Cancel discards without the unsaved-changes prompt.
    driver
        .find(By::XPath(
            "//footer[contains(@class,'form-footer')]//a[normalize-space()='Cancel']",
        ))
        .await?
        .click()
        .await?;
    driver
        .query(By::XPath("//h1[normalize-space()='Models']"))
        .first()
        .await?;
    Ok(())
}
