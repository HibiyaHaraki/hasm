use hasm_lib::hasm::external_favicon_commands;
use serde_json::json;

// TC-04-IPC-FAVICON-002
#[test]
fn rejects_unsafe_favicon_urls_through_the_registered_tauri_invoke() {
    let app = tauri::test::mock_builder()
        .invoke_handler(tauri::generate_handler![
            external_favicon_commands::get_external_favicon
        ])
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .unwrap();
    let window = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();
    for (url, expected) in [
        ("file:///etc/passwd", "ERR_EXTERNAL_FAVICON_URL_INVALID"),
        (
            "https://example.org/a b",
            "ERR_EXTERNAL_FAVICON_URL_INVALID",
        ),
        ("http://127.0.0.1/", "ERR_EXTERNAL_FAVICON_HOST_NOT_ALLOWED"),
    ] {
        let response = tauri::test::get_ipc_response(
            &window,
            tauri::webview::InvokeRequest {
                cmd: "get_external_favicon".into(),
                callback: tauri::ipc::CallbackFn(0),
                error: tauri::ipc::CallbackFn(1),
                url: "http://tauri.localhost".parse().unwrap(),
                body: tauri::ipc::InvokeBody::Json(json!({ "url": url })),
                headers: Default::default(),
                invoke_key: tauri::test::INVOKE_KEY.into(),
            },
        );
        assert!(response.unwrap_err().as_str().unwrap().contains(expected));
    }
}
