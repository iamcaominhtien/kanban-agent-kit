use kit_core::jsondoc::{Fmt, Indent};
use kit_core::patch::patch;
use serde_json::{json, Value};

fn pretty() -> Fmt {
    Fmt {
        indent: Indent::Spaces(2),
        newline: true,
    }
}

fn run(src: &str, f: impl Fn(&mut Value), fmt: Fmt) -> String {
    let old: Value = serde_json::from_str(src).unwrap();
    let mut new = old.clone();
    f(&mut new);
    let out = patch(src, &old, &new, fmt).expect("patch");
    assert_eq!(serde_json::from_str::<Value>(&out).unwrap(), new);
    out
}

#[test]
fn scalar_change_touches_one_token() {
    let src = "{\n  \"a\": {\"x\": 1.0, \"y\": [1, 2]},\n  \"b\": true\n}\n";
    let out = run(src, |v| v["b"] = json!(false), pretty());
    assert_eq!(out, src.replace("true", "false"));
}

#[test]
fn append_to_inline_array_keeps_inline_style() {
    let src = "{\n  \"permissions\": {\"allow\": [\"Bash(ls)\"]}\n}\n";
    let out = run(
        src,
        |v| {
            v["permissions"]["allow"]
                .as_array_mut()
                .unwrap()
                .push(json!("Read"))
        },
        pretty(),
    );
    assert_eq!(
        out,
        "{\n  \"permissions\": {\"allow\": [\"Bash(ls)\", \"Read\"]}\n}\n"
    );
}

#[test]
fn remove_first_middle_last_array_items() {
    let src = "{\n  \"l\": [\n    \"a\",\n    \"b\",\n    \"c\"\n  ]\n}\n";
    for drop in ["a", "b", "c"] {
        let out = run(
            src,
            |v| v["l"].as_array_mut().unwrap().retain(|x| x != drop),
            pretty(),
        );
        assert!(!out.contains(&format!("\"{drop}\"")));
        assert_eq!(out.matches('\n').count(), 6, "{out}");
    }
}

#[test]
fn remove_and_add_object_keys() {
    let src = "{\n  \"a\": 1,\n  \"b\": 2,\n  \"c\": 3\n}\n";
    let out = run(
        src,
        |v| {
            v.as_object_mut().unwrap().shift_remove("b");
        },
        pretty(),
    );
    assert_eq!(out, "{\n  \"a\": 1,\n  \"c\": 3\n}\n");
    let out = run(
        src,
        |v| {
            v["d"] = json!({"x": [1]});
        },
        pretty(),
    );
    assert_eq!(out, "{\n  \"a\": 1,\n  \"b\": 2,\n  \"c\": 3,\n  \"d\": {\n    \"x\": [\n      1\n    ]\n  }\n}\n");
    let out = run(
        src,
        |v| {
            let m = v.as_object_mut().unwrap();
            m.shift_remove("a");
            m.shift_remove("b");
            m.shift_remove("c");
        },
        pretty(),
    );
    assert_eq!(out, "{}\n");
}

#[test]
fn empty_containers_get_multiline_content() {
    let src = "{\n  \"deny\": [],\n  \"o\": {}\n}\n";
    let out = run(
        src,
        |v| {
            v["deny"] = json!(["x"]);
            v["o"] = json!({"k": 1});
        },
        pretty(),
    );
    assert_eq!(
        out,
        "{\n  \"deny\": [\n    \"x\"\n  ],\n  \"o\": {\n    \"k\": 1\n  }\n}\n"
    );
}

#[test]
fn compact_and_tab_files() {
    let compact = "{\"a\":1,\"l\":[1,2]}";
    let out = run(
        compact,
        |v| {
            v["l"].as_array_mut().unwrap().push(json!(3));
            v["z"] = json!(true);
        },
        Fmt {
            indent: Indent::Compact,
            newline: false,
        },
    );
    assert_eq!(out, "{\"a\":1,\"l\":[1,2,3],\"z\":true}");
    let tabs = "{\n\t\"a\": 1\n}\n";
    let out = run(
        tabs,
        |v| v["b"] = json!([1]),
        Fmt {
            indent: Indent::Tab,
            newline: true,
        },
    );
    assert_eq!(out, "{\n\t\"a\": 1,\n\t\"b\": [\n\t\t1\n\t]\n}\n");
}

#[test]
fn odd_whitespace_and_escapes_survive_elsewhere() {
    let src = "{ \"a\"  :  \"caf\\u00e9 \\/\" ,\n\n   \"b\":[ 1 , 2 ]  }";
    let out = run(
        src,
        |v| v["b"].as_array_mut().unwrap().push(json!(3)),
        pretty(),
    );
    assert!(
        out.starts_with("{ \"a\"  :  \"caf\\u00e9 \\/\" ,\n\n   \"b\":["),
        "{out}"
    );
}

#[test]
fn nested_change_in_array_of_objects() {
    let src = "{\n  \"owned\": [\n    {\"file\": \"a\", \"rule\": \"r\"}\n  ]\n}\n";
    let out = run(
        src,
        |v| {
            v["owned"]
                .as_array_mut()
                .unwrap()
                .push(json!({"file": "b", "rule": "s"}))
        },
        pretty(),
    );
    assert_eq!(
        out,
        "{\n  \"owned\": [\n    {\"file\": \"a\", \"rule\": \"r\"},\n    {\n      \"file\": \"b\",\n      \"rule\": \"s\"\n    }\n  ]\n}\n"
    );
}

/// Regression: adding a key to an object with many keys was quadratic (a linear key search
/// per key): 200,000 keys took 8 minutes. It must stay close to linear.
#[test]
fn adding_a_key_to_a_huge_object_stays_fast() {
    let mut src = String::from("{\n");
    for i in 0..60_000 {
        src.push_str(&format!("  \"k{i}\": \"value-{i}\",\n"));
    }
    src.push_str("  \"last\": 1\n}\n");
    let start = std::time::Instant::now();
    let out = run(&src, |v| v["added"] = json!(true), pretty());
    assert!(out.contains("\"added\": true"));
    assert!(
        start.elapsed().as_secs() < 15,
        "took {:?}; the key lookup is quadratic again",
        start.elapsed()
    );
}
