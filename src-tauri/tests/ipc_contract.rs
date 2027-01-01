use std::collections::{BTreeMap, BTreeSet};

fn to_camel_case(snake: &str) -> String {
    let mut out = String::with_capacity(snake.len());
    let mut upper_next = false;
    for ch in snake.chars() {
        if ch == '_' {
            upper_next = true;
        } else if upper_next {
            out.extend(ch.to_uppercase());
            upper_next = false;
        } else {
            out.push(ch);
        }
    }
    out
}

fn registered_commands(lib_source: &str) -> BTreeSet<String> {
    let block = lib_source
        .split_once("tauri::generate_handler![")
        .and_then(|(_, rest)| rest.split_once(']'))
        .expect("src-tauri/src/lib.rs の tauri::generate_handler![...]")
        .0;
    block
        .split(',')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(|entry| entry.rsplit("::").next().unwrap().to_owned())
        .collect()
}

fn rust_command_params(sources: &[&str]) -> BTreeMap<String, BTreeSet<String>> {
    let mut map = BTreeMap::new();
    for source in sources {
        for chunk in source.split("#[tauri::command]").skip(1) {
            let after_fn = chunk
                .split_once("fn ")
                .expect("#[tauri::command] の直後に fn 宣言がある")
                .1;
            let (name, rest) = after_fn
                .split_once('(')
                .expect("#[tauri::command] の引数リスト");
            let name = name.trim().to_owned();
            let params_str = rest
                .split_once(')')
                .expect("#[tauri::command] の引数リスト終端")
                .0;
            let mut params = BTreeSet::new();
            for raw_param in params_str.split(',') {
                let raw_param = raw_param.trim();
                if raw_param.is_empty() {
                    continue;
                }
                let Some((param_name, param_type)) = raw_param.split_once(':') else {
                    continue;
                };
                let param_type = param_type.trim();
                if param_type.contains("AppHandle") || param_type.contains("State<") {
                    continue;
                }
                let clean_name = param_name.trim().trim_start_matches("mut ").trim();
                params.insert(to_camel_case(clean_name));
            }
            map.insert(name, params);
        }
    }
    map
}

fn typescript_command_map(ipc_source: &str) -> BTreeMap<String, BTreeSet<String>> {
    let block = ipc_source
        .split_once("export interface CommandMap {")
        .and_then(|(_, rest)| rest.split_once("\n}"))
        .expect("src/ipc.ts の CommandMap")
        .0;
    let mut map = BTreeMap::new();
    for line in block.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let (name, rest) = line
            .split_once(':')
            .expect("CommandMap のコマンド定義");
        let args_part = rest
            .split_once("args:")
            .and_then(|(_, after_args)| after_args.split_once("result:"))
            .expect("CommandMap の args 定義")
            .0
            .trim()
            .trim_end_matches(';')
            .trim();
        let mut params = BTreeSet::new();
        if args_part != "undefined" {
            let inner = args_part
                .strip_prefix('{')
                .and_then(|s| s.strip_suffix('}'))
                .expect("CommandMap の args は undefined またはオブジェクト型");
            for field in inner.split(';') {
                let field = field.trim();
                if field.is_empty() {
                    continue;
                }
                let key = field
                    .split_once(':')
                    .expect("args フィールドのキー")
                    .0
                    .trim()
                    .trim_end_matches('?');
                params.insert(key.to_owned());
            }
        }
        map.insert(name.trim().to_owned(), params);
    }
    map
}

#[test]
fn tauri_commands_and_args_match_typescript_ipc_map() {
    let lib_source = include_str!("../src/lib.rs");
    let updater_source = include_str!("../src/updater.rs");
    let ipc_source = include_str!("../../src/ipc.ts");

    let registered = registered_commands(lib_source);
    let rust_all = rust_command_params(&[lib_source, updater_source]);
    let rust_registered: BTreeMap<String, BTreeSet<String>> = registered
        .iter()
        .map(|name| {
            let params = rust_all
                .get(name)
                .unwrap_or_else(|| panic!("generate_handler に登録されたコマンド {name} の定義が見つかりません"))
                .clone();
            (name.clone(), params)
        })
        .collect();
    let ts_map = typescript_command_map(ipc_source);

    assert_eq!(rust_registered, ts_map);
}
