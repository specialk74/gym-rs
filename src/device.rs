//! What the phone offers, through `public/device.js`. On the server these do nothing.

use serde::Serialize;
use serde::de::DeserializeOwned;

#[cfg(feature = "hydrate")]
mod js {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = gymDevice)]
        pub fn now() -> f64;
        #[wasm_bindgen(js_namespace = gymDevice)]
        pub fn read(key: &str) -> Option<String>;
        #[wasm_bindgen(js_namespace = gymDevice)]
        pub fn write(key: &str, value: &str);
        #[wasm_bindgen(js_namespace = gymDevice)]
        pub fn date(seconds: f64, long: bool) -> String;
        #[wasm_bindgen(js_namespace = gymDevice)]
        pub fn ask(question: &str) -> bool;
        #[wasm_bindgen(js_namespace = gymDevice, js_name = keepAwake)]
        pub fn keep_awake(on: bool);
        #[wasm_bindgen(js_namespace = gymDevice)]
        pub fn alarm();
        #[wasm_bindgen(js_namespace = gymDevice, js_name = saveForOffline)]
        pub fn save_for_offline();
    }
}

#[cfg(not(feature = "hydrate"))]
mod js {
    pub fn now() -> f64 { 0.0 }
    pub fn read(_key: &str) -> Option<String> { None }
    pub fn write(_key: &str, _value: &str) {}
    pub fn date(_seconds: f64, _long: bool) -> String { String::new() }
    pub fn ask(_question: &str) -> bool { false }
    pub fn keep_awake(_on: bool) {}
    pub fn alarm() {}
    pub fn save_for_offline() {}
}

pub use js::{alarm, ask, keep_awake, save_for_offline};

/// Unix time in milliseconds.
pub fn now() -> i64 {
    js::now() as i64
}

/// "lun 21 dic" or, `long`, "lunedì 21 dicembre 2026, 18:30".
pub fn date(seconds: i64, long: bool) -> String {
    js::date(seconds as f64, long)
}

/// Reads a value kept on the phone; `None` if missing or from an old version.
pub fn read<T: DeserializeOwned>(key: &str) -> Option<T> {
    serde_json::from_str(&js::read(key)?).ok()
}

pub fn write(key: &str, value: &impl Serialize) {
    if let Ok(json) = serde_json::to_string(value) {
        js::write(key, &json);
    }
}
