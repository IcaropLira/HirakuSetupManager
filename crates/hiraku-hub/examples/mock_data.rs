//! Dados de exemplo para a interface no navegador (sem Tauri) e para os testes de
//! interface: o catálogo real (opções, estilos, descrições) e as cores de todas as
//! prévias de paleta/tema, tirados do registry pelo mesmo código que o app usa.
//!
//!     cargo run -q -p hiraku-hub --example mock_data -- [registry/modules] [saida.json]
//!
//! A página lê isso em `window.MOCK_EXTRA` (o MOCK de ui/js/dev/mock.js usa no lugar dos dados
//! embutidos), então o que os testes veem é o que o usuário vê.

use std::path::PathBuf;

use hiraku_core::manifest::OptionKind;
use hiraku_core::Os;
use hiraku_hub::catalog::build_catalog;
use hiraku_hub::services::Services;
use serde_json::{json, Map, Value};

fn main() {
    let mut args = std::env::args().skip(1);
    let registry = PathBuf::from(args.next().unwrap_or_else(|| "registry/modules".to_string()));
    let out = args.next();

    let services = Services::open(Some(registry)).unwrap_or_else(|e| {
        eprintln!("erro: {e}");
        std::process::exit(1)
    });

    let mut catalog = Map::new();
    for module in build_catalog(&services.manifests, Os::Linux) {
        catalog.insert(module.id.clone(), serde_json::to_value(&module).expect("catálogo serializável"));
    }

    // {"kitty.palette": {"nord": {"background": "#2e3440", ...}}, ...}
    let mut previews = Map::new();
    for (manifest, _) in &services.manifests {
        for (key, def) in &manifest.options {
            if !matches!(def.kind, OptionKind::Choice { .. }) {
                continue;
            }
            let all = services.all_previews(&manifest.id, key);
            if all.is_empty() {
                continue;
            }
            let colors: Map<String, Value> = all
                .into_iter()
                .map(|(value, colors)| {
                    let c: Map<String, Value> = colors
                        .into_iter()
                        .map(|(name, (r, g, b))| (name, json!(format!("#{r:02x}{g:02x}{b:02x}"))))
                        .collect();
                    (value, Value::Object(c))
                })
                .collect();
            previews.insert(format!("{}.{key}", manifest.id), Value::Object(colors));
        }
    }

    // os temas globais calculados pelo mesmo código do app (nomes e escolhas reais)
    let data = json!({ "catalog": catalog, "previews": previews, "apps": hiraku_core::apps::catalog(), "global_themes": services.global_themes() });
    let text = serde_json::to_string(&data).expect("json");
    match out {
        Some(path) => {
            std::fs::write(&path, text).unwrap_or_else(|e| {
                eprintln!("erro: não consegui gravar {path}: {e}");
                std::process::exit(1)
            });
            eprintln!("{} módulos, {} prévias -> {path}", catalog_len(&data), previews_len(&data));
        }
        None => println!("{text}"),
    }
}

fn catalog_len(v: &Value) -> usize {
    v["catalog"].as_object().map_or(0, Map::len)
}

fn previews_len(v: &Value) -> usize {
    v["previews"].as_object().map_or(0, Map::len)
}
