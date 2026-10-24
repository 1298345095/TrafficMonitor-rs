//! Explicitly coordinated, read-only installed database fixtures. No IP network request.
use std::path::PathBuf;
use traffic_monitor_rs::geolocation::{GeoDatabase, GeoLanguage, GeoPaths, GeoResult, Region};

#[test]
#[ignore = "uses the two explicitly authorized existing local plugin databases; no downloads"]
fn existing_local_ipv4_and_ipv6_payloads_match_independent_linear_reference() {
    let root = PathBuf::from("D:/TrafficMonitor/plugins");
    let database = GeoDatabase::load(&GeoPaths {
        ipv4: root.join("ip2region.xdb"),
        ipv6: root.join("ip2region_v6.xdb"),
    });
    // Constants recorded by an independent linear member scan, not the production binary search.
    for (address, fields, chinese) in [
        (
            "1.1.1.1",
            ["Australia", "Queensland", "Brisbane", "0", "AU"],
            "澳大利亚 Queensland Brisbane",
        ),
        (
            "8.8.8.8",
            ["United States", "California", "0", "Google LLC", "US"],
            "美国 California Google LLC",
        ),
        (
            "114.114.114.114",
            ["中国", "江苏省", "南京市", "0", "CN"],
            "中国 江苏省 南京市",
        ),
        (
            "2001:4860:4860::8888",
            ["United States", "Florida", "Miami", "Google LLC", "US"],
            "美国 Florida Miami Google LLC",
        ),
        (
            "2606:4700:4700::1111",
            [
                "United Kingdom",
                "England",
                "London",
                "Cloudflare, Inc.",
                "GB",
            ],
            "英国 England London Cloudflare, Inc.",
        ),
        (
            "2400:3200::1",
            ["中国", "浙江省", "杭州市", "阿里", "CN"],
            "中国 浙江省 杭州市 阿里",
        ),
    ] {
        let expected = Region {
            country: fields[0].into(),
            province: fields[1].into(),
            city: fields[2].into(),
            isp: fields[3].into(),
            iso: fields[4].into(),
        };
        let result = database.lookup(address.parse().unwrap());
        println!("existing-local-db {address} {result:?}");
        assert_eq!(result, GeoResult::Found(expected.clone()));
        assert_eq!(expected.text(GeoLanguage::Chinese), chinese);
    }
}
