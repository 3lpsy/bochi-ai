use super::fixture::Fixture;
use anyhow::{Result, ensure};
use bochi_ai_orm::request_capture::{Column, Entity};
use bochi_ai_request_logs::{CaptureContent, CaptureMeta, CapturePolicy, maintain, policy, save};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, sea_query::Expr};
use serde_json::json;
use std::io::Cursor;
use thirtyfour::prelude::*;

const USER: &str = "field+reader&ops";

async fn capture(
    app: &Fixture,
    policy: CapturePolicy,
    id: &str,
    session: Option<&str>,
    question: &str,
    response: String,
) -> Result<()> {
    let request = json!({"messages":[{"role":"user","content":question}]}).to_string();
    save(
        &app.store,
        policy,
        CaptureMeta {
            request_id: id,
            team: "observatory",
            key: "field-notes",
            user_id: Some(USER),
            model: "maple-chat",
            path: "/v1/chat/completions",
            session_id: session,
            status: 200,
        },
        CaptureContent {
            request: Box::new(Cursor::new(request.into_bytes())),
            response: Box::new(Cursor::new(response.into_bytes())),
            request_note: None,
            response_note: None,
            request_truncated: false,
            response_truncated: false,
        },
    )
    .await?;
    Ok(())
}

async fn seed_turns(app: &Fixture) -> Result<()> {
    let model = serde_json::from_value(json!({
        "target":"provider:trails", "upstream_model":"maple-chat", "max_output_tokens":128, "enabled":true
    }))?;
    let policy = policy(&app.store, &model)
        .await?
        .expect("gateway capture enabled in settings");
    let stream = ["The paved ", "loop."]
        .map(|part| {
            format!(
                "data: {}\n\n",
                json!({"choices":[{"delta":{"content":part}}]})
            )
        })
        .concat()
        + "data: [DONE]\n\n";
    capture(
        app,
        policy,
        "trail-first",
        Some("trail-chat"),
        &format!("{}End of field notes.", "Wet rock. ".repeat(28_000)),
        stream,
    )
    .await?;
    let reply = |text: &str| {
        json!({"choices":[{"message":{"role":"assistant","content":text}}]}).to_string()
    };
    capture(
        app,
        policy,
        "trail-second",
        Some("trail-chat"),
        "How long is the loop?",
        reply("About two miles."),
    )
    .await?;
    // A full empty scan precedes the matches; the archived turn is on the second results page.
    for n in 0..101 {
        let text = if n < 36 {
            "Two miles upstream."
        } else {
            "Check the trail board."
        };
        capture(
            app,
            policy,
            &format!("report-{n}"),
            None,
            "Trail report?",
            reply(text),
        )
        .await?;
    }
    Entity::update_many()
        .filter(Column::RequestId.eq("trail-second"))
        .col_expr(Column::ArchiveAt, Expr::value(1_i64))
        .exec(app.store.db())
        .await?;
    maintain(&app.store).await?;
    Ok(())
}

async fn visible(driver: &WebDriver, by: By) -> Result<WebElement> {
    Ok(driver.query(by).and_displayed().first().await?)
}

async fn button(driver: &WebDriver, text: &str) -> Result<()> {
    visible(
        driver,
        By::XPath(format!("//button[normalize-space()='{text}']")),
    )
    .await?
    .click()
    .await?;
    Ok(())
}

async fn message(driver: &WebDriver, role: &str, text: &str) -> Result<()> {
    visible(
        driver,
        By::XPath(format!(
            "//section[h3='{role}']/p[normalize-space()='{text}']"
        )),
    )
    .await?;
    Ok(())
}

async fn direct_request(driver: &WebDriver, app: &Fixture) -> Result<()> {
    let path = "/requests?tab=full&model=maple-chat&user=field%2Breader%26ops&capture=trail-first";
    driver.goto(format!("{}{path}", app.origin)).await?;
    for refresh in [false, true] {
        if refresh {
            driver.refresh().await?;
        }
        message(driver, "Assistant", "The paved loop.").await?;
        let input = |name: &str| By::Css(format!(".capture-filters input[aria-label='{name}']"));
        ensure!(
            driver
                .find(input("Model"))
                .await?
                .prop("value")
                .await?
                .as_deref()
                == Some("maple-chat")
        );
        ensure!(
            driver
                .find(input("User"))
                .await?
                .prop("value")
                .await?
                .as_deref()
                == Some(USER)
        );
    }
    button(driver, "Raw payload").await?;
    button(driver, "Next part").await?;
    visible(
        driver,
        By::XPath("//pre[contains(text(),'End of field notes.')]"),
    )
    .await?;
    button(driver, "Previous part").await?;
    button(driver, "Messages").await?;
    message(driver, "Assistant", "The paved loop.").await?;
    Ok(())
}

pub async fn read_archived_turn(driver: &WebDriver, app: &Fixture) -> Result<()> {
    seed_turns(app).await?;
    super::capture_navigation::switch_tabs(driver, &app.origin).await?;
    direct_request(driver, app).await?;
    let search = By::Css(".capture-filters input[type=search]");
    visible(driver, search.clone())
        .await?
        .send_keys("two miles")
        .await?;
    button(driver, "Search").await?;
    visible(driver, By::Css("button[title^='report-35 ']")).await?;
    button(driver, "Older").await?;
    let selected = By::Css("button[title^='trail-second ']");
    visible(driver, selected.clone()).await?;
    let desktop = driver.get_window_rect().await?;
    driver.set_window_rect(0, 0, 390, 844).await?;
    visible(driver, selected.clone())
        .await?
        .scroll_into_view()
        .await?;
    let list_y: f64 = driver
        .execute("return window.scrollY", vec![])
        .await?
        .convert()?;
    ensure!(list_y > 0.0);
    visible(driver, selected.clone()).await?.click().await?;
    button(driver, "Unarchive").await?;
    message(driver, "User", "How long is the loop?").await?;
    message(driver, "Assistant", "About two miles.").await?;
    super::capture_navigation::drawer(driver).await?;
    visible(driver, By::LinkText("View conversation"))
        .await?
        .click()
        .await?;
    super::capture_navigation::search_turns(driver).await?;
    visible(driver, By::Css("button[title^='trail-first ']"))
        .await?
        .click()
        .await?;
    message(driver, "Assistant", "The paved loop.").await?;
    button(driver, "Raw payload").await?;
    super::capture_navigation::drawer(driver).await?;
    button(driver, "Back to turns").await?;
    visible(driver, By::Css("button[title^='trail-second ']"))
        .await?
        .click()
        .await?;
    visible(driver, By::Css(".capture-mode button[aria-pressed=true]")).await?;
    ensure!(
        visible(driver, By::Css(".capture-mode button[aria-pressed=true]"))
            .await?
            .text()
            .await?
            == "Raw payload"
    );
    button(driver, "Messages").await?;
    let turn_url = driver.current_url().await?;
    button(driver, "Back to turns").await?;
    button(driver, "Back to search").await?;
    message(driver, "Assistant", "About two miles.").await?;
    button(driver, "Back to results").await?;
    let row = visible(driver, selected).await?;
    ensure!(row.attr("aria-pressed").await?.as_deref() == Some("true"));
    ensure!(
        visible(driver, search)
            .await?
            .prop("value")
            .await?
            .as_deref()
            == Some("two miles")
    );
    visible(driver, By::XPath("//button[normalize-space()='Newer']")).await?;
    let within_page: bool = driver
        .execute(
            "return document.documentElement.scrollWidth <= document.documentElement.clientWidth",
            vec![],
        )
        .await?
        .convert()?;
    ensure!(within_page);
    let restored_y: f64 = driver.execute_async(
        "const done = arguments[0]; requestAnimationFrame(() => requestAnimationFrame(() => done(window.scrollY)))", vec![]
    ).await?.convert()?;
    ensure!(
        (restored_y - list_y).abs() <= 3.0,
        "result scroll moved from {list_y} to {restored_y}"
    );
    ensure!(!driver.current_url().await?.as_str().contains("miles"));
    driver.goto(turn_url.as_str()).await?;
    message(driver, "Assistant", "About two miles.").await?;
    visible(
        driver,
        By::XPath("//button[normalize-space()='Back to turns']"),
    )
    .await?;
    driver
        .set_window_rect(
            desktop.x,
            desktop.y,
            desktop.width.try_into()?,
            desktop.height.try_into()?,
        )
        .await?;
    Ok(())
}
