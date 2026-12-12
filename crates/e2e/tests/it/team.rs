use super::fixture::Fixture;
use anyhow::Result;
use thirtyfour::prelude::*;

async fn journey(driver: &WebDriver, app: &Fixture) -> Result<()> {
    driver.goto(format!("{}/signin", app.origin)).await?;
    // A fresh install has no admin mapping yet, so the setup checklist carries the token form.
    driver
        .query(By::Css("main.auth #bootstrap-token"))
        .first()
        .await?
        .send_keys(&app.credential)
        .await?;
    driver
        .find(By::Css("form button[type=submit]"))
        .await?
        .click()
        .await?;
    driver
        .query(By::Css("nav[aria-label=Gateway] a[href='/teams']"))
        .first()
        .await?
        .click()
        .await?;
    driver
        .query(By::XPath("//a[normalize-space()='Create team']"))
        .first()
        .await?
        .click()
        .await?;
    driver
        .query(By::Css("#team-name"))
        .first()
        .await?
        .send_keys("Observatory team")
        .await?;
    driver
        .find(By::Css("#team-id"))
        .await?
        .send_keys("observatory")
        .await?;
    let models = driver
        .query(By::Css("#team-models:not([disabled])"))
        .first()
        .await?;
    models.click().await?;
    driver
        .query(By::XPath(
            "//ul[@role='listbox']/li[span[normalize-space()='All models']]",
        ))
        .first()
        .await?
        .click()
        .await?;
    driver
        .find(By::Css("form.form-page button[type=submit]"))
        .await?
        .click()
        .await?;
    let title = By::XPath("//h1[normalize-space()='Observatory team']");
    if driver.query(title.clone()).first().await.is_err() {
        // Name the form error the operator would see instead of a bare missing element.
        let shown = driver.find(By::Tag("main")).await?.text().await?;
        anyhow::bail!("creating the team did not open it; the page shows: {shown}");
    }
    driver.goto(format!("{}/teams", app.origin)).await?;
    let row =
        By::XPath("//a[contains(@class,'row-title') and normalize-space()='Observatory team']");
    driver.query(row.clone()).first().await?;
    driver.refresh().await?;
    driver.query(row).first().await?;
    // A partial ID must not open another team.
    driver.goto(format!("{}/teams/observ", app.origin)).await?;
    driver
        .query(By::XPath("//*[normalize-space()='Team not found']"))
        .first()
        .await?;
    driver
        .goto(format!("{}/teams/observatory", app.origin))
        .await?;
    driver.query(title).first().await?;
    super::keys::create_key(driver, &app.origin, "Observatory team").await?;
    super::playground::resume_from_key(driver).await?;
    super::settings::save_and_reload(driver).await?;
    super::captures::read_archived_turn(driver, app).await?;
    super::models::retype_grouped_count(driver, &app.origin).await?;
    super::navigation::catalog_and_reference(driver, &app.origin).await?;
    driver
        .find(By::Css("button.rail-footer"))
        .await?
        .click()
        .await?;
    driver
        .find(By::XPath("//button[normalize-space()='Sign out']"))
        .await?
        .click()
        .await?;
    driver
        .query(By::Css("main.auth #bootstrap-token"))
        .first()
        .await?;
    driver.goto(format!("{}/teams", app.origin)).await?;
    driver
        .query(By::XPath(
            "//main[contains(@class,'auth')]//h1[normalize-space()='Sign in']",
        ))
        .first()
        .await?;
    anyhow::ensure!(driver.current_url().await?.path() == "/signin");
    Ok(())
}

#[tokio::test]
#[ignore = "requires the built web bundle and Chrome"]
async fn operator_edits_a_team_and_signs_out() -> Result<()> {
    let app = Fixture::start().await?;
    let mut caps = DesiredCapabilities::chrome();
    caps.accept_insecure_certs(true)?;
    if let Ok(bin) =
        std::env::var("BOCHI_E2E_CHROME_BINARY").or_else(|_| std::env::var("CHROME_BIN"))
    {
        caps.set_binary(&bin)?;
    }
    if let Some(profile) = &app.profile {
        caps.add_arg(&format!("--user-data-dir={}", profile.display()))?;
    }
    for arg in [
        "--headless=new",
        "--no-sandbox",
        "--disable-dev-shm-usage",
        "--disable-gpu",
        "--window-size=1440,960",
    ] {
        caps.add_arg(arg)?;
    }
    let driver = WebDriver::new(&app.webdriver, caps).await?;
    let result = journey(&driver, &app).await;
    let closed = driver.quit().await;
    result?;
    closed?;
    Ok(())
}
