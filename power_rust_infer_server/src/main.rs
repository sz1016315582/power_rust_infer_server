use clap::Parser;
// Note: we no longer forward to an external scheduler. This binary will
// generate a local mock/example response and store it in-memory so no
// external mock program is required.
use serde::{Deserialize, Serialize};
use reqwest::Client;
use std::net::IpAddr;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Arc;
use tokio::sync::RwLock;
use tracing::{error, info};
use tracing_subscriber;
use warp::Filter;

// CLI / config
#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Host to bind
    #[arg(long, default_value = "0.0.0.0")]
    host: String,

    /// Port to listen on
    #[arg(long, default_value = "9100")]
    port: u16,

    /// Scheduler base URL (request_scheduler service)
    #[arg(long, default_value = "http://localhost:8090")]
    scheduler_url: String,

    /// Scheduler request timeout in seconds
    #[arg(long, default_value_t = 60)]
    scheduler_timeout: u64,

    /// Type mapping YAML path
    #[arg(long, default_value = "type_labels.yaml")]
    type_mapping: String,

    /// Label font path (optional)
    #[arg(long, default_value = "../fonts/SimHei.ttf")]
    label_font: String,
    /// Model path for local model files (optional)
    #[arg(long, default_value = "")]
    model_path: String,
}

// In-memory store for results keyed by requestId
type Store = Arc<RwLock<HashMap<String, Value>>>;

// Power adapter request/response shapes (partial/generic)
#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct PicAnalyseRequest {
    request_host_ip: Option<String>,
    request_host_port: Option<String>,
    request_id: String,
    object_list: Option<Value>, // keep generic; original has objectList
}

#[derive(Debug, Serialize)]
struct SimpleCodeResponse {
    code: i32,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let args = Args::parse();
    info!(
        "Starting power_rust_infer_server on {}:{}",
        args.host, args.port
    );
    info!("scheduler_url = {}", args.scheduler_url);

    // Try to load type mapping file (optional). We parse it into a HashMap<String,String>
    // so mock result generation can look up a human-friendly `desc` for each type.
    let type_map: std::sync::Arc<std::collections::HashMap<String, String>> =
        match std::fs::read_to_string(&args.type_mapping) {
            Ok(s) => match serde_yaml::from_str::<std::collections::HashMap<String, String>>(&s) {
                Ok(m) => {
                    info!("Loaded type mapping ({} entries)", m.len());
                    std::sync::Arc::new(m)
                }
                Err(e) => {
                    error!("Failed to parse type mapping {}: {}", &args.type_mapping, e);
                    std::sync::Arc::new(std::collections::HashMap::new())
                }
            },
            Err(e) => {
                info!(
                    "Type mapping file not found or unreadable: {}: {}",
                    &args.type_mapping, e
                );
                std::sync::Arc::new(std::collections::HashMap::new())
            }
        };

    let store: Store = Arc::new(RwLock::new(HashMap::new()));
    // HTTP client for callbacks
    let client = Client::builder()
        .timeout(std::time::Duration::from_secs(args.scheduler_timeout))
        .build()
        .expect("reqwest client");

    // Clone for filters
    let store_filter = warp::any().map(move || store.clone());
    let type_map_filter = warp::any().map(move || type_map.clone());
    let client_filter = warp::any().map(move || client.clone());
    let scheduler_url = args.scheduler_url.clone(); // kept for compatibility but not used

    // POST /picAnalyse -> accept request, enqueue background job, return {"code":200} immediately
    // POST /picAnalyse -> accept request, generate a mock result in-background and return {"code":200}
    // Note: we intentionally do NOT perform any network forwarding. This makes the server
    // self-contained for demos: it will synthesize a scheduler-like response and store it
    // under the provided requestId so clients can query it via /picAnalyseRetNotify.
    let analyse_route = warp::path("picAnalyse")
        .and(warp::post())
        .and(warp::body::json())
        .and(store_filter.clone())
        .and(type_map_filter.clone())
        .and(client_filter.clone())
        .and_then(move |payload: Value, store: Store, type_map: std::sync::Arc<std::collections::HashMap<String, String>>, client: Client| {
            let _scheduler_url = scheduler_url.clone(); // kept to avoid changing CLI surface
            async move {
                // Extract requestId if present
                let request_id = payload
                    .get("requestId")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string());

                // Spawn a background task that synthesizes a mock scheduler response
                // clone type_map and client for background task use
                let type_map_bg = type_map.clone();
                let client_bg = client.clone();
                tokio::spawn(async move {
                    if let Some(rid) = request_id {
                        // small delay to simulate processing
                        tokio::time::sleep(std::time::Duration::from_millis(500)).await;

                        // Build a mock response value based on payload contents (objectList/imagePathList)
                        let mut result_list = Vec::new();
                        if let Some(obj_list) = payload.get("objectList").and_then(|v| v.as_array()) {
                            for (oi, obj) in obj_list.iter().enumerate() {
                                let object_id = obj.get("objectId").and_then(|v| v.as_str()).unwrap_or(&format!("obj-{}", oi)).to_string();
                                let mut results = Vec::new();
                                if let Some(paths) = obj.get("imagePathList").and_then(|v| v.as_array()) {
                                    for (pi, p) in paths.iter().enumerate() {
                                        let img_path = p.as_str().unwrap_or("").to_string();
                                        // determine reported type if provided in the object, else default
                                        // default to hxq_gytps so demo desc comes from type_labels.yaml
                                        let type_str = obj.get("type").and_then(|v| v.as_str()).unwrap_or("hxq_gytps");
                                        // lookup desc from type_map
                                        let desc = type_map_bg.get(type_str).cloned().unwrap_or_else(|| "mock: detected (example)".to_string());
                                        let res = serde_json::json!({
                                            "type": type_str,
                                            "value": "1",
                                            "code": "2000",
                                            "resImagePath": format!("{}_res.jpg", img_path),
                                            "pos": [{"areas": [{"x": 12.0 + pi as f64, "y": 24.0 + pi as f64}, {"x": 180.0 + pi as f64, "y": 220.0 + pi as f64}]}],
                                            "conf": 0.95,
                                            "desc": desc
                                        });
                                        results.push(res);
                                    }
                                }
                                result_list.push(serde_json::json!({
                                    "objectId": object_id,
                                    "results": results,
                                }));
                            }
                        }

                        let resp = serde_json::json!({
                            "requestId": rid.clone(),
                            "resultList": result_list,
                        });

                        {
                            let mut map = store.write().await;
                            map.insert(rid.clone(), resp.clone());
                            info!("Stored mock result for requestId={}", rid);
                        }

                        // Determine callback URL: prefer `callbackUrl` or `notifyUrl` in payload,
                        // else try to construct from requestHostIp/requestHostPort.
                        let callback_url_opt = payload
                            .get("callbackUrl")
                            .and_then(|v| v.as_str())
                            .map(|s| s.to_string())
                            .or_else(|| payload.get("notifyUrl").and_then(|v| v.as_str()).map(|s| s.to_string()))
                            .or_else(|| {
                                let ip = payload.get("requestHostIp").and_then(|v| v.as_str());
                                let port = payload.get("requestHostPort").and_then(|v| v.as_str());
                                match (ip, port) {
                                    (Some(h), Some(p)) => Some(format!("http://{}:{}/picAnalyseRetNotify", h, p)),
                                    _ => None,
                                }
                            });

                        // helper to validate callback target
                        fn is_callback_allowed(u: &str) -> bool {
                            if let Ok(url) = reqwest::Url::parse(u) {
                                let scheme = url.scheme();
                                if scheme != "http" && scheme != "https" {
                                    return false;
                                }
                                if let Some(host) = url.host_str() {
                                    if host == "localhost" || host == "127.0.0.1" || host == "::1" {
                                        return true;
                                    }
                                    if let Ok(ip) = host.parse::<IpAddr>() {
                                        match ip {
                                            IpAddr::V4(v4) => {
                                                let oct = v4.octets();
                                                if oct[0] == 10 { return true; }
                                                if oct[0] == 192 && oct[1] == 168 { return true; }
                                                if oct[0] == 172 && (16..=31).contains(&oct[1]) { return true; }
                                                return false;
                                            }
                                            IpAddr::V6(_) => {
                                                // allow loopback IPv6 only
                                                return false;
                                            }
                                        }
                                    }
                                    return false;
                                }
                                return false;
                            }
                            false
                        }

                        if let Some(callback_url) = callback_url_opt {
                                if !is_callback_allowed(&callback_url) {
                                    error!("Callback URL not allowed by whitelist: {}", callback_url);
                                    // mark as not notified due to policy
                                    let mut map = store.write().await;
                                    if let Some(mut v) = map.get_mut(&rid) {
                                        let _ = v.as_object_mut().map(|m| m.insert("notify_status".to_string(), serde_json::json!({"ok": false, "error": "callback_not_allowed"}))); 
                                    }
                                } else {
                            // Try to POST the result back, with a few retries
                            let mut attempt = 0u8;
                            let mut notified = false;
                            let mut last_err = None::<String>;
                            while attempt < 3 && !notified {
                                attempt += 1;
                                match client_bg.post(&callback_url).json(&resp).send().await {
                                    Ok(r) => {
                                        if r.status().is_success() {
                                            notified = true;
                                            info!("Callback successful to {} for requestId={}", callback_url, rid);
                                            // update store to mark notified
                                            let mut map = store.write().await;
                                            if let Some(mut v) = map.get_mut(&rid) {
                                                // augment the stored result with notify status
                                                let _ = v.as_object_mut().map(|m| m.insert("notify_status".to_string(), serde_json::json!("ok")));
                                            }
                                        } else {
                                            let status = r.status();
                                            last_err = Some(format!("callback returned status {}", status));
                                            error!("Callback attempt {} failed: {}", attempt, last_err.as_deref().unwrap_or(""));
                                            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                                        }
                                    }
                                    Err(e) => {
                                        last_err = Some(format!("HTTP error: {}", e));
                                        error!("Callback attempt {} error: {}", attempt, e);
                                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                                    }
                                }
                            }

                            if !notified {
                                let mut map = store.write().await;
                                if let Some(mut v) = map.get_mut(&rid) {
                                    let _ = v.as_object_mut().map(|m| m.insert("notify_status".to_string(), serde_json::json!({"ok": false, "error": last_err}))); 
                                }
                                error!("Failed to notify callback {} for requestId={}: {:?}", callback_url, rid, last_err);
                            }
                                }
                        } else {
                            info!("No callback URL provided for requestId={}; skipping notify", rid);
                        }
                    } else {
                        error!("Received picAnalyse request without requestId; skipping mock generation");
                    }
                });

                let resp = SimpleCodeResponse { code: 200 };
                Ok::<_, warp::Rejection>(warp::reply::json(&resp))
            }
        });

    // GET /picAnalyseRetNotify -> return all stored results as array
    let list_route = warp::path("picAnalyseRetNotify")
        .and(warp::get())
        .and(store_filter.clone())
        .and_then(|store: Store| async move {
            let map = store.read().await;
            let mut arr = Vec::new();
            for (k, v) in map.iter() {
                arr.push(serde_json::json!({"requestId": k, "result": v}));
            }
            info!("GET /picAnalyseRetNotify: returning {} entries", map.len());
            Ok::<_, warp::Rejection>(warp::reply::json(&arr))
        });

    // POST /picAnalyseRetNotify -> accept {requestId: "..."} and return specific or 404
    let query_route = warp::path("picAnalyseRetNotify")
        .and(warp::post())
        .and(warp::body::json())
        .and(store_filter.clone())
        .and_then(|payload: Value, store: Store| async move {
            info!("POST /picAnalyseRetNotify payload: {:?}", payload);
            let request_id = payload
                .get("requestId")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            if let Some(rid) = request_id {
                info!("POST /picAnalyseRetNotify: attempting to acquire read lock for requestId={}", rid);
                // Put a timeout around acquiring the read lock to detect potential deadlocks
                match tokio::time::timeout(std::time::Duration::from_secs(5), store.read()).await {
                    Ok(map_guard) => {
                        info!("POST /picAnalyseRetNotify: acquired read lock for requestId={}", rid);
                        let map = map_guard;
                        let found = map.contains_key(&rid);
                        info!("Query for requestId={} found={}", rid, found);
                        if let Some(val) = map.get(&rid) {
                            let body = warp::reply::json(val);
                            Ok::<_, warp::Rejection>(warp::reply::with_status(
                                body,
                                warp::http::StatusCode::OK,
                            ))
                        } else {
                            let code = warp::http::StatusCode::NOT_FOUND;
                            let body = warp::reply::json(&serde_json::json!({"error": "not found"}));
                            Ok::<_, warp::Rejection>(warp::reply::with_status(body, code))
                        }
                    }
                    Err(_) => {
                        error!("Timeout acquiring read lock for requestId={}", rid);
                        let code = warp::http::StatusCode::SERVICE_UNAVAILABLE;
                        let body = warp::reply::json(&serde_json::json!({"error": "timeout acquiring store lock"}));
                        Ok::<_, warp::Rejection>(warp::reply::with_status(body, code))
                    }
                }
            } else {
                let code = warp::http::StatusCode::BAD_REQUEST;
                let body = warp::reply::json(&serde_json::json!({"error": "missing requestId"}));
                Ok::<_, warp::Rejection>(warp::reply::with_status(body, code))
            }
        });

    let routes = analyse_route
        .or(list_route)
        .or(query_route)
        .with(warp::log("power_rust_infer_server"));

    let bind_addr = format!("{}:{}", args.host, args.port);
    // Bind and run
    let socket_addr = ([0, 0, 0, 0], args.port);
    info!("listening on {}", bind_addr);
    warp::serve(routes).run(socket_addr).await;
}

// Previously we forwarded requests to a separate scheduler service. For demo purposes
// that external forwarding has been removed and replaced by in-process mock generation
// above. Keeping this comment to explain the simplified behavior.
