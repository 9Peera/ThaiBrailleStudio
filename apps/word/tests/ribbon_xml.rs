//! The ribbon XML as Office checks it: Office drops the whole tab, with no message unless "show add-in user
//! interface errors" is on, when an id appears twice, a callback is unknown or an attribute is too long.
//! Plain text checks, so they run on every platform.

const RIBBONS: [&str; 2] = [include_str!("../src/ribbon.xml"), include_str!("../src/ribbon-en.xml")];
const ADDIN: &str = include_str!("../src/addin.rs");

/// Every value of the attribute `name` in the XML.
fn values_in<'a>(xml: &'a str, name: &str) -> Vec<&'a str> {
    let key = format!(" {name}=\"");
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find(&key) {
        rest = &rest[i + key.len()..];
        let end = rest.find('"').expect("closing quote");
        out.push(&rest[..end]);
        rest = &rest[end..];
    }
    out
}

/// Every value of the attribute in both ribbons.
fn values(name: &str) -> Vec<&'static str> { RIBBONS.iter().flat_map(|x| values_in(x, name)).collect() }

#[test]
fn both_languages_have_the_same_controls() {
    for attr in ["id", "onAction", "onChange", "getText", "keytip", "imageMso", "size"] {
        assert_eq!(values_in(RIBBONS[0], attr), values_in(RIBBONS[1], attr), "{attr}");
    }
    let thai = |v: &str| v.chars().any(|c| ('\u{e00}'..='\u{e7f}').contains(&c));
    for attr in ["label", "screentip", "supertip"] {
        for v in values_in(RIBBONS[1], attr) {
            assert!(!thai(&v.replace("[[หน้า n]]", "").replace("[[หัวกระดาษ …]]", "").replace("[[ภาพนูน …]]", "")), "English ribbon {attr}: {v}");
        }
    }
}

#[test]
fn ids_are_unique() {
  for xml in RIBBONS {
    let ids = values_in(xml, "id");
    assert!(ids.len() > 10);
    let mut seen = std::collections::HashSet::new();
    for id in &ids {
        assert!(seen.insert(*id), "id \"{id}\" appears more than once: Office would drop the whole ribbon");
        assert!(id.chars().next().unwrap().is_ascii_alphabetic() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'), "id \"{id}\"");
    }
  }
}

#[test]
fn callbacks_are_known() {
    for attr in ["onAction", "onChange", "getText", "getItemCount", "getItemLabel", "getSelectedItemIndex", "getLabel", "getEnabled", "getVisible"] {
        for name in values(attr) {
            assert!(ADDIN.contains(&format!("(\"{name}\", ")), "{attr}=\"{name}\" is not in CALLBACKS");
        }
    }
}

#[test]
fn attributes_fit_the_schema() {
    for k in values("keytip") { assert!((1..=3).contains(&k.chars().count()), "keytip \"{k}\""); }
    for attr in ["label", "screentip", "supertip", "sizeString"] {
        for v in values(attr) { assert!(v.chars().count() <= 1024, "{attr} too long"); }
    }
    for v in values("label").into_iter().chain(values("screentip")).chain(values("supertip")) {
        assert!(!v.contains('<') && !v.contains('&') || v.contains("&amp;"), "unescaped markup in \"{v}\"");
    }
}

#[test]
fn tags_are_balanced() {
  for xml in RIBBONS {
    let mut stack: Vec<&str> = Vec::new();
    let mut rest = xml;
    while let Some(i) = rest.find('<') {
        rest = &rest[i + 1..];
        let end = rest.find('>').expect("tag end");
        let tag = &rest[..end];
        rest = &rest[end + 1..];
        if tag.starts_with('?') || tag.starts_with('!') { continue; }
        if let Some(name) = tag.strip_prefix('/') {
            assert_eq!(stack.pop(), Some(name.trim()), "closing </{name}>");
        } else if !tag.ends_with('/') {
            stack.push(tag.split_whitespace().next().unwrap());
        }
    }
    assert!(stack.is_empty(), "unclosed {stack:?}");
  }
}
