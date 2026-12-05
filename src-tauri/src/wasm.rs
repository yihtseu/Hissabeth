// SPDX-License-Identifier: GPL-3.0-or-later
//! WebAssembly backend bindings for running Hissabeth as a browser PWA.

use crate::{optics, service};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::sync::{
    Arc, RwLock,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use wasm_bindgen::prelude::*;

#[derive(Deserialize)]
struct CatalogEntry {
    catalog: String,
    text: String,
}

#[derive(Serialize)]
struct CatalogLoaded {
    catalog: String,
    glasses: usize,
    warnings: usize,
}

#[wasm_bindgen]
pub struct WasmBackend {
    workspace: service::SharedWorkspace,
}

#[wasm_bindgen]
impl WasmBackend {
    #[wasm_bindgen(constructor)]
    pub fn new(initial_json: Option<String>) -> Result<WasmBackend, JsValue> {
        let bytes = initial_json.as_deref().map(str::as_bytes);
        let workspace =
            service::Workspace::open_in_memory(bytes).map_err(|e| JsValue::from_str(&e))?;
        Ok(Self {
            workspace: Arc::new(RwLock::new(workspace)),
        })
    }

    /// Calls any Hissabeth optical/service tool and returns `{ result, changed, revision }`.
    pub fn optical_call(&self, name: &str, args_json: &str) -> Result<String, JsValue> {
        let args: Value = serde_json::from_str(args_json)
            .map_err(|e| JsValue::from_str(&format!("Invalid tool arguments JSON: {e}")))?;
        let changed = Arc::new(AtomicBool::new(false));
        let changed_rev = Arc::new(AtomicU64::new(0));
        let changed_flag = changed.clone();
        let changed_rev_ref = changed_rev.clone();
        let notifier: service::ChangeNotifier = Arc::new(move |rev| {
            changed_flag.store(true, Ordering::SeqCst);
            changed_rev_ref.store(rev, Ordering::SeqCst);
        });

        let result = service::dispatch(
            &service::Caller::Gui,
            &self.workspace,
            name,
            args,
            Some(&notifier),
        )
        .map_err(|e| JsValue::from_str(&e))?;

        let did_change = changed.load(Ordering::SeqCst);
        let revision = if did_change {
            changed_rev.load(Ordering::SeqCst)
        } else {
            self.workspace
                .read()
                .ok()
                .and_then(|w| w.status().get("revision").and_then(Value::as_u64))
                .unwrap_or(0)
        };

        serde_json::to_string(&json!({
            "result": result,
            "changed": did_change,
            "revision": revision,
        }))
        .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Exports the current active optical system as pretty JSON for IndexedDB persistence.
    pub fn export_system_json(&self) -> Result<String, JsValue> {
        let guard = self
            .workspace
            .read()
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        guard
            .export_system_json()
            .map_err(|e| JsValue::from_str(&e))
    }

    /// Replaces the in-memory workspace with a new project JSON (or default system if None).
    pub fn load_system_json(&self, json: Option<String>) -> Result<u64, JsValue> {
        let bytes = json.as_deref().map(str::as_bytes);
        let next = service::Workspace::open_in_memory(bytes).map_err(|e| JsValue::from_str(&e))?;
        let rev = next
            .status()
            .get("revision")
            .and_then(Value::as_u64)
            .unwrap_or(0);
        let mut guard = self
            .workspace
            .write()
            .map_err(|e| JsValue::from_str(&e.to_string()))?;
        *guard = next;
        Ok(rev)
    }

    /// Returns the full tool registry JSON Schema (used by browser Agent loops).
    pub fn tools_schema(&self) -> Result<String, JsValue> {
        serde_json::to_string(&service::tools()).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Extracts (if zip), decodes (UTF-8/UTF-16/Latin-1) and validates a vendor AGF/zip upload.
    pub fn decode_glass_catalog_bytes(
        &self,
        catalog: &str,
        bytes: &[u8],
    ) -> Result<String, JsValue> {
        let vendor = service::glass_catalogs::vendor(catalog).map_err(|e| JsValue::from_str(&e))?;
        let raw = service::glass_catalogs::extract_agf(vendor, bytes)
            .map_err(|e| JsValue::from_str(&e))?;
        let text = service::glass_catalogs::decode_agf(&raw).map_err(|e| JsValue::from_str(&e))?;
        let parsed = optics::material::parse_agf(vendor.catalog, &text).map_err(|e| {
            JsValue::from_str(&format!("Not a valid {} AGF catalog: {e}", vendor.catalog))
        })?;
        serde_json::to_string(&json!({
            "catalog": vendor.catalog,
            "text": text,
            "glasses": parsed.glasses.len(),
            "warnings": parsed.warnings,
        }))
        .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// The catalogs a dropped AGF or zip holds, judged by file and member names.
    pub fn identify_glass_catalogs(&self, filename: &str, bytes: &[u8]) -> String {
        serde_json::to_string(&service::glass_catalogs::identify(filename, bytes))
            .unwrap_or_else(|_| "[]".into())
    }

    /// Parses and installs user-provided AGF glass catalogs into the in-memory material library.
    pub fn set_glass_catalogs(&self, entries_json: &str) -> Result<String, JsValue> {
        let entries: Vec<CatalogEntry> = serde_json::from_str(entries_json)
            .map_err(|e| JsValue::from_str(&format!("Invalid glass catalog payload: {e}")))?;
        let mut parsed_list = Vec::with_capacity(entries.len());
        let mut summary = Vec::with_capacity(entries.len());
        for entry in entries {
            let parsed = optics::material::parse_agf(&entry.catalog, &entry.text)
                .map_err(|e| JsValue::from_str(&format!("Invalid {} AGF: {e}", entry.catalog)))?;
            summary.push(CatalogLoaded {
                catalog: entry.catalog,
                glasses: parsed.glasses.len(),
                warnings: parsed.warnings.len(),
            });
            parsed_list.push(parsed);
        }
        optics::material::set_installed(&parsed_list);
        serde_json::to_string(&summary).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Returns the static manufacturer catalog metadata for the PWA Glass Catalogs UI.
    pub fn glass_vendors(&self) -> Result<String, JsValue> {
        let vendors: Vec<Value> = service::glass_catalogs::VENDORS
            .iter()
            .map(|v| {
                json!({
                    "catalog": v.catalog,
                    "name": v.name,
                    "terms": v.terms,
                    "page": v.page,
                    "download": v.download,
                })
            })
            .collect();
        serde_json::to_string(&vendors).map_err(|e| JsValue::from_str(&e.to_string()))
    }
}
