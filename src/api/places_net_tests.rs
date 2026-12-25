// SPDX-FileCopyrightText: Copyright the OST contributors
// SPDX-License-Identifier: MIT

//! Places' and the location service's requests against the local test
//! server.

use super::*;
use crate::test_support::{MINTED_TOKEN, MockServer, Reply, signed_in_config};
use serde_json::json;

const MT: &str = "https://teams.microsoft.com/api/mt/amer/v2.0/places/";
const LOC: &str = "https://loc.teams.microsoft.com/amer";

fn bearer() -> String {
    format!("Bearer {MINTED_TOKEN}")
}

/// A signed-in client whose region has the IC3 location service.
fn located(server: &MockServer) -> TeamsClient {
    let mut cfg = signed_in_config();
    let mut gtms = cfg.get_region_gtms().unwrap();
    gtms["iC3LocationService"] = json!(format!("{LOC}/"));
    cfg.set_region_gtms(gtms);
    server.mint_tokens();
    server.sign_in_with(cfg)
}

#[tokio::test]
async fn buildings_come_from_find_places_in_teams_order() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    server.json(
        "GET",
        &format!("{MT}findPlaces"),
        200,
        json!({"data": {"places": [
            {"id": "b10", "name": "Building 10"},
            {"placeId": "b9", "displayName": "building 9", "address": {"city": "Jax"}},
            {"id": "nameless"},
        ]}}),
    );
    let got = buildings(&client, false).await.unwrap();
    assert_eq!(
        got.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(),
        ["b9", "b10"]
    );
    assert_eq!(got[0].city, "Jax");
    let sent = server.requests_to(&format!("{MT}findPlaces"));
    assert_eq!(
        sent[0].query("filterQuery").as_deref(),
        Some(r#"Type = "Building""#)
    );
    assert_eq!(sent[0].header("authorization"), Some(bearer().as_str()));
}

#[tokio::test]
async fn the_new_building_list_and_one_building() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    server.json(
        "GET",
        &format!("{MT}getBuildings"),
        200,
        json!({"places": [{"id": "a", "name": "Annex"}]}),
    );
    let got = buildings(&client, true).await.unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].name, "Annex");
    assert_eq!(
        server.requests_to(&format!("{MT}getBuildings"))[0].query("filterQuery"),
        None
    );

    // One building: only when Places answers exactly one.
    server.json(
        "GET",
        &format!("{MT}findPlaces"),
        200,
        json!({"data": {"places": [{"id": "hq", "name": "HQ"}]}}),
    );
    let one = building_by_id(&client, "hq").await.unwrap().unwrap();
    assert_eq!(one.name, "HQ");
    assert_eq!(
        server.requests_to(&format!("{MT}findPlaces"))[0]
            .query("filterQuery")
            .as_deref(),
        Some(r#"Type = "Building" AND Id = "hq""#)
    );
    server.json(
        "GET",
        &format!("{MT}findPlaces"),
        200,
        json!({"data": {"places": [{"id": "a", "name": "A"}, {"id": "b", "name": "B"}]}}),
    );
    assert_eq!(building_by_id(&client, "a").await.unwrap(), None);
    // No places at all reads as an empty list.
    server.json("GET", &format!("{MT}findPlaces"), 200, json!({}));
    assert!(
        find_places(&client, BUILDINGS_FILTER)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(get_buildings(&client).await.is_ok());
}

#[tokio::test]
async fn places_errors() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    server.on("GET", MT, |_| Reply::status(503));
    let e = buildings(&client, false).await.unwrap_err();
    assert!(format!("{e:#}").contains("v2.0/places/findPlaces"), "{e:#}");
    server.on("GET", MT, |_| Reply::text(200, "not json"));
    let e = get_buildings(&client).await.unwrap_err();
    assert!(format!("{e:#}").contains("getBuildings reply"), "{e:#}");

    // No middle tier.
    let mut cfg = signed_in_config();
    cfg.set_region_gtms(json!({}));
    let client = server.sign_in_with(cfg);
    let e = buildings(&client, true).await.unwrap_err();
    assert!(format!("{e:#}").contains("No middle-tier address"));
}

#[tokio::test]
async fn ssid_allow_list_with_teams_headers() {
    let server = MockServer::start();
    let client = located(&server);
    let url = format!("{LOC}/v1/me/ssid-allowlist");
    server.json(
        "GET",
        &url,
        200,
        json!({"SSIDList": ["Office", "Guest", 3]}),
    );
    let got = ssid_allow_list(&client, "ep-1").await.unwrap();
    assert_eq!(got, ["Office", "Guest"]);
    let sent = &server.requests_to(&url)[0];
    assert_eq!(sent.header("authorization"), Some(bearer().as_str()));
    assert_eq!(sent.header("x-ms-endpoint-id"), Some("ep-1"));
    assert_eq!(sent.header("x-ms-client-type"), Some("desktop"));
    assert_eq!(sent.header("x-ms-client-os"), Some("linux"));
    assert_eq!(
        sent.header("x-ms-client-user-agent"),
        Some("Teams-V2-desktop")
    );
    assert!(sent.header("ms-cv").is_some_and(|c| c.ends_with(".0")));
    // A device id in GUID form (from the machine id, or a new one).
    let dev = sent.header("x-ms-client-device-id").unwrap();
    assert!(uuid::Uuid::parse_str(dev).is_ok(), "{dev}");
    assert!(sent.header("x-ms-correlation-id").is_some());

    server.on("GET", &url, |_| Reply::text(403, "policy off"));
    let e = ssid_allow_list(&client, "ep-1").await.unwrap_err();
    assert!(format!("{e:#}").contains("HTTP 403 policy off"), "{e:#}");
    server.on("GET", &url, |_| Reply::text(200, "x"));
    assert!(ssid_allow_list(&client, "ep-1").await.is_err());
}

#[tokio::test]
async fn reporting_a_network_checks_you_in() {
    let server = MockServer::start();
    let client = located(&server);
    let url = format!("{LOC}/v1/me/endpoints/ep-1/location/network");
    server.json(
        "PUT",
        &url,
        200,
        json!({"placeId": "p1", "name": "OST Test Building"}),
    );
    let at = crate::clock::parse_instant("2026-11-20T17:00:00Z").unwrap();
    let body = network_body("00:00:5e:00:53:02", Some("Office"), at);
    let got = report_network(&client, "ep-1", &body).await.unwrap();
    assert_eq!(
        got,
        Detected::Building {
            id: "p1".into(),
            name: "OST Test Building".into()
        }
    );
    let sent = &server.requests_to(&url)[0];
    assert_eq!(sent.method, "PUT");
    assert_eq!(sent.json(), body);
    assert_eq!(sent.header("content-type"), Some("application/json"));

    server.on("PUT", &url, |_| Reply::status(207));
    assert_eq!(
        report_network(&client, "ep-1", &body).await.unwrap(),
        Detected::Office
    );
    server.on("PUT", &url, |_| Reply::status(404));
    assert_eq!(
        report_network(&client, "ep-1", &body).await.unwrap(),
        Detected::NotFound
    );
    server.on("PUT", &url, |_| Reply::text(500, "boom"));
    let e = report_network(&client, "ep-1", &body).await.unwrap_err();
    assert!(format!("{e:#}").contains("Report network: HTTP 500 boom"));
}

#[tokio::test]
async fn resolving_and_leaving_a_network() {
    let server = MockServer::start();
    let client = located(&server);
    let url = format!("{LOC}/v1/me/endpoints/ep-2/location/wifiNetwork");
    server.json("GET", &url, 200, json!({"placeId": "p2", "name": "Annex"}));
    let got = resolve_network(&client, "ep-2", "aa:bb", Some("Guest"))
        .await
        .unwrap();
    assert_eq!(
        got,
        Detected::Building {
            id: "p2".into(),
            name: "Annex".into()
        }
    );
    let sent = &server.requests_to(&url)[0];
    assert_eq!(sent.query("bssid").as_deref(), Some("aa:bb"));
    assert_eq!(sent.query("ssid").as_deref(), Some("Guest"));
    server.on("GET", &url, |_| Reply::status(207));
    assert_eq!(
        resolve_network(&client, "ep-2", "aa:bb", None)
            .await
            .unwrap(),
        Detected::Office
    );
    server.on("GET", &url, |_| Reply::status(404));
    assert_eq!(
        resolve_network(&client, "ep-2", "aa:bb", None)
            .await
            .unwrap(),
        Detected::NotFound
    );
    server.on("GET", &url, |_| Reply::status(500));
    let e = resolve_network(&client, "ep-2", "aa:bb", None)
        .await
        .unwrap_err();
    assert!(format!("{e:#}").contains("Resolve network: HTTP 500"));

    server.on("DELETE", &url, |_| Reply::status(204));
    report_remote(&client, "ep-2").await.unwrap();
    assert_eq!(
        server
            .requests_to(&url)
            .iter()
            .filter(|r| r.method == "DELETE")
            .count(),
        1
    );
    server.on("DELETE", &url, |_| Reply::status(401));
    let e = report_remote(&client, "ep-2").await.unwrap_err();
    assert!(format!("{e:#}").contains("Check out: HTTP 401"));
}

#[tokio::test]
async fn no_location_service_sends_nothing() {
    let server = MockServer::start();
    let client = server.sign_in();
    server.mint_tokens();
    let e = ssid_allow_list(&client, "ep").await.unwrap_err();
    assert!(format!("{e:#}").contains("No IC3 location service address"));
    assert!(report_remote(&client, "ep").await.is_err());
    assert!(server.requests().is_empty());
}

#[test]
fn collation_details() {
    use std::cmp::Ordering;
    assert_eq!(collate("Room 007", "room 7"), Ordering::Equal);
    assert_eq!(collate("a", "a b"), Ordering::Less);
    assert_eq!(collate("Élan", "elan"), Ordering::Equal);
    assert_eq!(collate("x2", "x10"), Ordering::Less);
    assert_eq!(collate("b", "a"), Ordering::Greater);
    // Every mapped letter deburrs to basic Latin.
    let all = "ÀÁÂÃÄÅĀĂĄàáâãäåāăąÇĆĈĊČçćĉċčÐĎĐðďđÈÉÊËĒĔĖĘĚèéêëēĕėęěĜĞĠĢĝğġģĤĦĥħÌÍÎÏĨĪĬĮİìíîïĩīĭįıĴĵĶķĸĹĻĽĿŁĺļľŀłÑŃŅŇŊñńņňŋÒÓÔÕÖØŌŎŐòóôõöøōŏőŔŖŘŕŗřŚŜŞŠśŝşšſŢŤŦţťŧÙÚÛÜŨŪŬŮŰŲùúûüũūŭůűųŴŵÝŶŸýÿŷŹŻŽźżžÆæÞþßĲĳŒœŉ";
    assert!(deburr(all).is_ascii());
    assert_eq!(deburr("ĲŉÞ"), "IJ'nTh");
    assert_eq!(deburr("a\u{fe20}\u{20d0}b"), "ab");
    assert!(!os_version().contains('\n'));
}
